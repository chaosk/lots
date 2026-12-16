//! What a person can ask for, and the two ways to be told no. See
//! `specs/002-storyteller-board/contracts/api.md`.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::content::Side;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    // The circle. `to` is the place a seat will have, counted from 0.
    AddSeat {
        name: String,
        #[serde(default)]
        to: Option<usize>,
    },
    /// A seat for someone who isn't known yet, called by its number.
    AddEmptySeat,
    RemoveSeat {
        seat: Uuid,
    },
    RenameSeat {
        seat: Uuid,
        name: String,
    },
    MoveSeat {
        seat: Uuid,
        to: usize,
    },
    SwapSeats {
        seats: [Uuid; 2],
    },
    ShuffleSeats,
    ClearSeats,

    // Setting up.
    ChooseCharacters {
        characters: Vec<String>,
    },
    AddMutator {
        character: String,
    },
    RemoveMutator {
        character: String,
    },
    AssignCharacter {
        seat: Uuid,
        character: Option<String>,
    },
    Deal,
    SetBluffs {
        characters: Vec<String>,
    },

    // Seats.
    /// A traveller's character turns the seat into a traveller's, and any other character,
    /// or none, turns it back.
    SetCharacter {
        seat: Uuid,
        character: Option<String>,
    },
    SetAlignment {
        seat: Uuid,
        alignment: Option<Side>,
    },
    SetFinalVote {
        seat: Uuid,
        spent: bool,
    },
    MarkDeath {
        seat: Uuid,
    },
    MarkReturn {
        seat: Uuid,
    },
    /// Takes back a death or return that hasn't been announced.
    Unmark {
        seat: Uuid,
    },
    Announce {
        seat: Uuid,
    },

    // Markers.
    AddMarker {
        seat: Uuid,
        says: Says,
    },
    MoveMarker {
        marker: Uuid,
        seat: Uuid,
    },
    RemoveMarker {
        marker: Uuid,
    },

    // Phases and the night order.
    Advance,
    GoBack,
    TickStep {
        step: StepKey,
        done: bool,
    },

    // Votes and the day.
    Nominate {
        nominator: Uuid,
        nominee: Uuid,
    },
    SetVoter {
        nomination: Uuid,
        seat: Uuid,
        voted: bool,
    },
    CloseVote {
        nomination: Uuid,
    },
    CancelVote {
        nomination: Uuid,
    },

    // The timer.
    StartTimer {
        seconds: u32,
    },
    PauseTimer,
    ResumeTimer,
    ExtendTimer {
        seconds: u32,
    },
    StopTimer,

    // The final reveal.
    StartReveal {
        winner: Side,
    },
    RevealSeat {
        seat: Uuid,
    },
    RevealWinner,
    CancelReveal,
    FinishReveal,
}

/// What a marker says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", untagged)]
pub enum Says {
    Character { character: String, label: String },
    Custom { text: String },
}

/// One line of tonight's order. Two seats with the same character have one each.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepKey {
    pub id: String,
    pub seat: Option<Uuid>,
}

/// A usual rule that a command breaks. Sending the command again with its
/// warnings acknowledged carries it out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Warning {
    /// They have nominated today.
    HasNominated {
        seat: Uuid,
    },
    /// They have been nominated today.
    WasNominated {
        seat: Uuid,
    },
    DeadNominator {
        seat: Uuid,
    },
    FinalVoteSpent {
        seat: Uuid,
    },
    /// It is chosen more than once, and nothing in play allows that.
    DuplicateCharacter {
        character: String,
    },
    /// This bluff is in play, or isn't good.
    BluffInPlay {
        character: String,
    },
    SeatsWithoutCharacters {
        seats: u32,
    },
    /// Every seat and what is attached to it will be gone.
    ClearsSeats,
    /// The game is already under way.
    ShufflesGame,
}

/// Why a command can't be carried out at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    NotAllowed,
    NoFiles,
    NoSuchSeat,
    NoSuchCharacter,
    NoSuchMarker,
    NoSuchVote,
    NoSuchStep,
    NoSuchLabel,
    BadName,
    BadText,
    BadTime,
    CircleFull,
    TooManyMarkers,
    TooManyVotes,
    TooManyBluffs { most: u32 },
    VoteOpen,
    VoteClosed,
    OnlyInSetup,
    OnlyAtNight,
    OnlyByDay,
    CharactersDontMatch { characters: u32, seats: u32 },
    RandomOnly,
    NeverDealt,
    OnlyOnce,
    NotChosen,
    AssignedTooOften,
    NotDealt,
    WrongKindOfCharacter,
    AlreadyDead,
    AlreadyLiving,
    NothingToAnnounce,
    TooLateToGoBack,
    NoTimer,
    RevealOpen,
    NoReveal,
    GameEnded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Rejected(Rejection),
    Warned(Vec<Warning>),
}

impl From<Rejection> for Refusal {
    fn from(rejection: Rejection) -> Self {
        Self::Rejected(rejection)
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Rejection::*;
        f.write_str(match self {
            NotAllowed => "You can't do that in this game.",
            NoFiles => "Choose a rules pack and a script first.",
            NoSuchSeat => "That seat isn't in the circle.",
            NoSuchCharacter => "That character isn't in this game.",
            NoSuchMarker => "That marker is gone.",
            NoSuchVote => "That vote isn't in this game.",
            NoSuchStep => "That step isn't in tonight's order.",
            NoSuchLabel => "That character has no such marker.",
            BadName => "Use a name of 1 to 40 characters.",
            BadText => "Use 1 to 100 characters.",
            BadTime => "Choose a time between a second and three hours.",
            CircleFull => "The circle is full: 20 seats is the most.",
            TooManyMarkers => "That seat has too many markers. Remove one first.",
            TooManyVotes => "This game has too many votes to add another.",
            TooManyBluffs { most } => {
                return match most {
                    0 => f.write_str("There are no bluffs at this number of players."),
                    _ => write!(f, "Choose at most {most} bluffs at this number of players."),
                };
            }
            VoteOpen => "Close or cancel the open vote first.",
            VoteClosed => "That vote is over.",
            OnlyInSetup => "That is only possible before the first night.",
            OnlyAtNight => "That is only possible at night.",
            OnlyByDay => "That is only possible by day.",
            CharactersDontMatch { characters, seats } => {
                let (character, seat) =
                    (plural(*characters, "character"), plural(*seats, "player"));
                let (gap, fix) = if characters < seats {
                    (seats - characters, "Choose")
                } else {
                    (characters - seats, "Take away")
                };
                let more = if characters < seats { " more" } else { "" };
                return write!(
                    f,
                    "{characters} {character} for {seats} {seat}. {fix} {gap}{more} to assign them."
                );
            }
            RandomOnly => "Characters are assigned at random in this game.",
            NeverDealt => {
                "That character is never assigned. Give it to a player from their seat afterwards."
            }
            OnlyOnce => "Nothing in play allows that character more than once.",
            NotChosen => "Choose that character for the game first.",
            AssignedTooOften => "That character is already assigned.",
            NotDealt => "Assign characters first.",
            WrongKindOfCharacter => "That kind of character can't go there.",
            AlreadyDead => "They are already dead.",
            AlreadyLiving => "They are already living.",
            NothingToAnnounce => "There is nothing to announce for that player.",
            TooLateToGoBack => "It's too late to go back.",
            NoTimer => "No timer is running.",
            RevealOpen => "Cancel or finish the final reveal first.",
            NoReveal => "The final reveal hasn't started.",
            GameEnded => "This game has ended.",
        })
    }
}

fn plural(count: u32, one: &str) -> String {
    if count == 1 {
        one.into()
    } else {
        format!("{one}s")
    }
}
