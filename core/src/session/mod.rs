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
use crate::game::{Game, Given};
use crate::messages::Message;
use crate::part::Part;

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
    /// Who was shown it in this game, and so can't play in it.
    pub seen_board: BTreeSet<Uuid>,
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
    /// Who isn't connected, and since when.
    pub away: BTreeMap<Uuid, i64>,
    /// When the session will be deleted, while no storyteller is connected.
    pub ends_at: Option<i64>,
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
            seen_board: BTreeSet::new(),
            screens: Vec::new(),
            reached: BTreeSet::new(),
            number: 1,
            messages: Vec::new(),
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
            seen_board: BTreeSet::new(),
            screens: sitting.collect(),
            reached: BTreeSet::new(),
            number: self.number + 1,
            messages: Vec::new(),
            ..self.clone()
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
        let mut session = self.clone();
        match (part, command) {
            (_, Command::StartAnotherGame) => {
                let warning = Warning::ClearsGame;
                // Not whether players have notes: those are nobody's business.
                if self.game.has_begun() && !acknowledged.contains(&warning) {
                    return Err(Refusal::Warned(vec![warning]));
                }
                session = self.start_over();
            }
            (Part::Storyteller, Command::SendCharacters) => session.send_characters(content)?,
            (Part::Storyteller, command) if command.runs_the_session() => {
                session.run(who, command, given)?;
            }
            (Part::Storyteller, Command::SendMessage { seats, blocks }) => {
                session.send_message(content, who, seats, blocks, given)?;
            }
            (Part::Storyteller, _) => {
                let game = self.game.handle(content, command, acknowledged, given);
                let warning = match command {
                    Command::Advance => self.unopened(),
                    Command::Deal if !self.reached.is_empty() => Some(Warning::CharactersSeen),
                    _ => None,
                };
                session.game = with_warning(game, warning, acknowledged)?;
                session.follow_the_seats(&self.game, given.now);
                if *command == Command::Deal {
                    session.reached.clear();
                    session.hand_out(content);
                }
            }
            (Part::Player { seat }, Command::RaiseHand { raised }) => {
                session.game = self.game.raise_hand(content, seat, *raised, given.now)?;
            }
            (Part::Player { .. }, Command::OpenMessage { .. } | Command::ReplyToMessage { .. }) => {
                session.answer_message(content, who, command, given.now)?
            }
            (Part::Player { seat }, command) if command.is_private() => {
                session.write_down(content, who, seat, command, given)?;
            }
            (_, command) => session.move_about(who, command, given)?,
        }
        Ok(session)
    }

    /// When something happens by itself next: a choice in a vote locks.
    pub fn due(&self) -> Option<i64> {
        self.game.due()
    }

    /// Does what is due by now. `None` if nothing is.
    pub fn catch_up(&self, now: i64) -> Option<Self> {
        let game = self.game.catch_up(now)?;
        Some(Self {
            game,
            ..self.clone()
        })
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

/// Adds a warning of the session's own to what the game says.
fn with_warning(
    game: Result<Game, Refusal>,
    warning: Option<Warning>,
    acknowledged: &[Warning],
) -> Result<Game, Refusal> {
    // Who opened theirs since the storyteller was asked is no news.
    let known = |warning: &Warning| match warning {
        Warning::UnopenedMessages { seats } => acknowledged.iter().any(|one| {
            matches!(one, Warning::UnopenedMessages { seats: before }
                if seats.iter().all(|seat| before.contains(seat)))
        }),
        Warning::CharactersSeen => acknowledged.contains(warning),
        _ => false,
    };
    let Some(warning) = warning.filter(|warning| !known(warning)) else {
        return game;
    };
    match game {
        Ok(_) => Err(Refusal::Warned(vec![warning])),
        Err(Refusal::Warned(mut warnings)) => {
            warnings.push(warning);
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
