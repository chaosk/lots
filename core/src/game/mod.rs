//! A game and how commands change it.

mod circle;
mod day;
mod live_vote;
mod night;
mod reveal;
mod seats;
mod setup;
mod timer;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Command, Refusal, Rejection, Says, StepKey, Warning};
use crate::content::{Content, Side};
use crate::session::Around;

pub use live_vote::{PACE_MS, Pointer, Run};

/// The most people a circle holds.
pub const MOST_SEATS: usize = 20;
/// How long after a phase change the storyteller can go back.
pub const WAY_BACK_MS: i64 = 30_000;

/// What the core can't know by itself.
pub struct Given<'a> {
    /// Milliseconds since 1970.
    pub now: i64,
    pub random: &'a mut dyn FnMut() -> u64,
    pub around: &'a Around,
}

impl Given<'_> {
    pub(crate) fn new_id(&mut self) -> Uuid {
        let (high, low) = ((self.random)(), (self.random)());
        let mut bytes = [0; 16];
        bytes[..8].copy_from_slice(&high.to_be_bytes());
        bytes[8..].copy_from_slice(&low.to_be_bytes());
        uuid::Builder::from_random_bytes(bytes).into_uuid()
    }
}

/// Everything about one game. It is saved whole after every change, so fields
/// added later need a `serde(default)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    /// Clockwise.
    pub seats: Vec<Seat>,
    /// Names of seats that have left, for the history.
    pub gone: BTreeMap<Uuid, String>,
    pub mutators: Vec<String>,
    pub chosen: Vec<String>,
    /// Who gets which of the chosen characters, where the storyteller may decide.
    pub assigned: BTreeMap<Uuid, String>,
    pub bluffs: Vec<String>,
    pub phase: Phase,
    /// When this night or day began. Games saved before this was kept don't know.
    #[serde(default)]
    pub since: Option<i64>,
    /// Finished steps of this night.
    pub ticks: Vec<StepKey>,
    pub nominations: Vec<Nomination>,
    pub timer: Timer,
    pub reveal: Option<Reveal>,
    pub way_back: Option<WayBack>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Phase {
    Setup,
    Night { number: u32 },
    Day { number: u32 },
    Ended,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    pub id: Uuid,
    pub name: String,
    /// Whether `character` is a traveller's.
    pub traveller: bool,
    /// The first character they had, other than a traveller's. Only dealing again
    /// changes it.
    pub dealt: Option<String>,
    pub character: Option<String>,
    pub alignment: Option<Side>,
    /// What everyone sees.
    pub dead: bool,
    /// What only storytellers see yet.
    pub unannounced: Option<Change>,
    pub final_vote_spent: bool,
    pub markers: Vec<Marker>,
}

impl Seat {
    /// Somebody living, without a character.
    fn new(id: Uuid, name: String) -> Self {
        Self {
            id,
            name,
            traveller: false,
            dealt: None,
            character: None,
            alignment: None,
            dead: false,
            unannounced: None,
            final_vote_spent: false,
            markers: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Death,
    Return,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    pub id: Uuid,
    pub says: Says,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nomination {
    pub id: Uuid,
    pub day: u32,
    /// When it was made. Zero for those saved before this was kept.
    #[serde(default)]
    pub at: i64,
    pub nominator: Uuid,
    pub nominee: Uuid,
    pub kind: VoteKind,
    pub voters: Vec<Uuid>,
    /// Fixed when the vote closes, so later deaths don't rewrite history.
    pub required: u32,
    pub state: VoteState,
    /// Once the pointer has started. Votes can also be recorded without it.
    #[serde(default)]
    pub pointer: Option<Pointer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoteKind {
    Execution,
    Exile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum VoteState {
    Open,
    Closed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Timer {
    Stopped,
    Paused {
        left_ms: i64,
    },
    /// Nothing happens when the end comes.
    Running {
        ends_at: i64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reveal {
    pub winner: Side,
    pub winner_shown: bool,
    pub seats: Vec<Uuid>,
}

/// The phase before this one, as it was left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WayBack {
    pub until: i64,
    pub phase: Phase,
    #[serde(default)]
    pub since: Option<i64>,
    pub ticks: Vec<StepKey>,
    pub nominations: Vec<Nomination>,
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    /// An empty game.
    pub fn new() -> Self {
        Self {
            seats: Vec::new(),
            gone: BTreeMap::new(),
            mutators: Vec::new(),
            chosen: Vec::new(),
            assigned: BTreeMap::new(),
            bluffs: Vec::new(),
            phase: Phase::Setup,
            since: None,
            ticks: Vec::new(),
            nominations: Vec::new(),
            timer: Timer::Stopped,
            reveal: None,
            way_back: None,
        }
    }

    /// A new game for the same people, in the same places.
    pub fn start_over(&self) -> Self {
        let seats = self.seats.iter();
        Self {
            seats: seats
                .map(|seat| Seat::new(seat.id, seat.name.clone()))
                .collect(),
            ..Self::new()
        }
    }

    /// Whether starting over loses anything.
    pub fn has_begun(&self) -> bool {
        *self != self.start_over()
    }

    /// The game after a command, or why nothing happened.
    pub fn handle(
        &self,
        content: &Content,
        command: &Command,
        acknowledged: &[Warning],
        given: &mut Given,
    ) -> Result<Self, Refusal> {
        if content.is_none() && !needs_no_files(command) {
            return Err(Rejection::NoFiles.into());
        }
        let game = self.catch_up(given.now).unwrap_or_else(|| self.clone());
        game.check_moment(command)?;
        let mut table = Table {
            game,
            content,
            given,
            warnings: Vec::new(),
        };
        table.carry_out(command)?;
        table.follow_the_open_vote();
        let Table {
            game, mut warnings, ..
        } = table;
        warnings.dedup();
        if warnings.iter().all(|one| acknowledged.contains(one)) {
            Ok(game)
        } else {
            Err(Refusal::Warned(warnings))
        }
    }

    /// Whether this is a time for such a command at all.
    fn check_moment(&self, command: &Command) -> Result<(), Rejection> {
        use Command::*;
        if self.phase == Phase::Ended {
            return Err(Rejection::GameEnded);
        }
        let revealing = matches!(
            command,
            StartReveal { .. } | RevealSeat { .. } | RevealWinner | CancelReveal | FinishReveal
        );
        if self.reveal.is_some() && !revealing {
            return Err(Rejection::RevealOpen);
        }
        let waits_for_the_vote = matches!(
            command,
            AddSeat { .. }
                | AddEmptySeat
                | RemoveSeat { .. }
                | RenameSeat { .. }
                | MoveSeat { .. }
                | SwapSeats { .. }
                | ShuffleSeats
                | ClearSeats
                | Advance
                | GoBack
                | Nominate { .. }
                | StartReveal { .. }
        );
        if waits_for_the_vote && self.open_vote().is_some() {
            return Err(Rejection::VoteOpen);
        }
        let setting_up = matches!(
            command,
            ChooseCharacters { .. } | AssignCharacter { .. } | Deal
        );
        if setting_up && self.phase != Phase::Setup {
            return Err(Rejection::OnlyInSetup);
        }
        Ok(())
    }

    /// Puts someone's name on a seat.
    pub(crate) fn name_seat(&mut self, id: Uuid, name: &str) {
        if let Some(seat) = self.seats.iter_mut().find(|seat| seat.id == id) {
            seat.name = name.into();
        }
    }

    pub fn seat(&self, id: Uuid) -> Option<&Seat> {
        self.seats.iter().find(|seat| seat.id == id)
    }

    pub fn open_vote(&self) -> Option<&Nomination> {
        self.nominations
            .iter()
            .find(|vote| vote.state == VoteState::Open)
    }

    /// How many people need one of the chosen characters.
    pub fn players(&self) -> u32 {
        self.seats.iter().filter(|seat| !seat.traveller).count() as u32
    }

    /// Whether a mutator in play lets the storyteller choose who gets what.
    pub fn may_assign(&self, content: &Content) -> bool {
        self.mutators
            .iter()
            .filter_map(|id| content.character(id))
            .any(|character| character.chooses_assignments)
    }

    fn day(&self) -> Result<u32, Rejection> {
        match self.phase {
            Phase::Day { number } => Ok(number),
            _ => Err(Rejection::OnlyByDay),
        }
    }
}

/// Whether a command only concerns the circle and the timer.
fn needs_no_files(command: &Command) -> bool {
    use Command::*;
    matches!(
        command,
        AddSeat { .. }
            | AddEmptySeat
            | RemoveSeat { .. }
            | RenameSeat { .. }
            | MoveSeat { .. }
            | SwapSeats { .. }
            | ShuffleSeats
            | ClearSeats
            | StartTimer { .. }
            | PauseTimer
            | ResumeTimer
            | ExtendTimer { .. }
            | StopTimer
    )
}

/// A game while one command changes it.
struct Table<'a, 'b> {
    game: Game,
    content: &'a Content,
    given: &'a mut Given<'b>,
    warnings: Vec<Warning>,
}

type Outcome = Result<(), Rejection>;

impl Table<'_, '_> {
    fn carry_out(&mut self, command: &Command) -> Outcome {
        use Command::*;
        match command {
            AddSeat { name, to } => self.add_seat(name, *to),
            AddEmptySeat => self.add_empty_seat(),
            RemoveSeat { seat } => self.remove_seat(*seat),
            RenameSeat { seat, name } => self.rename_seat(*seat, name),
            MoveSeat { seat, to } => self.move_seat(*seat, *to),
            SwapSeats { seats } => self.swap_seats(*seats),
            ShuffleSeats => self.shuffle_seats(),
            ClearSeats => self.clear_seats(),

            ChooseCharacters { characters } => self.choose_characters(characters),
            AddMutator { character } => self.add_mutator(character),
            RemoveMutator { character } => self.remove_mutator(character),
            AssignCharacter { seat, character } => {
                self.assign_character(*seat, character.as_deref())
            }
            Deal => self.deal(),
            SetBluffs { characters } => self.set_bluffs(characters),

            SetCharacter { seat, character } => self.set_character(*seat, character.as_deref()),
            SetAlignment { seat, alignment } => {
                self.seat(*seat)?.alignment = *alignment;
                Ok(())
            }
            SetFinalVote { seat, spent } => {
                self.seat(*seat)?.final_vote_spent = *spent;
                Ok(())
            }
            MarkDeath { seat } => self.mark(*seat, Change::Death),
            MarkReturn { seat } => self.mark(*seat, Change::Return),
            Unmark { seat } => {
                self.seat(*seat)?.unannounced = None;
                Ok(())
            }
            Announce { seat } => self.announce(*seat),

            AddMarker { seat, says } => self.add_marker(*seat, says),
            MoveMarker { marker, seat } => self.move_marker(*marker, *seat),
            RemoveMarker { marker } => self.take_marker(*marker).map(drop),

            Advance => self.advance(),
            GoBack => self.go_back(),
            TickStep { step, done } => self.tick(step, *done),

            Nominate { nominator, nominee } => self.nominate(*nominator, *nominee),
            SetVoter {
                nomination,
                seat,
                voted,
            } => self.set_voter(*nomination, *seat, *voted),
            CloseVote { nomination } => self.close_vote(*nomination),
            CancelVote { nomination } => {
                self.open(*nomination)?.state = VoteState::Cancelled;
                Ok(())
            }

            StartPointer {
                nomination,
                per_seat_ms,
                countdown,
            } => self.start_pointer(*nomination, *per_seat_ms, *countdown),
            PausePointer { nomination } => self.pause_pointer(*nomination),
            ResumePointer { nomination } => self.resume_pointer(*nomination),

            StartTimer { seconds } => self.start_timer(*seconds),
            PauseTimer => self.pause_timer(),
            ResumeTimer => self.resume_timer(),
            ExtendTimer { seconds } => self.extend_timer(*seconds),
            StopTimer => {
                self.game.timer = Timer::Stopped;
                Ok(())
            }

            StartReveal { winner } => self.start_reveal(*winner),
            RevealSeat { seat } => self.reveal_seat(*seat),
            RevealWinner => {
                self.revealing()?.winner_shown = true;
                Ok(())
            }
            CancelReveal => {
                self.revealing()?;
                self.game.reveal = None;
                Ok(())
            }
            FinishReveal => self.finish_reveal(),
            // For people, not for the game. See `Session::handle`.
            _ => Err(Rejection::NotAllowed),
        }
    }

    fn seat(&mut self, id: Uuid) -> Result<&mut Seat, Rejection> {
        self.game
            .seats
            .iter_mut()
            .find(|seat| seat.id == id)
            .ok_or(Rejection::NoSuchSeat)
    }

    fn new_id(&mut self) -> Uuid {
        self.given.new_id()
    }

    /// Puts things in a random order, every order as likely as any other.
    fn shuffle<T>(&mut self, things: &mut [T]) {
        for last in (1..things.len()).rev() {
            let chance = u128::from((self.given.random)());
            let pick = (chance * (last as u128 + 1)) >> 64;
            things.swap(last, pick as usize);
        }
    }
}
