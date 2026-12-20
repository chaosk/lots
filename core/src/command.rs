//! What a person can ask for, and the two ways to be told no. See
//! `specs/002-storyteller-board/contracts/api.md`.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::content::Side;
use crate::messages::Block;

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
    /// With chosen assignments: every seated player is shown the character the
    /// board gives them now. Assigning doesn't show them then.
    SendCharacters,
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

    // Reminders.
    AddReminder {
        seat: Uuid,
        says: Says,
        /// Whether it says why they died, and so goes once that is announced.
        #[serde(default)]
        cause: bool,
        /// Whether the character's tokens that say the same stay where they are,
        /// however many the pack lists. Otherwise the one placed first goes.
        #[serde(default)]
        duplicates: bool,
    },
    /// Upside down, it doesn't count for now.
    TurnReminder {
        reminder: Uuid,
        turned: bool,
    },
    /// Only for one in the storyteller's own words.
    RewriteReminder {
        reminder: Uuid,
        text: String,
    },
    RemoveReminder {
        reminder: Uuid,
    },

    // Phases.
    Advance,
    GoBack,

    // Votes and the day.
    Nominate {
        nominator: Uuid,
        nominee: Uuid,
    },
    /// How many votes it takes, or nothing for what the rules say.
    SetNeeded {
        nomination: Uuid,
        votes: Option<u32>,
    },
    /// Before the pointer has started, while a character that allows it is on the
    /// script: only storytellers see the hands and the count.
    SetSecret {
        nomination: Uuid,
        secret: bool,
    },
    /// From a character with the pointing trait, in play at its time, while no vote
    /// is open. Who takes part is fixed now.
    StartPointing {
        character: String,
    },
    /// From a character with the trait, in play at its time: every dead player
    /// has their final vote again.
    GiveFinalVotesBack {
        character: String,
    },
    /// The 3-2-1 countdown, after which the arrows can't change.
    FreezePointing,
    /// Puts the pointing vote away. A fixed result stays in the history.
    EndPointing,
    /// Before the pointer has started, this takes the nomination back.
    CloseVote {
        nomination: Uuid,
    },
    /// Marks the nominee for execution instead of anyone marked earlier, and
    /// closes the vote. Nobody dies of it.
    Mark {
        nomination: Uuid,
    },
    RemoveMark,
    /// Sends the pointer around the circle, or around it again from the start.
    StartPointer {
        nomination: Uuid,
        per_seat_ms: u32,
        countdown: bool,
    },
    PausePointer {
        nomination: Uuid,
    },
    ResumePointer {
        nomination: Uuid,
    },
    /// Back to before the pointer started: no hands counted, nothing running.
    ResetPointer {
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

    // Messages at night.
    /// To whoever sits in these seats. None of them learns of the others.
    SendMessage {
        seats: Vec<Uuid>,
        blocks: Vec<Block>,
    },

    // Running the session.
    /// Makes the player in this seat a spectator.
    FreeSeat {
        seat: Uuid,
    },
    RemovePerson {
        person: Uuid,
    },
    LetBackIn {
        person: Uuid,
    },
    Invite {
        person: Uuid,
    },
    TakeBackInvitation {
        person: Uuid,
    },
    /// A storyteller is one no longer, even the last. Then anyone here can be one.
    StepDown,
    /// Someone becomes the storyteller of a session that has none.
    BecomeStoryteller,
    /// Agrees to a spectator's request to see the board, or declines it.
    AnswerBoardRequest {
        person: Uuid,
        agree: bool,
    },
    WithdrawBoard {
        person: Uuid,
    },
    /// The same people in the same places, with nothing left of this game.
    StartAnotherGame,

    // Who talks where.
    /// To a location, or with nothing to the main circle. Storytellers and
    /// spectators can also go to any chat.
    GoTo {
        to: Option<Uuid>,
    },
    /// By day, and only someone who can speak.
    InviteToChat {
        person: Uuid,
    },
    AskToJoin {
        chat: Uuid,
    },
    /// At night. Any storyteller can answer.
    AskForStoryteller,
    /// Asks a player at night.
    AskToChat {
        person: Uuid,
    },
    AnswerRequest {
        request: Uuid,
        yes: bool,
    },
    WithdrawRequest {
        request: Uuid,
    },
    LeaveNightChat,
    JoinNightChat {
        chat: Uuid,
    },
    /// Only a signal. Nobody is moved by it.
    CallBack,
    /// Goes along wherever this player goes.
    Follow {
        person: Uuid,
    },
    StopFollowing,

    // What others in the session may do. See `Part::allows`.
    AnswerInvitation {
        accept: bool,
    },
    Sit {
        seat: Uuid,
    },
    AskForBoard,
    StopAskingForBoard,
    LeaveSeat,
    /// In a running vote it is a vote. At any other time it only asks for
    /// attention.
    RaiseHand {
        raised: bool,
        /// More than one only for a dead player whose own notes allow it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hands: Option<u8>,
        /// What the hand shows, apart from a vote. Others learn it only once it
        /// is up.
        #[serde(default, skip_serializing_if = "Sign::is_hand")]
        sign: Sign,
    },
    /// A player taking part in a pointing vote points at a seat, or takes their
    /// arrow back.
    Point {
        at: Option<Uuid>,
    },
    /// A message from a storyteller, by the ID that this player knows.
    OpenMessage {
        message: Uuid,
    },
    ReplyToMessage {
        message: Uuid,
        blocks: Vec<Block>,
    },

    // A player's own screen, which nobody else ever sees.
    SetOwnCharacter {
        character: Option<String>,
    },
    SetOwnAlignment {
        alignment: Option<Side>,
    },
    SetOwnBluffs {
        characters: Vec<String>,
    },
    /// What this player thinks of someone else.
    Suspect {
        seat: Uuid,
        character: Option<String>,
        alignment: Option<Side>,
    },
    AddNote {
        seat: Uuid,
        says: Says,
        /// Whether their tokens that say the same stay where they are, however
        /// many the pack lists. Otherwise the one placed first goes, as on the
        /// storyteller's board.
        #[serde(default)]
        duplicates: bool,
    },
    TurnNote {
        note: Uuid,
        turned: bool,
    },
    RewriteNote {
        note: Uuid,
        text: String,
    },
    RemoveNote {
        note: Uuid,
    },
}

/// What a raised hand shows: only a hand, or a sign for a game of chance.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum Sign {
    #[default]
    Hand,
    Rock,
    Paper,
    Scissors,
}

impl Sign {
    pub const ALL: [Sign; 4] = [Sign::Hand, Sign::Rock, Sign::Paper, Sign::Scissors];

    pub fn is_hand(&self) -> bool {
        *self == Sign::Hand
    }

    pub fn name(self) -> &'static str {
        match self {
            Sign::Hand => "Hand",
            Sign::Rock => "Rock",
            Sign::Paper => "Paper",
            Sign::Scissors => "Scissors",
        }
    }
}

/// What a reminder says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", untagged)]
pub enum Says {
    Character { character: String, label: String },
    Custom { text: String },
}

/// A usual rule that a command breaks. Sending the command again with its
/// warnings acknowledged carries it out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Warning {
    /// They had nominated today, as often as the pack allows. No longer given. Kept so that what was saved before still reads.
    HasNominated { seat: Uuid },
    /// They had been nominated today as often. No longer given, for the same reason.
    WasNominated { seat: Uuid },
    /// No longer given: the dead nominate without a question. Kept so that
    /// what was saved before still reads.
    DeadNominator { seat: Uuid },
    /// It is chosen more than once, and nothing in play allows that.
    DuplicateCharacter { character: String },
    /// This bluff is in play, or isn't good.
    BluffInPlay { character: String },
    /// No longer given: a game can't start like that. Kept for the same reason.
    SeatsWithoutCharacters { seats: u32 },
    /// Every seat and what is attached to it will be gone.
    ClearsSeats,
    /// The game is already under way.
    ShufflesGame,
    /// Everything but the people and their places will be gone.
    ClearsGame,
    /// Assigning characters during a game starts another one.
    NewGame,
    /// Players have been sent theirs, and would now get others.
    CharactersSeen,
    /// These players haven't opened a message that will be gone by day.
    UnopenedMessages { seats: Vec<Uuid> },
    /// These players are talking to a storyteller, and the night is about to end.
    NightChats { seats: Vec<Uuid> },
}

/// Why a command can't be carried out at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    NotAllowed,
    NoFiles,
    NoSuchSeat,
    NoSuchCharacter,
    NoSuchReminder,
    NoSuchVote,
    NoSuchLabel,
    NotYourWords,
    BadName,
    BadText,
    BadTime,
    CircleFull,
    TooManyReminders,
    TooManyVotes,
    TooManyBluffs {
        most: u32,
    },
    VoteOpen,
    VoteClosed,
    OnlyInSetup,
    OnlyAtNight,
    OnlyByDay,
    CharactersDontMatch {
        characters: u32,
        seats: u32,
    },
    SeatsWithoutCharacters {
        seats: u32,
    },
    RandomOnly,
    NeverDealt,
    OnlyOnce,
    NotChosen,
    AssignedTooOften,
    NotDealt,
    AsAssigned,
    WrongKindOfCharacter,
    AlreadyDead,
    AlreadyLiving,
    NothingToAnnounce,
    TooLateToGoBack,
    NoTimer,
    RevealOpen,
    NoReveal,
    GameEnded,
    BadPace,
    NoPointer,
    PointerRuns,
    PointerDone,
    NotDoneYet,
    OnlyExecutions,
    NobodyMarked,
    BadNumber,
    ChoiceLocked,
    NoVoteLeft,
    DeadDontVote,
    SeatTaken,
    HasSeenTheBoard,
    NotHere,
    HasAStoryteller,
    AlreadyStoryteller,
    NotInvited,
    NotAsked,
    NoGameUnderWay,
    NotYou,
    NoSuchMessage,
    NobodyThere,
    BadMessage,
    TooManyMessages,
    NoVoice,
    NominationOpen,
    NoSuchConversation,
    NoSuchRequest,
    AskFirst,
    AlreadyTogether,
    OnlyListens,
    /// No character in this game has the trait that allows it.
    NoSuchTrait,
    /// The trait that allows it doesn't, at this time.
    NotNow,
    /// More hands than their own notes allow, or none.
    TooManyHands,
    /// Only the dead, and whoever allows it, vote in this one.
    OnlyTheDead,
    NotInPlay,
    NoPointing,
    PointingOpen,
    NotTakingPart,
    PointingFrozen,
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
            NoSuchReminder => "That reminder token is gone.",
            NoSuchVote => "That vote isn't in this game.",
            NoSuchLabel => "That character has no such reminder token.",
            NotYourWords => "Only a reminder token of your own can be rewritten.",
            BadName => "Use a name of 1 to 40 characters.",
            BadText => "Use 1 to 100 characters.",
            BadTime => "Choose a time between a second and three hours.",
            CircleFull => "The circle is full: 20 seats is the most.",
            TooManyReminders => "That seat has too many reminder tokens. Remove one first.",
            TooManyVotes => "This game has too many votes to add another.",
            TooManyBluffs { most } => {
                return match most {
                    0 => f.write_str("There are no bluffs at this number of players."),
                    _ => write!(f, "Choose at most {most} bluffs at this number of players."),
                };
            }
            VoteOpen => "Close the open vote first.",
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
            SeatsWithoutCharacters { seats } => {
                let (player, has) = (plural(*seats, "player"), if *seats == 1 { "has" } else { "have" });
                return write!(
                    f,
                    "{seats} {player} {has} no character. Assign characters again, or take away their seat."
                );
            }
            RandomOnly => "Characters are assigned at random in this game.",
            NeverDealt => {
                "That character is never assigned. Give it to a player once the game has started."
            }
            OnlyOnce => "Nothing in play allows that character more than once.",
            NotChosen => "Choose that character for the game first.",
            AssignedTooOften => "That character is already assigned.",
            NotDealt => "Assign characters first.",
            AsAssigned => "Characters stay as they were assigned.",
            WrongKindOfCharacter => "That kind of character can't go there.",
            AlreadyDead => "They are already dead.",
            AlreadyLiving => "They are already living.",
            NothingToAnnounce => "There is nothing to announce for that player.",
            TooLateToGoBack => "It's too late to go back.",
            NoTimer => "No timer is running.",
            RevealOpen => "Cancel or finish the final reveal first.",
            NoReveal => "The final reveal hasn't started.",
            GameEnded => "This game has ended.",
            BadPace => "Choose between half a second and 3 seconds for each player.",
            NoPointer => "The vote hasn't started.",
            PointerRuns => "The vote is already running.",
            PointerDone => "Everyone has already been asked.",
            NotDoneYet => "Wait until everyone has been asked.",
            OnlyExecutions => "Nobody is marked for an exile.",
            NobodyMarked => "Nobody is marked for execution.",
            BadNumber => "Choose between 1 and 20 votes.",
            ChoiceLocked => "Too late: the pointer has passed you.",
            NoVoteLeft => "You have used your final vote.",
            DeadDontVote => "The dead don't vote in this game.",
            SeatTaken => "Someone else sits there.",
            HasSeenTheBoard => "You have seen the board, so you can't play until the next game.",
            NotHere => "That person isn't in this session.",
            HasAStoryteller => "This session has a storyteller. Ask them to invite you.",
            AlreadyStoryteller => "They are already a storyteller.",
            NotInvited => "The invitation is gone.",
            NotAsked => "They are no longer asking.",
            NoGameUnderWay => "No game is under way.",
            NoSuchMessage => "That message is gone.",
            NobodyThere => "Nobody sits there who could read it.",
            BadMessage => "Fill in every part of the message, or take it away.",
            TooManyMessages => "There are too many messages to add another.",
            NoVoice => "There is no voice on this server.",
            NominationOpen => "Wait until the nomination is over.",
            NoSuchConversation => "That conversation is over.",
            NoSuchRequest => "That request is over.",
            AskFirst => "Ask to join that chat first.",
            AlreadyTogether => "You are already talking.",
            OnlyListens => "Spectators can only listen.",
            NoSuchTrait => "Nothing in this game allows that.",
            NotNow => "That isn't possible at this time.",
            TooManyHands => "You can't raise that many hands.",
            OnlyTheDead => "Only the dead vote in this one.",
            NotInPlay => "That character isn't in play.",
            NoPointing => "Nobody is pointing now.",
            PointingOpen => "Wait until the pointing is over.",
            NotTakingPart => "You aren't taking part in this.",
            PointingFrozen => "The arrows are fixed.",
            NotYou => "Use \u{201c}Step down\u{201d} or leave the session instead.",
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
