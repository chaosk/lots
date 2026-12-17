//! A session: the game in it, the people around it, and what each has written
//! down.

mod people;
mod screens;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Command, Refusal, Rejection, Warning};
use crate::content::Content;
use crate::game::{Game, Given};
use crate::part::Part;

pub use screens::{Note, Screen, Suspicion};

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
    /// Whether the characters now assigned have been sent out.
    pub sent: bool,
    /// Counts the games played here, from 1.
    pub number: u32,
    pub game: Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub part: Part,
    /// When they got this part.
    pub since: i64,
}

/// Someone who sits beside a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beside {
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
            sent: false,
            number: 1,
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
            sent: false,
            number: self.number + 1,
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
            (Part::Storyteller, Command::SendCharacters) => session.send_characters()?,
            (Part::Storyteller, command) if command.runs_the_session() => {
                session.run(who, command, given)?;
            }
            (Part::Storyteller, _) => {
                session.game = self.game.handle(content, command, acknowledged, given)?;
                if *command == Command::Deal {
                    session.sent = false;
                }
                session.follow_the_seats(&self.game, given.now);
            }
            (Part::Player { seat }, Command::RaiseHand { raised }) => {
                session.game = self.game.raise_hand(seat, *raised, given.now)?;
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
                | RemoveNote { .. }
        )
    }
}
