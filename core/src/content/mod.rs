//! Rules packs and scripts. The formats are described in `rules-pack.md` and
//! `script.md`, in `specs/002-storyteller-board/contracts`.

mod character;
mod fields;
mod ids;
mod pack;
mod presets;
mod script;
mod traits;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use pack::Pack;
pub use presets::{Filled, Gap, Preset};
pub use traits::{Time, Trait};

pub const PACK_BYTES: usize = 2 * 1024 * 1024;
pub const SCRIPT_BYTES: usize = 512 * 1024;

/// Something wrong with a file, and where.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// Such as `characters[3].characterType`. Empty for the whole file.
    pub path: String,
    pub message: String,
}

/// A rules pack and a script together: everything one game is played with.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Content {
    pub pack: About,
    pub script: About,
    /// Rules the script adds, for the storyteller to read out.
    pub extra_rules: Vec<String>,
    pub character_types: Vec<CharacterType>,
    /// Player count to characters per character type.
    pub setup: BTreeMap<u32, BTreeMap<String, u32>>,
    pub sizes: Vec<Size>,
    pub votes: Votes,
    #[serde(default)]
    pub sides: Sides,
    #[serde(default)]
    pub terms: Terms,
    /// The script's, then the pack's other travellers and mutators.
    pub characters: Vec<Character>,
    /// Only for characters that are both on the script.
    pub pair_rules: Vec<PairRule>,
    pub first_night: Vec<NightStep>,
    pub other_night: Vec<NightStep>,
    /// Labels that stand for a death.
    pub death_reminders: Vec<String>,
    /// Reminder tokens of no character, from the rules pack.
    #[serde(default)]
    pub reminders: Vec<PackReminder>,
    /// Reminder token texts that mean a seat's character has no ability, for
    /// traits.
    #[serde(default)]
    pub no_ability: Vec<String>,
    /// Where people can go to talk by day, from the rules pack.
    #[serde(default)]
    pub locations: Vec<String>,
    /// What a mark in the characters' text means, under the list of them.
    #[serde(default)]
    pub footnote: Option<String>,
    /// Messages for the night that any storyteller can start from.
    pub messages: Vec<Preset>,
    /// What these files ask for that LOTS can't do yet.
    pub unsupported: Vec<String>,
}

/// A reminder token of the rules pack's own, of no character, such as a side.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackReminder {
    pub text: String,
    /// A link to its picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// The side it stands for, which colours it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub name: String,
    pub author: Option<String>,
    pub version: Option<String>,
}

/// Whether this is `#rrggbb`, so safe to use in a style.
pub fn is_color(color: &str) -> bool {
    color.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterType {
    pub id: String,
    pub name: String,
    /// `#rrggbb`
    pub color: String,
    pub kind: TypeKind,
    /// Only player character types have one.
    pub side: Option<Side>,
    /// Whether its players are told bluffs, and so have somewhere to note them.
    pub sees_bluffs: bool,
    /// Whether its characters are on the Characters sheet, when the pack says.
    /// See `listed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed: Option<bool>,
}

impl CharacterType {
    /// Whether its characters are on the Characters sheet. Unless the pack says
    /// otherwise, travellers aren't: they come and go, and the storyteller has them.
    pub fn listed(&self) -> bool {
        self.listed.unwrap_or(self.kind != TypeKind::Traveller)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TypeKind {
    Player,
    Traveller,
    Mutator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Good,
    Evil,
}

/// What the pack calls some parts of the board, in place of LOTS's own words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Terms {
    /// The seats with their tokens, which storytellers arrange.
    pub circle: Option<String>,
    /// Characters that belong to nobody and change the rules.
    pub mutators: Option<String>,
}

impl Terms {
    pub const FIELDS: [&str; 2] = ["circle", "mutators"];

    pub fn circle(&self) -> &str {
        self.circle.as_deref().unwrap_or("Circle")
    }

    pub fn mutators(&self) -> &str {
        self.mutators.as_deref().unwrap_or("Mutators")
    }
}

/// What the pack calls the two sides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sides {
    pub good: String,
    pub evil: String,
}

impl Default for Sides {
    fn default() -> Self {
        Self {
            good: "Good".into(),
            evil: "Evil".into(),
        }
    }
}

impl Sides {
    pub fn name(&self, side: Side) -> &str {
        match side {
            Side::Good => &self.good,
            Side::Evil => &self.evil,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub name: String,
    pub min: u32,
    pub max: u32,
    pub bluffs: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Votes {
    pub execution: Requirement,
    pub exile: Requirement,
    /// How often a dead player can vote for an execution.
    #[serde(default)]
    pub dead: DeadVotes,
    #[serde(default)]
    pub ties: Ties,
    #[serde(default)]
    pub nominations: Limits,
}

impl Votes {
    /// Whether someone can vote for an execution. Everyone can for an exile.
    pub fn may_vote(&self, dead: bool, spent: bool) -> bool {
        !dead
            || match self.dead {
                DeadVotes::Once => !spent,
                DeadVotes::Never => false,
                DeadVotes::Always => true,
            }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeadVotes {
    /// Their final vote.
    #[default]
    Once,
    Never,
    Always,
}

/// Who is to be executed when two have the most votes of the day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ties {
    #[default]
    Nobody,
    First,
    Last,
}

/// How many nominations a player can make and receive in a day before the
/// storyteller is asked. Without a number there is no limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    pub made: Option<u32>,
    pub received: Option<u32>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            made: Some(1),
            received: Some(1),
        }
    }
}

impl Default for Votes {
    fn default() -> Self {
        let half = |of| Requirement { share: [1, 2], of };
        Self {
            execution: half(Counted::Living),
            exile: half(Counted::Everyone),
            dead: DeadVotes::default(),
            ties: Ties::default(),
            nominations: Limits::default(),
        }
    }
}

/// The share of votes something needs, such as half of the living.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Requirement {
    pub share: [u32; 2],
    pub of: Counted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Counted {
    Living,
    Everyone,
}

impl Requirement {
    /// At least the share, and never nobody.
    pub fn required(self, living: u32, everyone: u32) -> u32 {
        let counted = match self.of {
            Counted::Living => living,
            Counted::Everyone => everyone,
        };
        let [part, whole] = self.share;
        (counted * part).div_ceil(whole.max(1)).max(1)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Character {
    pub id: String,
    pub name: String,
    pub character_type: String,
    pub ability: String,
    pub image: Option<String>,
    /// Every picture it has. Besides the first, the format allows one for the
    /// other side, or for a traveller one for each side.
    #[serde(default)]
    pub images: Vec<String>,
    /// What its reminders can say.
    pub labels: Vec<String>,
    /// How many of a token there are, for those the pack lists more than once.
    /// There is one of every other.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub copies: std::collections::BTreeMap<String, usize>,
    /// It changes how many characters each character type gets. Its ability says how.
    pub changes_setup: bool,
    /// What its `special` entries make it do, each once.
    #[serde(default)]
    pub traits: Vec<Trait>,
    /// Whether the script lists it. The pack's travellers and mutators can be
    /// used without that.
    pub on_script: bool,
    /// Messages for the night that go with it.
    pub messages: Vec<Preset>,
}

impl Character {
    /// How many tokens say this label.
    pub fn copies_of(&self, label: &str) -> usize {
        self.copies.get(label).copied().unwrap_or(1)
    }

    pub fn has(&self, wanted: impl Fn(&Trait) -> bool) -> bool {
        self.traits.iter().any(wanted)
    }

    /// While it is in play, the storyteller may choose who gets which character.
    pub fn chooses_assignments(&self) -> bool {
        self.has(|one| matches!(one, Trait::ChoosesAssignments { .. }))
    }

    /// While this character is in play, as a mutator or dealt to someone, there are
    /// bluffs whatever the number of players.
    pub fn gives_bluffs(&self) -> bool {
        self.has(|one| matches!(one, Trait::GivesBluffs))
    }

    /// Nobody draws it. The storyteller gives it to someone by hand.
    pub fn never_dealt(&self) -> bool {
        self.has(|one| matches!(one, Trait::NeverDealt))
    }

    /// Whoever has a reminder with this label really is this character, whatever
    /// they played as. The final reveal shows it.
    pub fn replaces_with(&self) -> Option<&String> {
        self.traits.iter().find_map(|one| match one {
            Trait::ReplacesCharacter { label } => label.as_ref(),
            _ => None,
        })
    }

    /// The storyteller shows its player a copy of the board.
    pub fn sees_board(&self) -> bool {
        self.has(|one| matches!(one, Trait::SeesBoard { .. }))
    }

    /// Several players can have it.
    pub fn repeats(&self) -> bool {
        self.has(|one| matches!(one, Trait::Repeats))
    }

    /// While it is in play, several players can have the same character of these
    /// sides.
    pub fn lets_repeat(&self) -> Vec<Side> {
        let sides = self.traits.iter().filter_map(|one| match one {
            Trait::LetsRepeat { side } => Some(*side),
            _ => None,
        });
        sides.collect()
    }

    /// Whether, while it is in play, players aren't sent their characters.
    pub fn hides_characters(&self) -> bool {
        self.has(|one| matches!(one, Trait::CharactersUnknown))
    }

    /// Whether its reminder tokens are for everyone to see.
    pub fn public_reminders(&self) -> bool {
        self.has(|one| matches!(one, Trait::PublicReminders))
    }

    /// What one face-up token of it does to a vote, if anything.
    pub fn multiplier(&self) -> Option<i32> {
        self.traits.iter().find_map(|one| match one {
            Trait::Multiplier { value } => Some(*value),
            _ => None,
        })
    }

    /// How many hands it lets a dead player raise, if it does.
    pub fn extra_hands(&self) -> Option<u8> {
        self.traits.iter().find_map(|one| match one {
            Trait::ExtraHands { most } => Some(*most),
            _ => None,
        })
    }

    /// The token text that makes it wake at the step of the seat the token lies
    /// on, and the token its holder needs for that, if any.
    pub fn takes_turn(&self) -> impl Iterator<Item = (&String, Option<&String>)> {
        self.traits.iter().filter_map(|one| match one {
            Trait::TakesTurn { token, when } => Some((token, when.as_ref())),
            _ => None,
        })
    }

    /// The character type its face-up token makes a seat count as, if it does.
    pub fn replace_type(&self) -> Option<&String> {
        self.traits.iter().find_map(|one| match one {
            Trait::ReplaceType { character_type } => Some(character_type),
            _ => None,
        })
    }
}

/// What else is true when two characters are on the same script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRule {
    pub characters: [String; 2],
    pub text: String,
}

impl PairRule {
    /// Whether it is for these two, in either order.
    pub fn same_pair(&self, other: &Self) -> bool {
        self.characters
            .iter()
            .all(|character| other.characters.contains(character))
    }

    /// Whether both of its characters are among these.
    pub fn within(&self, characters: &[String]) -> bool {
        self.characters
            .iter()
            .all(|character| characters.contains(character))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightStep {
    pub id: String,
    pub name: String,
    pub reminder: Option<String>,
    /// Whether `id` is a character's. Otherwise it is one of the pack's own steps.
    pub character: bool,
}

impl Content {
    /// What a session has before its files are chosen: no character types and no
    /// characters.
    pub fn none() -> Self {
        Self::default()
    }

    pub fn is_none(&self) -> bool {
        // Every pack has a name.
        self.pack.name.is_empty()
    }

    /// The messages that any storyteller can start from: the pack's, or the usual
    /// ones if it has none.
    pub fn starts(&self) -> Vec<Preset> {
        if self.messages.is_empty() {
            presets::usual(&self.character_types, &self.setup)
        } else {
            self.messages.clone()
        }
    }

    pub fn character(&self, id: &str) -> Option<&Character> {
        self.characters.iter().find(|character| character.id == id)
    }

    pub fn character_type(&self, id: &str) -> Option<&CharacterType> {
        self.character_types
            .iter()
            .find(|character_type| character_type.id == id)
    }

    pub fn type_of(&self, character: &str) -> Option<&CharacterType> {
        self.character_type(&self.character(character)?.character_type)
    }

    pub fn kind_of(&self, character: &str) -> Option<TypeKind> {
        Some(self.type_of(character)?.kind)
    }

    pub fn side_of(&self, character: &str) -> Option<Side> {
        self.type_of(character)?.side
    }

    /// Whether several players can have this character, with these in play.
    pub fn may_repeat<'a>(
        &self,
        character: &str,
        in_play: impl IntoIterator<Item = &'a String>,
    ) -> bool {
        let side = self.side_of(character);
        self.character(character).is_some_and(Character::repeats)
            || in_play
                .into_iter()
                .filter_map(|id| self.character(id))
                .any(|other| side.is_some_and(|side| other.lets_repeat().contains(&side)))
    }

    /// The chosen characters that are there more than once, though nothing allows it.
    pub fn unexplained(&self, chosen: &[String], mutators: &[String]) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for character in chosen {
            let repeated = chosen.iter().filter(|one| *one == character).count() > 1;
            let in_play = mutators.iter().chain(chosen);
            if repeated && !found.contains(character) && !self.may_repeat(character, in_play) {
                found.push(character.clone());
            }
        }
        found
    }

    /// The named size for this many players, if the pack has one.
    /// The most bluffs any number of players has.
    pub fn most_bluffs(&self) -> u32 {
        self.sizes.iter().map(|size| size.bluffs).max().unwrap_or(0)
    }

    pub fn size(&self, players: u32) -> Option<&Size> {
        self.sizes
            .iter()
            .find(|size| (size.min..=size.max).contains(&players))
    }
}
