//! Messages that a rules pack or a character has ready, with gaps that the board
//! or a storyteller fills in.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::character::TypeField;
use super::fields::{self, Fields, Problems, check_whole};
use super::{CharacterType, Content, Side};
use crate::game::Seat;
use crate::messages::{Block, HIGHEST_NUMBER, LONGEST_TEXT, Look, Picture};

/// How many blocks a preset can have.
const MOST: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub look: Look,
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
    CharacterType(String),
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
    field: TypeField,
    character_types: &[CharacterType],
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
        let look = Look {
            color: preset
                .get("color")
                .and_then(|_| preset.color("color", problems)),
            picture: preset
                .get("picture")
                .and_then(|picture| read_picture(picture, &preset, problems)),
        };
        let list = preset.list("blocks", MOST, problems);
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
                block(&from, field, character_types, mentions, problems)
            })
            .collect();
        if let (Some(id), Some(name)) = (id, name) {
            presets.push(Preset {
                id,
                name,
                look,
                blocks,
            });
        }
    }
    presets
}

fn read_picture(picture: &Value, preset: &Fields, problems: &mut Problems) -> Option<Picture> {
    let read = serde_json::from_value(picture.clone()).ok();
    if read.is_none() {
        problems.add(
            preset.path("picture"),
            "This must be spark, fork, nobody, horns, pair, face, eye or target.",
        );
    }
    read
}

/// A block has one field, which says what it is. `null` leaves a gap.
fn block(
    from: &Fields,
    field: TypeField,
    character_types: &[CharacterType],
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
                let key = field.key();
                let character_type = value.get(key).and_then(Value::as_str);
                match character_type.filter(|id| {
                    character_types
                        .iter()
                        .any(|character_type| character_type.id == **id)
                }) {
                    Some(character_type) => Some(PlayersFrom::CharacterType(character_type.into())),
                    None => {
                        return wrong(&format!(
                            "This must be good, evil, null, or a character type of this rules pack \
                             such as {{ \"{key}\": \"crew\" }}."
                        ));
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

/// What is offered when a rules pack has no messages of its own. The character types' names
/// are all that it says about a game.
pub(super) fn usual(
    character_types: &[CharacterType],
    setup: &BTreeMap<u32, BTreeMap<String, u32>>,
) -> Vec<Preset> {
    let one = |id: &str, name: &str, color: &str, picture, more: Vec<Ready>| {
        let mut blocks = vec![Ready::Text(name.into())];
        blocks.extend(more);
        Preset {
            id: id.into(),
            name: name.into(),
            look: Look {
                color: Some(color.into()),
                picture: Some(picture),
            },
            blocks,
        }
    };
    let (brown, blue, purple, green) = ("#7a4a21", "#1f5f8f", "#5d3a8e", "#2e6b3a");
    let mut all = vec![
        one(
            "ability",
            "Do you want to use your ability?",
            brown,
            Picture::Spark,
            vec![],
        ),
        one("choose", "Make a choice", brown, Picture::Fork, vec![]),
        one(
            "nobody",
            "These characters are bluffs",
            blue,
            Picture::Nobody,
            vec![Ready::Characters(Some(CharactersFrom::Bluffs))],
        ),
    ];
    let evil = character_types.iter().filter(|character_type| {
        character_type.kind == super::TypeKind::Player && character_type.side == Some(Side::Evil)
    });
    all.extend(evil.map(|character_type| {
        let picture = if character_type.sees_bluffs {
            Picture::Horns
        } else {
            Picture::Pair
        };
        let players = Ready::Players(Some(PlayersFrom::CharacterType(character_type.id.clone())));
        // Some character types have one player in every game.
        let most = setup
            .values()
            .filter_map(|character_types| character_types.get(&character_type.id))
            .max();
        let name = if most == Some(&1) {
            let one = character_type
                .name
                .strip_suffix('s')
                .unwrap_or(&character_type.name);
            format!("This is the {one}")
        } else {
            format!("These are your {}", character_type.name)
        };
        one(
            &character_type.id,
            &name,
            &character_type.color,
            picture,
            vec![players],
        )
    }));
    all.extend([
        one(
            "you-are",
            "You are",
            purple,
            Picture::Face,
            vec![
                Ready::Side(Some(SideFrom::Recipient)),
                Ready::Characters(Some(CharactersFrom::Recipient)),
            ],
        ),
        one(
            "about",
            "This player is",
            purple,
            Picture::Eye,
            vec![Ready::Players(None), Ready::Characters(None)],
        ),
        one(
            "chosen-by",
            "This character selected you",
            green,
            Picture::Target,
            vec![Ready::Characters(None)],
        ),
    ]);
    all
}

/// A piece of a preset for a certain player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Filled {
    Ready(Block),
    /// The storyteller still has to say what.
    Ask(Gap),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    Text,
    Side,
    YesNo,
    Number,
    Player,
    Character,
}

impl Preset {
    /// The blocks with what the board knows, for a message to these seats. Each
    /// names one player or character, so that it can be taken out on its own.
    pub fn fill(
        &self,
        content: &Content,
        seats: &[Seat],
        bluffs: &[String],
        to: &[Uuid],
    ) -> Vec<Filled> {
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
                // A token may count the seat as another character type.
                PlayersFrom::CharacterType(character_type) => {
                    seat.counted_type(content).as_ref() == Some(character_type)
                }
            };
            let others = seats
                .iter()
                .filter(|seat| recipient.is_none_or(|own| own.id != seat.id));
            let seats = others.filter(fits).map(|seat| seat.id);
            seats
                .map(|seat| Filled::Ready(Block::Players { seats: vec![seat] }))
                .collect()
        };
        let characters = |ids: &[String]| {
            let ids = ids.iter().filter(|id| content.character(id).is_some());
            ids.map(|id| {
                Filled::Ready(Block::Characters {
                    characters: vec![id.clone()],
                })
            })
            .collect()
        };
        let or = |block: Option<Block>, gap| vec![block.map_or(Filled::Ask(gap), Filled::Ready)];
        let mut look = Some(self.look.clone());
        let pieces = self.blocks.iter().map(|ready| match ready {
            Ready::Text(text) if text.is_empty() => or(None, Gap::Text),
            Ready::Text(text) => or(
                Some(Block::Phrase {
                    text: text.clone(),
                    // Only the first stands for the whole.
                    look: look.take().unwrap_or_default(),
                }),
                Gap::Text,
            ),
            Ready::Side(from) => {
                let side = match from {
                    Some(SideFrom::Fixed(side)) => Some(*side),
                    Some(SideFrom::Recipient) => recipient.and_then(side_of),
                    None => None,
                };
                or(side.map(|side| Block::Side { side }), Gap::Side)
            }
            Ready::YesNo(yes) => or(yes.map(|yes| Block::YesNo { yes }), Gap::YesNo),
            Ready::Understood => or(Some(Block::Understood), Gap::YesNo),
            Ready::Number(number) => or(number.map(|number| Block::Number { number }), Gap::Number),
            Ready::Players(Some(from)) => players(from),
            Ready::Players(None) => or(None, Gap::Player),
            Ready::Characters(Some(CharactersFrom::Fixed(ids))) => characters(ids),
            Ready::Characters(Some(CharactersFrom::Bluffs)) => characters(bluffs),
            Ready::Characters(Some(CharactersFrom::Recipient)) => {
                match recipient.and_then(|seat| seat.character.clone()) {
                    Some(own) => characters(&[own]),
                    None => or(None, Gap::Character),
                }
            }
            Ready::Characters(None) => or(None, Gap::Character),
        });
        pieces.flatten().collect()
    }
}
