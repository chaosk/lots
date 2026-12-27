//! The library, sessions and the live board. See
//! `specs/002-storyteller-board/contracts/api.md`.

use lots_core::command::{Command, Warning};
use lots_core::content::{Content, Problem};
use lots_core::game::Phase;
use lots_core::part::Part;
use lots_core::view::View;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use lots_core::talk::chat::{ONLY_BESIDE, Talk};
pub use lots_core::{command, content, game, messages, part, session, talk, view};

/// A rules pack to import. `text` is the file itself.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewPack {
    pub text: String,
}

/// A script to import, with the pack it is for: its text, or a link to it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewScript {
    #[serde(default)]
    pub text: String,
    /// Fetched by the server when there is no text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    pub pack: Uuid,
}

/// A saved rules pack or script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryEntry {
    pub id: Uuid,
    pub name: String,
    pub added_at: String,
    /// When a new version last replaced it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// The pack a script was checked with, while that is in the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<Uuid>,
    /// Where this version was fetched from, so it can be fetched again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// An admin made it public, so every member can play with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub public: bool,
    /// Someone else's public file, which only its owner changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub theirs: bool,
}

/// Making a file public, or private again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Publicity {
    pub public: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imported {
    pub entry: LibraryEntry,
    /// What the file asks for that LOTS can't do yet.
    pub unsupported: Vec<String>,
    /// For a new version that is the same as the one kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unchanged: bool,
    /// For a new version of a pack: the scripts for it that it can't read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub broken: Vec<String>,
}

/// A saved file and what is in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileDetails {
    pub entry: LibraryEntry,
    /// `None` for a script whose pack is no longer in the library, and for a
    /// file that this release can't read.
    pub content: Option<Content>,
    /// Why this release can't read it.
    pub problems: Vec<Problem>,
}

/// The files to play with, by their place in the library.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Files {
    pub pack: Uuid,
    pub script: Uuid,
}

/// Files for a session, which clears the game in it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct NewFiles {
    #[serde(flatten)]
    pub files: Files,
    /// Whether the storyteller knows what will be lost.
    #[serde(default)]
    pub confirmed: bool,
}

/// A session to create, or another code for one.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewSession {
    pub code: String,
    /// For a game at a table, which only its storyteller uses. Only when it is
    /// created.
    #[serde(
        default,
        rename = "inPerson",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub in_person: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: Uuid,
    pub code: String,
    /// The script's name, once one is chosen.
    pub script: Option<String>,
    pub phase: Phase,
    pub players: Vec<String>,
    /// What the pack calls the side that won, once the game has ended.
    pub winner: Option<String>,
    /// What this person is there.
    pub part: Part,
    /// Whether they may delete it.
    pub owner: bool,
    pub created_at: String,
    /// When it will be deleted, unless a storyteller returns first. `None`
    /// while one is there, and for a game in person, which is kept.
    pub deleted_at: Option<String>,
    /// A game at a table, which only its storyteller uses.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_person: bool,
}

/// What a link to a session shows where it is posted, for anyone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkPreview {
    pub title: String,
    pub description: String,
}

/// The session that a code opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entered {
    pub id: Uuid,
}

/// From the browser, over the live connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Said {
    /// Answered at once with the server's clock. The number is the browser's.
    Ping {
        ping: i64,
    },
    Asked(Asked),
    Chat(NewMessage),
    Voice(VoiceSaid),
}

/// What a page says about its sound.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "voice", rename_all = "camelCase")]
pub enum VoiceSaid {
    /// This page wants the person's sound, and no other.
    Here,
    /// It is connected, and may be let speak.
    Arrived { conversation: String },
    /// The voice server let go.
    Lost { conversation: String },
}

/// How a page gets into a conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub conversation: String,
    pub url: String,
    /// Good once, soon, and only to listen.
    pub pass: String,
    /// Whether the others can see that they are there. It takes a new connection to
    /// change that.
    pub shown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceState {
    Working,
    /// The voice server doesn't answer.
    Missing,
    /// Another page of theirs has the sound.
    Elsewhere,
}

/// Something to write.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewMessage {
    /// Chosen by the browser, like a command's, and answered the same way.
    pub id: Uuid,
    pub to: Talk,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: Uuid,
    pub talk: Talk,
    pub from: Uuid,
    pub name: String,
    /// The name of the other one, if `talk` is with one person, or of both
    /// players.
    pub with: Option<String>,
    pub text: String,
    /// In milliseconds since 1970.
    pub at: i64,
}

pub const CHAT_MAX: usize = 500;
/// How long everyone but storytellers sees a message.
pub const CHAT_SHOWN_MS: i64 = 5 * 60_000;

/// How someone likes the votes they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteSettings {
    pub per_seat_ms: u32,
    pub countdown: bool,
}

impl Default for VoteSettings {
    fn default() -> Self {
        Self {
            per_seat_ms: 700,
            countdown: true,
        }
    }
}

/// What someone chooses for themselves on the board, kept with their account and
/// the same whatever their part. How they run votes is kept apart, in
/// [`VoteSettings`]. Sound and devices stay with each browser.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    /// The night order beside each token, for storytellers.
    pub night_numbers: bool,
    /// Whether a character's token placed again leaves the others where they
    /// are, for storytellers. Otherwise it is out only as often as the pack lists.
    pub duplicate_reminders: bool,
    /// A list of bluffs to note, for players.
    pub show_bluffs: bool,
    pub hotkeys: bool,
    /// Whether buttons show their keys, while hotkeys are on.
    pub key_hints: bool,
    /// Keys chosen instead of the usual ones, by shortcut. None switches one off.
    pub keys: std::collections::BTreeMap<String, Option<String>>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            night_numbers: false,
            duplicate_reminders: false,
            show_bluffs: false,
            hotkeys: true,
            key_hints: true,
            keys: std::collections::BTreeMap::new(),
        }
    }
}

impl Preferences {
    pub const MOST_KEYS: usize = 64;
    pub const LONGEST_NAME: usize = 32;

    /// Whether it is small enough to keep.
    pub fn fits(&self) -> bool {
        let short = |text: &str| !text.is_empty() && text.len() <= Self::LONGEST_NAME;
        self.keys.len() <= Self::MOST_KEYS
            && self
                .keys
                .iter()
                .all(|(id, key)| short(id) && key.as_deref().is_none_or(short))
    }
}

/// Something to do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    /// Chosen by the browser. The same one never takes effect twice.
    pub command_id: Uuid,
    pub command: Command,
    #[serde(default)]
    pub acknowledged: Vec<Warning>,
}

/// From the server, over the live connection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Told {
    View {
        /// Counts the views sent on this connection, from 1.
        number: u64,
        /// The server's clock, in milliseconds since 1970.
        now: i64,
        /// The session's code now. It can change while people are there.
        code: String,
        /// Changes when the session gets other files.
        content: String,
        view: View,
    },
    /// What changed in the view since the one before, which has `number` - 1.
    /// The code and the files are the same; when they change, a whole view
    /// comes.
    Changes {
        number: u64,
        now: i64,
        changes: Vec<crate::changes::Change>,
    },
    /// New messages that this person may read. `afresh` means that these are all
    /// there are.
    Chat {
        afresh: bool,
        messages: Vec<ChatMessage>,
    },
    /// A player wrote to the one beside them. Everyone sees that, between which
    /// seats, and how long it was, but not what it said.
    Passed {
        from: Uuid,
        to: Uuid,
        length: u32,
    },
    Pong {
        ping: i64,
        now: i64,
    },
    /// Where this page should be connected for sound and pictures.
    Voice {
        state: VoiceState,
        /// The main circle, a location or a chat.
        here: Option<Entry>,
        /// A night chat, besides the main circle.
        aside: Option<Entry>,
        /// By day, away from the circle: its cameras, to look at only.
        #[serde(default)]
        watch: Option<Entry>,
    },
    Accepted {
        command_id: Uuid,
    },
    Warning {
        command_id: Uuid,
        warnings: Vec<Warning>,
    },
    Rejected {
        command_id: Uuid,
        reason: String,
    },
}

/// Why the server closed a live connection, as a WebSocket close code.
pub mod closed {
    /// Try again: the session is somewhere else now, or changed its files.
    pub const RECONNECT: u16 = 4000;
    /// The device was signed out.
    pub const SIGNED_OUT: u16 = 4001;
    /// A storyteller removed this person.
    pub const REMOVED: u16 = 4003;
    /// A storyteller deleted the session.
    pub const GONE: u16 = 4004;
    /// No storyteller came back, so the session is deleted.
    pub const STORYTELLER_GONE: u16 = 4005;
    /// This person has the session open in too many places.
    pub const TOO_MANY: u16 = 4006;
}

/// What can't be mistaken for something else: no 0, 1, i, l or o. The other
/// vowels are missing too, so that no code contains an unfortunate word.
const CLEAR: &[u8; 28] = b"23456789bcdfghjkmnpqrstvwxyz";

pub const CODE_MIN: usize = 4;
pub const CODE_MAX: usize = 40;

/// A session's code as it is kept, or why it can't be used.
pub fn clean_session_code(raw: &str) -> Result<String, &'static str> {
    let parts = raw.split(|one: char| one == '-' || one.is_whitespace());
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    let code = parts.join("-").to_ascii_lowercase();
    let fits = |one: char| one == '-' || one.is_ascii_lowercase() || one.is_ascii_digit();
    if !code.chars().all(fits) {
        return Err("Use only letters a to z, digits and hyphens in the session code.");
    }
    if !(CODE_MIN..=CODE_MAX).contains(&code.len()) {
        return Err("Use a session code of 4 to 40 characters.");
    }
    Ok(code)
}

/// A code nobody can guess, in two groups that are easy to read out. `random`
/// has to come from a secure source.
pub fn random_session_code(mut random: impl FnMut() -> u8) -> String {
    let mut code = String::new();
    while code.len() < 9 {
        if code.len() == 4 {
            code.push('-');
        }
        // Throwing the rest away keeps every letter equally likely.
        if let Some(letter) = CLEAR.get(usize::from(random() % 32)) {
            code.push(char::from(*letter));
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_tidied() {
        let cases = [
            ("k7mr-2xpd", "k7mr-2xpd"),
            ("  K7MR-2XPD ", "k7mr-2xpd"),
            ("Friday night crew", "friday-night-crew"),
            ("a  b - c", "a-b-c"),
            ("--abcd--", "abcd"),
            ("2026", "2026"),
        ];
        for (raw, clean) in cases {
            assert_eq!(clean_session_code(raw).as_deref(), Ok(clean), "{raw}");
        }
        let longest = "a".repeat(40);
        assert_eq!(clean_session_code(&longest), Ok(longest));
    }

    #[test]
    fn codes_that_cannot_be_addresses_are_refused() {
        let too_long = "a".repeat(41);
        for raw in [
            "",
            "abc",
            "a-b",
            "----",
            "   ",
            "caf\u{e9}s",
            "a/bcd",
            "ab_cd",
            &too_long,
        ] {
            assert!(clean_session_code(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn random_codes_are_easy_to_read_and_spell_no_words() {
        let mut byte = 0u8;
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..64 {
            let code = random_session_code(|| {
                byte = byte.wrapping_add(1);
                byte
            });
            assert_eq!(code.len(), 9);
            assert_eq!(code.as_bytes()[4], b'-');
            assert_eq!(clean_session_code(&code).as_deref(), Ok(code.as_str()));
            assert!(
                !code.contains(['0', '1', 'l', 'a', 'e', 'i', 'o', 'u']),
                "{code}"
            );
            seen.extend(code.chars().filter(|one| *one != '-'));
        }
        assert_eq!(seen.len(), 28);
    }
}
