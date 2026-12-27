//! A session: the game in it, the people around it, and what each has written
//! down.

mod letters;
mod people;
mod screens;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Command, Refusal, Rejection, Warning};
use crate::content::Content;
use crate::game::{Game, Given, Phase};
use crate::messages::Message;
use crate::part::Part;
use crate::talk::Talks;

pub use screens::{Note, Screen, Suspicion};

/// How long a session stays without a storyteller, and how long that is nothing to
/// speak of. Someone who reloads the page is back at once.
pub const ALONE_MS: i64 = 15 * 60_000;
pub const BRIEFLY_MS: i64 = 30_000;
/// How long a player can be away before someone else may take the seat.
pub const SEAT_KEPT_MS: i64 = 3 * 60_000;

/// Everything about one session. It is saved whole after every change, so fields
/// added later need a `serde(default)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub owner: Uuid,
    pub people: BTreeMap<Uuid, Person>,
    /// Who can't come back until a storyteller lets them.
    pub removed: BTreeSet<Uuid>,
    /// Who may become a storyteller by accepting.
    pub invited: BTreeSet<Uuid>,
    /// Spectators who asked to see the board.
    pub board_access: BTreeMap<Uuid, Access>,
    pub screens: Vec<Screen>,
    /// Seats whose character was sent to whoever sat there, since characters
    /// were last assigned.
    #[serde(default)]
    pub reached: BTreeSet<Uuid>,
    /// Counts the games played here, from 1.
    pub number: u32,
    /// What storytellers sent in this game's nights, and the replies.
    #[serde(default)]
    pub messages: Vec<Message>,
    /// Who talks where.
    #[serde(default)]
    pub talks: Talks,
    /// A game at a table, which only its storyteller uses: nobody else comes
    /// in, talks or votes here. It never changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_person: bool,
    pub game: Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub part: Part,
    /// When they got this part.
    pub since: i64,
}

/// Someone else who plays, as a player knows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fellow {
    pub seat: Uuid,
    pub person: Uuid,
    /// Whether they sit beside this player, so that it can text them (feature 006).
    #[serde(default)]
    pub beside: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    Asked,
    Granted,
}

/// What the server knows about people and doesn't save with the session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Around {
    pub names: BTreeMap<Uuid, String>,
    /// Of those who gave any.
    pub pronouns: BTreeMap<Uuid, String>,
    /// When the pictures of those who have one last changed.
    pub pictures: BTreeMap<Uuid, i64>,
    /// Who isn't connected, and since when.
    pub away: BTreeMap<Uuid, i64>,
    /// When the session will be deleted, while no storyteller is connected.
    pub ends_at: Option<i64>,
    /// Whether this server has voice and video.
    pub voice: bool,
}

type Outcome = Result<(), Rejection>;

impl Session {
    /// An empty game with one storyteller.
    pub fn new(owner: Uuid, now: i64) -> Self {
        let part = Part::Storyteller;
        Self {
            owner,
            people: BTreeMap::from([(owner, Person { part, since: now })]),
            removed: BTreeSet::new(),
            invited: BTreeSet::new(),
            board_access: BTreeMap::new(),
            screens: Vec::new(),
            reached: BTreeSet::new(),
            number: 1,
            messages: Vec::new(),
            talks: Talks::default(),
            in_person: false,
            game: Game::new(),
        }
    }

    pub fn part_of(&self, person: Uuid) -> Option<Part> {
        self.people.get(&person).map(|person| person.part)
    }

    /// Whoever sits in a seat.
    pub fn sitter(&self, seat: Uuid) -> Option<Uuid> {
        let mut people = self.people.iter();
        people
            .find(|(_, person)| person.part == Part::Player { seat })
            .map(|(id, _)| *id)
    }

    /// The same people in the same places, with another game.
    pub fn start_over(&self) -> Self {
        let sitting = self
            .people
            .iter()
            .filter_map(|(id, person)| match person.part {
                Part::Player { seat } => Some(Screen::blank(*id, seat)),
                _ => None,
            });
        Self {
            game: self.game.start_over(),
            board_access: BTreeMap::new(),
            screens: sitting.collect(),
            reached: BTreeSet::new(),
            number: self.number + 1,
            messages: Vec::new(),
            ..self.clone()
        }
    }

    /// The same people in the same places, with another game set up like this one.
    pub fn new_game(&self) -> Self {
        Self {
            game: self.game.new_game(),
            ..self.start_over()
        }
    }

    /// The session after a command, or why nothing happened.
    pub fn handle(
        &self,
        content: &Content,
        who: Uuid,
        command: &Command,
        acknowledged: &[Warning],
        given: &mut Given,
    ) -> Result<Self, Refusal> {
        let part = self.part_of(who).filter(|part| part.allows(command));
        let part = part.ok_or(Rejection::NotAllowed)?;
        // At a table, votes and talk happen there.
        let elsewhere = matches!(
            command,
            Command::Nominate { .. } | Command::StartPointing { .. } | Command::Invite { .. }
        ) || command.is_about_talking();
        if self.in_person && elsewhere {
            return Err(Rejection::NotAllowed.into());
        }
        let mut session = self.clone();
        match (part, command) {
            (_, Command::StartAnotherGame) => {
                let warning = Warning::ClearsGame;
                // Not whether players have notes: those are nobody's business.
                if self.game.has_begun() && !acknowledged.contains(&warning) {
                    return Err(Refusal::Warned(vec![warning]));
                }
                session = self.new_game();
            }
            // Assigning characters again during a game, or after it, starts a new one.
            (Part::Storyteller, Command::Deal) if self.game.phase != Phase::Setup => {
                let warning = Warning::NewGame;
                let asks = self.game.phase != Phase::Ended && !acknowledged.contains(&warning);
                let dealt = self
                    .new_game()
                    .handle(content, who, command, acknowledged, given);
                // One question about all of it, this game first.
                session = match dealt {
                    Ok(_) if asks => return Err(Refusal::Warned(vec![warning])),
                    Err(Refusal::Warned(mut warnings)) if asks => {
                        warnings.insert(0, warning);
                        return Err(Refusal::Warned(warnings));
                    }
                    dealt => dealt?,
                };
            }
            (_, command) if command.is_about_talking() => session.talk(who, command, given)?,
            (Part::Storyteller, command) if command.runs_the_session() => {
                session.run(who, command, given)?;
            }
            (Part::Storyteller, Command::SendMessage { seats, blocks }) => {
                session.send_message(content, who, seats, blocks, given)?;
            }
            (Part::Storyteller, Command::RaiseHand { raised, sign, .. }) => {
                let game = self.game.raise_teller_hand(who, *raised, *sign, given.now);
                session.game = game?;
            }
            // What a storyteller holds is set as a seat's would be.
            (
                Part::Storyteller,
                Command::SetCharacter { seat, .. } | Command::AddReminder { seat, .. },
            ) if self.game.seat(*seat).is_none()
                && self.part_of(*seat) != Some(Part::Storyteller) =>
            {
                return Err(Rejection::NoSuchSeat.into());
            }
            (Part::Storyteller, _) => {
                let game = self.game.handle(content, command, acknowledged, given);
                let warnings = match command {
                    Command::Advance => [self.unopened(), self.still_talking()],
                    Command::GoBack => [None, self.still_talking()],
                    Command::Deal if !self.reached.is_empty() => {
                        [Some(Warning::CharactersSeen), None]
                    }
                    _ => [None, None],
                };
                session.game = with_warnings(game, warnings, acknowledged)?;
                session.follow_the_seats(&self.game, given.now);
                // With chosen assignments, assigning only puts them on the board,
                // and sending shows them.
                let hands_out = match command {
                    Command::Deal => !self.game.may_assign(content),
                    Command::SendCharacters => true,
                    _ => false,
                };
                if hands_out {
                    session.reached.clear();
                    session.hand_out(content);
                }
            }
            (
                Part::Player { seat },
                Command::RaiseHand {
                    raised,
                    hands,
                    sign,
                },
            ) => {
                let hands = self.hands(content, who, seat, *hands)?;
                session.game = self
                    .game
                    .raise_hand(content, seat, *raised, hands, *sign, given.now)?;
            }
            (Part::Player { seat }, Command::Point { at }) => {
                session.game = self.game.point(seat, *at, given.now)?;
            }
            (Part::Player { .. }, Command::OpenMessage { .. } | Command::ReplyToMessage { .. }) => {
                session.answer_message(content, who, command, given.now)?
            }
            (Part::Player { seat }, command) if command.is_private() => {
                session.write_down(content, who, seat, command, given)?;
            }
            (_, command) => session.move_about(who, command, given)?,
        }
        session.keep_company(self, given.now);
        Ok(session)
    }

    /// When something happens by itself next: a choice in a vote locks, or a
    /// request to talk has waited long enough.
    pub fn due(&self) -> Option<i64> {
        self.game.due().into_iter().chain(self.talks.due()).min()
    }

    /// Does what is due by now. `None` if nothing is.
    pub fn catch_up(&self, now: i64) -> Option<Self> {
        let game = self.game.catch_up(now);
        let mut session = self.clone();
        let requests = session.talks.catch_up(now);
        let changed = requests || game.is_some();
        session.game = game.unwrap_or(session.game);
        changed.then_some(session)
    }

    /// Gives people's seats their new names, each from its old one. A seat that a
    /// storyteller has named differently stays as it is.
    pub fn rename(&self, names: &[(Uuid, String, String)]) -> Option<Self> {
        let mut session = self.clone();
        for (who, old, new) in names {
            if let Some(Part::Player { seat }) = self.part_of(*who)
                && self.game.seat(seat).is_some_and(|seat| seat.name == *old)
            {
                session.game.name_seat(seat, new);
            }
        }
        (session.game != self.game).then_some(session)
    }

    /// Stops a running vote where it is, when nobody is there to run it.
    pub fn hold(&self, now: i64) -> Option<Self> {
        let game = self.game.hold(now)?;
        Some(Self {
            game,
            ..self.clone()
        })
    }

    /// Pauses a vote that was running when the server stopped, before the first
    /// player whose choice wasn't locked.
    pub fn reopen(&self) -> Option<Self> {
        let game = self.game.reopen()?;
        Some(Self {
            game,
            ..self.clone()
        })
    }
}

/// Adds warnings of the session's own to what the game says.
fn with_warnings(
    game: Result<Game, Refusal>,
    warnings: [Option<Warning>; 2],
    acknowledged: &[Warning],
) -> Result<Game, Refusal> {
    // Who opened theirs, or stopped talking, since the storyteller was asked is no news.
    let known = |warning: &Warning| match warning {
        Warning::UnopenedMessages { seats } => acknowledged.iter().any(|one| {
            matches!(one, Warning::UnopenedMessages { seats: before }
                if seats.iter().all(|seat| before.contains(seat)))
        }),
        Warning::NightChats { seats } => acknowledged.iter().any(|one| {
            matches!(one, Warning::NightChats { seats: before }
                if seats.iter().all(|seat| before.contains(seat)))
        }),
        Warning::CharactersSeen => acknowledged.contains(warning),
        _ => false,
    };
    let own = warnings.into_iter().flatten();
    let own: Vec<Warning> = own.filter(|warning| !known(warning)).collect();
    if own.is_empty() {
        return game;
    }
    match game {
        Ok(_) => Err(Refusal::Warned(own)),
        Err(Refusal::Warned(mut warnings)) => {
            warnings.extend(own);
            Err(Refusal::Warned(warnings))
        }
        rejected => rejected,
    }
}

impl Command {
    /// What storytellers do about people rather than the game.
    fn runs_the_session(&self) -> bool {
        use Command::*;
        matches!(
            self,
            FreeSeat { .. }
                | RemovePerson { .. }
                | LetBackIn { .. }
                | Invite { .. }
                | TakeBackInvitation { .. }
                | StepDown
                | AnswerBoardRequest { .. }
                | WithdrawBoard { .. }
        )
    }

    /// What only changes a player's own screen.
    fn is_private(&self) -> bool {
        use Command::*;
        matches!(
            self,
            SetOwnCharacter { .. }
                | SetOwnAlignment { .. }
                | SetOwnBluffs { .. }
                | Suspect { .. }
                | AddNote { .. }
                | TurnNote { .. }
                | RewriteNote { .. }
                | RemoveNote { .. }
        )
    }
}
