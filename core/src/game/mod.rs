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

use crate::command::{Command, Refusal, Rejection, Says, Warning};
use crate::content::{Content, DeadVotes, Side};
use crate::session::Around;

pub(crate) use circle::clean_name;
pub use live_vote::{PACE_MS, Pointer, Run};
pub use seats::MOST_REMINDERS;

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
    /// Where it is while the phase is setting up. Everyone may know this, so it
    /// doesn't follow from who has a character.
    #[serde(default)]
    pub before: Before,
    /// When this night or day began. Games saved before this was kept don't know.
    #[serde(default)]
    pub since: Option<i64>,
    pub nominations: Vec<Nomination>,
    /// Who is marked for execution today. The storyteller still decides.
    #[serde(default)]
    pub marked: Option<Uuid>,
    /// Seats whose players have a hand up, apart from any vote.
    #[serde(default)]
    pub hands: Vec<Uuid>,
    pub timer: Timer,
    pub reveal: Option<Reveal>,
    pub way_back: Option<WayBack>,
    /// What each storyteller holds, by their account.
    #[serde(default)]
    pub held: BTreeMap<Uuid, Held>,
}

/// A character a storyteller has in play themselves, as some abilities allow, and
/// reminder tokens beside it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    pub character: Option<String>,
    #[serde(alias = "markers")]
    pub reminders: Vec<Reminder>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Phase {
    Setup,
    Night { number: u32 },
    Day { number: u32 },
    Ended,
}

impl Phase {
    /// Between the first night and the end.
    pub fn under_way(self) -> bool {
        matches!(self, Self::Night { .. } | Self::Day { .. })
    }
}

/// How far a game is that hasn't started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Before {
    /// Between two games, by day.
    #[default]
    Day,
    /// Between two games, at night.
    Night,
    /// Characters are assigned, and the next night is the first.
    Prepared,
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
    // Sessions saved before the rename called them markers.
    #[serde(alias = "markers")]
    pub reminders: Vec<Reminder>,
}

impl Seat {
    /// Whoever lives again has their final vote again, for their next death.
    pub(crate) fn come_back(&mut self) {
        if !self.dead {
            self.final_vote_spent = false;
        }
    }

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
            reminders: Vec::new(),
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
pub struct Reminder {
    pub id: Uuid,
    pub says: Says,
    /// Upside down, because it doesn't count for now.
    #[serde(default)]
    pub turned: bool,
    /// It says why they died, and goes once that is announced.
    #[serde(default)]
    pub cause: bool,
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
    /// How many are as many as today's highest vote had.
    #[serde(default)]
    pub tie: Option<u32>,
    #[serde(default)]
    pub aim: Aim,
    pub state: VoteState,
    /// Once the pointer has started.
    #[serde(default)]
    pub pointer: Option<Pointer>,
}

/// Where the number of votes that a nomination needs comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Aim {
    /// The pack's share of the players.
    #[default]
    Majority,
    /// More than an earlier vote of the day had.
    Highest,
    /// The storyteller.
    Chosen,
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
    pub nominations: Vec<Nomination>,
    #[serde(default)]
    pub marked: Option<Uuid>,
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
            before: Before::Day,
            since: None,
            nominations: Vec::new(),
            marked: None,
            hands: Vec::new(),
            timer: Timer::Stopped,
            reveal: None,
            way_back: None,
            held: BTreeMap::new(),
        }
    }

    /// A new game for the same people, in the same places.
    pub fn start_over(&self) -> Self {
        let seats = self.seats.iter();
        Self {
            seats: seats
                .map(|seat| Seat::new(seat.id, seat.name.clone()))
                .collect(),
            before: match self.before {
                Before::Night => Before::Night,
                Before::Day | Before::Prepared => Before::Day,
            },
            ..Self::new()
        }
    }

    /// Another game with the same seats, and the characters and mutators chosen
    /// for this one.
    pub fn new_game(&self) -> Self {
        Self {
            mutators: self.mutators.clone(),
            chosen: self.chosen.clone(),
            ..self.start_over()
        }
    }

    /// Whether a new game loses anything.
    pub fn has_begun(&self) -> bool {
        *self != self.new_game()
    }

    /// Whether starting over, as other files do, loses anything. Characters that
    /// were chosen go too.
    pub fn has_anything(&self) -> bool {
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
        table.number_seats();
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
        // After a game, the next one can be set up.
        let prepares = matches!(
            command,
            AddSeat { .. }
                | AddEmptySeat
                | RemoveSeat { .. }
                | RenameSeat { .. }
                | MoveSeat { .. }
                | SwapSeats { .. }
                | ShuffleSeats
                | ClearSeats
                | ChooseCharacters { .. }
                | AddMutator { .. }
                | RemoveMutator { .. }
        );
        if self.phase == Phase::Ended && !prepares {
            return Err(Rejection::GameEnded);
        }
        let revealing = matches!(
            command,
            StartReveal { .. } | RevealSeat { .. } | RevealWinner | CancelReveal | FinishReveal
        );
        // A reveal that ended the game stays to be seen, and holds nothing up.
        if self.reveal.is_some() && self.phase != Phase::Ended && !revealing {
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
        let setting_up = matches!(command, AssignCharacter { .. } | Deal);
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

    /// Gives a seat back the name of its place in the circle.
    pub(crate) fn number_seat(&mut self, id: Uuid) {
        if let Some(place) = self.seats.iter().position(|seat| seat.id == id) {
            self.seats[place].name = circle::numbered(place + 1);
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

    /// Whether it is night, in a game or between two.
    pub fn is_night(&self) -> bool {
        match self.phase {
            Phase::Night { .. } => true,
            Phase::Setup => self.before == Before::Night,
            Phase::Day { .. } | Phase::Ended => false,
        }
    }

    /// How many people need one of the chosen characters.
    pub fn players(&self) -> u32 {
        self.seats.iter().filter(|seat| !seat.traveller).count() as u32
    }

    /// How many bluffs there are, as everyone may know: as many as the size has,
    /// unless a mutator in play gives them anyway.
    pub fn bluffs_wanted(&self, content: &Content) -> u32 {
        self.bluffs_given_by(content, self.mutators.iter())
    }

    /// The same, as a storyteller knows it: a character chosen or dealt can
    /// give them too.
    pub fn bluffs_in_truth(&self, content: &Content) -> u32 {
        let dealt = self.seats.iter().filter_map(|seat| seat.character.as_ref());
        let held = self
            .held
            .values()
            .filter_map(|held| held.character.as_ref());
        self.bluffs_given_by(
            content,
            self.mutators
                .iter()
                .chain(&self.chosen)
                .chain(dealt)
                .chain(held),
        )
    }

    /// As many as the size has, or the largest size's number if one of these
    /// gives bluffs.
    fn bluffs_given_by<'a>(
        &self,
        content: &Content,
        mut in_play: impl Iterator<Item = &'a String>,
    ) -> u32 {
        let usual = content.size(self.players()).map_or(0, |size| size.bluffs);
        let given = in_play.any(|id| content.character(id).is_some_and(|one| one.gives_bluffs));
        if given {
            usual.max(content.most_bluffs())
        } else {
            usual
        }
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

            // Anything else is a storyteller, as the session has checked.
            SetCharacter { seat, character } if !self.is_seat(*seat) => {
                self.hold(*seat, character.as_deref())
            }
            SetCharacter { seat, character } => self.set_character(*seat, character.as_deref()),
            SetAlignment { seat, alignment } => {
                self.seat(*seat)?.alignment = *alignment;
                Ok(())
            }
            SetFinalVote { seat, spent } => {
                if self.content.votes.dead != DeadVotes::Once {
                    return Err(Rejection::NotAllowed);
                }
                self.seat(*seat)?.final_vote_spent = *spent;
                // Without a vote, a hand that hasn't counted yet goes down.
                if *spent {
                    let open = self.game.nominations.iter_mut();
                    for vote in open.filter(|vote| vote.state == VoteState::Open) {
                        let counted = vote
                            .pointer
                            .as_ref()
                            .is_some_and(|one| one.is_locked(*seat));
                        if !counted {
                            vote.voters.retain(|one| one != seat);
                        }
                    }
                }
                Ok(())
            }
            MarkDeath { seat } => self.mark(*seat, Change::Death),
            MarkReturn { seat } => self.mark(*seat, Change::Return),
            Unmark { seat } => self.unmark(*seat),
            Announce { seat } => self.announce(*seat),

            AddReminder { seat, says, .. } if !self.is_seat(*seat) => {
                self.add_held_reminder(*seat, says)
            }
            AddReminder { seat, says, cause } => self.add_reminder(*seat, says, *cause),
            TurnReminder { reminder, turned } => {
                self.reminder(*reminder)?.turned = *turned;
                Ok(())
            }
            RewriteReminder { reminder, text } => self.reminder(*reminder)?.says.rewrite(text),
            RemoveReminder { reminder } => self.remove_reminder(*reminder),

            Advance => self.advance(),
            GoBack => self.go_back(),

            Nominate { nominator, nominee } => self.nominate(*nominator, *nominee),
            SetNeeded { nomination, votes } => self.set_needed(*nomination, *votes),
            CloseVote { nomination } => self.close_vote(*nomination),
            Mark { nomination } => self.mark_nominee(*nomination),
            RemoveMark => self.remove_mark(),

            StartPointer {
                nomination,
                per_seat_ms,
                countdown,
            } => self.start_pointer(*nomination, *per_seat_ms, *countdown),
            PausePointer { nomination } => self.pause_pointer(*nomination),
            ResumePointer { nomination } => self.resume_pointer(*nomination),
            ResetPointer { nomination } => self.reset_pointer(*nomination),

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

    fn is_seat(&self, id: Uuid) -> bool {
        self.game.seats.iter().any(|seat| seat.id == id)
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
