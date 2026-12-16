//! The library, rooms and the live board. See
//! `specs/002-storyteller-board/contracts/api.md`.

use lots_core::command::{Command, Warning};
use lots_core::content::{Content, Problem, Side};
use lots_core::game::Phase;
use lots_core::view::View;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use lots_core::{command, content, game, part, view};

/// A rules pack to import. `text` is the file itself.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewPack {
    pub text: String,
}

/// A script to import, with the pack it is for.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewScript {
    pub text: String,
    pub pack: Uuid,
}

/// A saved rules pack or script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryEntry {
    pub id: Uuid,
    pub name: String,
    pub added_at: String,
    /// The pack a script was checked with, while that is in the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imported {
    pub entry: LibraryEntry,
    /// What the file asks for that LOTS can't do yet.
    pub unsupported: Vec<String>,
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

/// Files for a room, which clears the game in it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct NewFiles {
    #[serde(flatten)]
    pub files: Files,
    /// Whether the storyteller knows what will be lost.
    #[serde(default)]
    pub confirmed: bool,
}

/// A room to create.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewRoom {
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomSummary {
    pub code: String,
    /// The script's name, once one is chosen.
    pub script: Option<String>,
    pub phase: Phase,
    pub players: Vec<String>,
    /// Once the game has ended.
    pub winner: Option<Side>,
    pub created_at: String,
    /// When it will be deleted, unless its storyteller returns first. `None`
    /// while its board is open.
    pub deleted_at: Option<String>,
}

/// From the browser, over the live connection.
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
        /// Changes when the room gets other files.
        content: String,
        view: View,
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
    /// Try again: the room is somewhere else now, or changed its files.
    pub const RECONNECT: u16 = 4000;
    /// The session has ended.
    pub const SIGNED_OUT: u16 = 4001;
    /// The room is deleted.
    pub const GONE: u16 = 4004;
}

/// What can't be mistaken for something else: no 0, 1, i, l or o. The other
/// vowels are missing too, so that no code contains an unfortunate word.
const CLEAR: &[u8; 28] = b"23456789bcdfghjkmnpqrstvwxyz";

pub const CODE_MIN: usize = 4;
pub const CODE_MAX: usize = 40;

/// A room's code as it is kept, or why it can't be used.
pub fn clean_room_code(raw: &str) -> Result<String, &'static str> {
    let parts = raw.split(|one: char| one == '-' || one.is_whitespace());
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    let code = parts.join("-").to_ascii_lowercase();
    let fits = |one: char| one == '-' || one.is_ascii_lowercase() || one.is_ascii_digit();
    if !code.chars().all(fits) {
        return Err("Use only letters a to z, digits and hyphens in the room code.");
    }
    if !(CODE_MIN..=CODE_MAX).contains(&code.len()) {
        return Err("Use a room code of 4 to 40 characters.");
    }
    Ok(code)
}

/// A code nobody can guess, in two groups that are easy to read out. `random`
/// has to come from a secure source.
pub fn random_room_code(mut random: impl FnMut() -> u8) -> String {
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
            assert_eq!(clean_room_code(raw).as_deref(), Ok(clean), "{raw}");
        }
        let longest = "a".repeat(40);
        assert_eq!(clean_room_code(&longest), Ok(longest));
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
            assert!(clean_room_code(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn random_codes_are_easy_to_read_and_spell_no_words() {
        let mut byte = 0u8;
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..64 {
            let code = random_room_code(|| {
                byte = byte.wrapping_add(1);
                byte
            });
            assert_eq!(code.len(), 9);
            assert_eq!(code.as_bytes()[4], b'-');
            assert_eq!(clean_room_code(&code).as_deref(), Ok(code.as_str()));
            assert!(
                !code.contains(['0', '1', 'l', 'a', 'e', 'i', 'o', 'u']),
                "{code}"
            );
            seen.extend(code.chars().filter(|one| *one != '-'));
        }
        assert_eq!(seen.len(), 28);
    }
}
