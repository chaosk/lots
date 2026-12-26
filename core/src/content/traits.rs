//! What a character's `special` entries make it do. Each entry is read here once,
//! with its options; the rest of the core asks a character's traits.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::fields::{Fields, Problems};
use super::{CharacterType, Side};

/// When an action can be taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Time {
    /// The entry doesn't say.
    #[default]
    Any,
    /// Before the first night.
    Pregame,
    Day,
    Night,
    /// The entry names a time that LOTS doesn't know, so never.
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Trait {
    /// While it is in play, the storyteller may choose who gets which character,
    /// and may send everyone their character again.
    ChoosesAssignments { time: Time },
    /// Nobody draws it. The storyteller gives it to someone by hand.
    NeverDealt,
    /// Several players can have it.
    Repeats,
    /// While it is in play, several players can have the same character of this
    /// side.
    LetsRepeat { side: Side },
    /// Whoever has a reminder with this label really is this character, whatever
    /// they played as. The final reveal shows it.
    ReplacesCharacter { label: Option<String> },
    /// The storyteller shows its player a copy of the board.
    SeesBoard { time: Time },
    /// While it is in play, there are bluffs whatever the number of players.
    GivesBluffs,
    /// While it is in play, players are sent no character and no side: only that
    /// this keeps them from them. LOTS's own entry.
    CharactersUnknown,
    /// While it is on the script, storytellers may make a vote secret.
    SecretVotes,
    /// Each face-up token of it on a seat multiplies that seat's vote.
    Multiplier { value: i32 },
    /// A dead player with its token in their own notes may raise up to this many
    /// hands.
    ExtraHands { most: u8 },
    /// While it has its ability and a living player has it, only the dead and
    /// that player vote for executions.
    DeadOnly,
    /// From the mutator, every dead player gets their final vote back.
    FinalVotesBack { time: Time },
    /// Storytellers can start a vote by pointing, for the players of this character type, or
    /// for every player.
    Pointing {
        time: Time,
        character_type: Option<String>,
    },
    /// Everyone sees its reminder tokens.
    PublicReminders,
    /// A seat with its face-up token counts as this character type in lists of a character type's
    /// players.
    ReplaceType { character_type: String },
    /// A seat with its token `token` also shows this character in the night order,
    /// at that seat's character's step. With `when`, only while its token with
    /// that text lies on the seat of whoever has this character.
    TakesTurn { token: String, when: Option<String> },
}

/// What an entry turned out to be.
pub enum Read {
    Trait(Trait),
    /// LOTS doesn't know it. Its name, to report.
    Unknown(String),
    /// Something is wrong with it, so it does nothing. Why, to report.
    Wrong(String),
    /// Nothing to say: the entry itself has problems.
    Nothing,
}

/// Reads one `special` entry of the character called `name`. `labels` are the
/// texts its reminder tokens can have, and the first of `global` is the one that
/// replaces a character.
pub fn read(
    special: &Fields,
    character: &str,
    labels: &[String],
    first_global: Option<&String>,
    character_types: &[CharacterType],
    problems: &mut Problems,
) -> Read {
    let kind = special.name("type", 50, problems);
    let Some(name) = special.name("name", 50, problems) else {
        return Read::Nothing;
    };
    let wrong = |what: String| Read::Wrong(format!("{character}: \"{name}\" {what}"));
    let time = match special.get("time") {
        None => Time::Any,
        Some(Value::String(time)) if time == "pregame" => Time::Pregame,
        Some(Value::String(time)) if time == "day" => Time::Day,
        Some(Value::String(time)) if time == "night" => Time::Night,
        Some(other) => {
            return wrong(format!(
                "has a time LOTS doesn't know, {other}, so it is never offered"
            ));
        }
    };
    let character_type = |field: &str| match special.get(field) {
        Some(Value::String(character_type))
            if character_types.iter().any(|one| one.id == *character_type) =>
        {
            Ok(Some(character_type.clone()))
        }
        None if field == "global" => Ok(None),
        None => Err(format!("needs a character type in \"{field}\"")),
        Some(other) => Err(format!(
            "names a character type the pack doesn't have, {other}"
        )),
    };
    let label = |field: &str| match special.get(field) {
        Some(Value::String(text)) if labels.contains(text) => Ok(Some(text.clone())),
        None if field == "when" => Ok(None),
        None => Err(format!("needs a reminder token's text in \"{field}\"")),
        Some(other) => Err(format!("names a reminder token it doesn't have, {other}")),
    };
    let number = || match special.get("value") {
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        _ => None,
    };
    let found = match (kind.as_deref(), name.as_str()) {
        (_, "distribute-roles") => Trait::ChoosesAssignments { time },
        (_, "bag-disabled") => Trait::NeverDealt,
        (_, "bag-duplicate") => Trait::Repeats,
        (_, "good-duplicate") => Trait::LetsRepeat { side: Side::Good },
        (_, "evil-duplicate") => Trait::LetsRepeat { side: Side::Evil },
        (_, "gives-bluffs") => Trait::GivesBluffs,
        (_, "characters-unknown") => Trait::CharactersUnknown,
        (Some("reveal"), "replace-character") => Trait::ReplacesCharacter {
            label: first_global.cloned(),
        },
        (Some("signal"), "grimoire") => Trait::SeesBoard { time },
        (Some("vote"), "hidden") => Trait::SecretVotes,
        (Some("vote"), "multiplier") => {
            match number().and_then(|value| i32::try_from(value).ok()) {
                Some(value) if (-99..=99).contains(&value) => Trait::Multiplier { value },
                _ => return wrong("needs a whole number from -99 to 99 in \"value\"".into()),
            }
        }
        (Some("vote"), "extra-hands") => {
            match number().and_then(|value| u8::try_from(value).ok()) {
                Some(most) if (1..=9).contains(&most) => Trait::ExtraHands { most },
                _ => return wrong("needs a whole number from 1 to 9 in \"value\"".into()),
            }
        }
        (Some("vote"), "dead-only") => Trait::DeadOnly,
        (Some("ability"), "ghost-votes") => Trait::FinalVotesBack { time },
        (Some("ability"), "pointing") => match character_type("global") {
            Ok(character_type) => Trait::Pointing {
                time,
                character_type,
            },
            Err(why) => return wrong(why),
        },
        (Some("reminder"), "public") => Trait::PublicReminders,
        (Some("reminder"), "replace-type") => match character_type("value") {
            Ok(Some(character_type)) => Trait::ReplaceType { character_type },
            Ok(None) => return Read::Nothing,
            Err(why) => return wrong(why),
        },
        (Some("reminder"), "takes-turn") => match (label("value"), label("when")) {
            (Ok(Some(token)), Ok(when)) => Trait::TakesTurn { token, when },
            (Err(why), _) | (_, Err(why)) => return wrong(why),
            (Ok(None), _) => return Read::Nothing,
        },
        _ => return Read::Unknown(name),
    };
    Read::Trait(found)
}

impl Time {
    /// Whether it allows an action now: before the first night, by day, or at
    /// night.
    pub fn allows(self, now: Time) -> bool {
        match self {
            Self::Any => true,
            Self::Never => false,
            time => time == now,
        }
    }
}
