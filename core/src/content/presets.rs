//! Messages that a rules pack or a character has ready, with gaps that the board
//! or a storyteller fills in.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::fields::{self, Fields, Problems, check_whole};
use super::{Content, Side, Team};
use crate::game::Seat;
use crate::messages::{Blank, HIGHEST_NUMBER, LONGEST_TEXT, MOST_BLOCKS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub blocks: Vec<Ready>,
}

/// A block that is ready, or where to find what goes into it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "from", rename_all = "camelCase")]
pub enum Ready {
    Text(String),
    Side(Option<SideFrom>),
    YesNo(Option<bool>),
    Understood,
    Number(Option<u32>),
    Players(Option<PlayersFrom>),
    Characters(Option<CharactersFrom>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SideFrom {
    Fixed(Side),
    Recipient,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayersFrom {
    Side(Side),
    Team(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CharactersFrom {
    Fixed(Vec<String>),
    Bluffs,
    Recipient,
}

/// A character that a preset names, and where.
pub(super) type Mention = (String, String);

/// Reads the `messages` of a pack or a character. Which characters there are is
/// only known once all are read, so those named are added to `mentions`.
pub(super) fn read(
    from: &Fields,
    most: usize,
    teams: &[Team],
    mentions: &mut Vec<Mention>,
    problems: &mut Problems,
) -> Vec<Preset> {
    let mut taken = BTreeSet::new();
    let mut presets = Vec::new();
    for (at, preset) in from.list("messages", most, problems).iter().enumerate() {
        let path = format!("{}[{at}]", from.path("messages"));
        let Some(preset) = fields::fields(preset, path, problems) else {
            continue;
        };
        let id = preset.id("id", problems);
        if let Some(id) = &id
            && !taken.insert(id.clone())
        {
            problems.add(
                preset.path("id"),
                format!("The ID \"{id}\" is used more than once."),
            );
        }
        let name = preset.name("name", 60, problems);
        let list = preset.list("blocks", MOST_BLOCKS, problems);
        if list.is_empty() && preset.get("blocks").is_none_or(|blocks| blocks.is_array()) {
            let path = preset.path("blocks");
            if !problems.0.iter().any(|problem| problem.path == path) {
                problems.add(path, "A message needs at least one block.");
            }
        }
        let blocks: Vec<Ready> = list
            .iter()
            .enumerate()
            .filter_map(|(at, value)| {
                let path = format!("{}[{at}]", preset.path("blocks"));
                let from = fields::fields(value, path, problems)?;
                block(&from, teams, mentions, problems)
            })
            .collect();
        if let (Some(id), Some(name)) = (id, name) {
            presets.push(Preset { id, name, blocks });
        }
    }
    presets
}

/// A block has one field, which says what it is. `null` leaves a gap.
fn block(
    from: &Fields,
    teams: &[Team],
    mentions: &mut Vec<Mention>,
    problems: &mut Problems,
) -> Option<Ready> {
    let mut all = from.object.iter();
    let (Some((kind, value)), None) = (all.next(), all.next()) else {
        problems.add(from.path.clone(), "A block has exactly one field.");
        return None;
    };
    let value = (!value.is_null()).then_some(value);
    let word = value.and_then(Value::as_str);
    let path = from.path(kind);
    let mut wrong = |message: &str| {
        problems.add(path.clone(), message);
        None
    };
    Some(match kind.as_str() {
        "text" => Ready::Text(match value {
            Some(_) => from.name("text", LONGEST_TEXT, problems)?,
            None => String::new(),
        }),
        "side" => Ready::Side(match (value, word) {
            (None, _) => None,
            (_, Some("good")) => Some(SideFrom::Fixed(Side::Good)),
            (_, Some("evil")) => Some(SideFrom::Fixed(Side::Evil)),
            (_, Some("recipient")) => Some(SideFrom::Recipient),
            _ => return wrong("This must be good, evil, recipient or null."),
        }),
        "yesNo" => Ready::YesNo(match (value, word) {
            (None, _) => None,
            (_, Some("yes")) => Some(true),
            (_, Some("no")) => Some(false),
            _ => return wrong("This must be yes, no or null."),
        }),
        "acknowledgement" => match value {
            Some(Value::Bool(true)) => Ready::Understood,
            _ => return wrong("This must be true."),
        },
        "number" => Ready::Number(match value {
            Some(value) => Some(check_whole(value, path, 0..=HIGHEST_NUMBER, problems)?),
            None => None,
        }),
        "players" => Ready::Players(match (value, word) {
            (None, _) => None,
            (_, Some("good")) => Some(PlayersFrom::Side(Side::Good)),
            (_, Some("evil")) => Some(PlayersFrom::Side(Side::Evil)),
            (Some(value), _) => {
                let team = value.get("team").and_then(Value::as_str);
                match team.filter(|id| teams.iter().any(|team| team.id == **id)) {
                    Some(team) => Some(PlayersFrom::Team(team.into())),
                    None => {
                        return wrong(
                            "This must be good, evil, null, or a team of this rules pack such as \
                             { \"team\": \"crew\" }.",
                        );
                    }
                }
            }
        }),
        "characters" => Ready::Characters(match (value, word) {
            (None, _) => None,
            (_, Some("bluffs")) => Some(CharactersFrom::Bluffs),
            (_, Some("recipient")) => Some(CharactersFrom::Recipient),
            (Some(Value::Array(_)), _) => {
                let ids = from.texts("characters", 20, 50, problems);
                mentions.extend(ids.iter().map(|id| (path.clone(), id.clone())));
                Some(CharactersFrom::Fixed(ids))
            }
            _ => return wrong("This must be bluffs, recipient, null, or a list of characters."),
        }),
        _ => {
            problems.add(
                from.path.clone(),
                format!(
                    "\"{kind}\" isn't a block. Use text, side, yesNo, acknowledgement, number, \
                     players or characters."
                ),
            );
            return None;
        }
    })
}

/// Refuses characters that are nowhere.
pub(super) fn check_mentions(
    mentions: &[Mention],
    exists: impl Fn(&str) -> bool,
    problems: &mut Problems,
) {
    for (path, id) in mentions {
        if !exists(id) {
            problems.add(path.clone(), format!("There is no character \"{id}\"."));
        }
    }
}

impl Preset {
    /// The blocks with what the board knows, for a message to these seats.
    pub fn fill(
        &self,
        content: &Content,
        seats: &[Seat],
        bluffs: &[String],
        to: &[Uuid],
    ) -> Vec<Blank> {
        let side_of = |seat: &Seat| {
            let usual = seat.character.as_ref();
            seat.alignment
                .or_else(|| usual.and_then(|character| content.side_of(character)))
        };
        // What several have in common isn't for a program to say.
        let recipient = match to {
            [one] => seats.iter().find(|seat| seat.id == *one),
            _ => None,
        };
        let players = |from: &PlayersFrom| {
            let fits = |seat: &&Seat| match from {
                PlayersFrom::Side(side) => side_of(seat) == Some(*side),
                PlayersFrom::Team(team) => seat
                    .character
                    .as_ref()
                    .and_then(|character| content.team_of(character))
                    .is_some_and(|found| found.id == *team),
            };
            let others = seats
                .iter()
                .filter(|seat| recipient.is_none_or(|own| own.id != seat.id));
            others.filter(fits).map(|seat| seat.id).collect()
        };
        let characters = |from: &CharactersFrom| match from {
            CharactersFrom::Fixed(ids) => ids
                .iter()
                .filter(|id| content.character(id).is_some())
                .cloned()
                .collect(),
            CharactersFrom::Bluffs => bluffs.to_vec(),
            CharactersFrom::Recipient => recipient
                .and_then(|seat| seat.character.clone())
                .into_iter()
                .collect(),
        };
        self.blocks
            .iter()
            .map(|ready| match ready {
                Ready::Text(text) => Blank::Text(text.clone()),
                Ready::Side(from) => Blank::Side(match from {
                    Some(SideFrom::Fixed(side)) => Some(*side),
                    Some(SideFrom::Recipient) => recipient.and_then(side_of),
                    None => None,
                }),
                Ready::YesNo(yes) => Blank::YesNo(*yes),
                Ready::Understood => Blank::Understood,
                Ready::Number(number) => Blank::Number(*number),
                Ready::Players(from) => {
                    Blank::Players(from.as_ref().map(players).unwrap_or_default())
                }
                Ready::Characters(from) => {
                    Blank::Characters(from.as_ref().map(characters).unwrap_or_default())
                }
            })
            .collect()
    }
}
