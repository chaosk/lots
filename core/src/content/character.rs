//! A character, written the same way in a rules pack and in a script.

use std::collections::BTreeMap;

use serde_json::Value;

use super::fields::{self, Fields, Problems};
use super::presets::{self, Mention};
use super::traits::{self, Read};
use super::{Character, CharacterType, PairRule};

const KNOWN: [&str; 14] = [
    "id",
    "name",
    "ability",
    "image",
    "firstNight",
    "firstNightReminder",
    "otherNight",
    "otherNightReminder",
    "reminders",
    "remindersGlobal",
    "setup",
    "special",
    "jinxes",
    "messages",
];

/// A character as its file has it, before anyone asks which night comes first.
#[derive(Clone, Debug)]
pub struct Entry {
    pub character: Character,
    pub first: Option<f64>,
    pub first_reminder: Option<String>,
    pub other: Option<f64>,
    pub other_reminder: Option<String>,
    /// Its rules with other characters, which needn't be anywhere.
    pub pair_rules: Vec<PairRule>,
    /// Characters that its messages name.
    pub mentions: Vec<Mention>,
    /// What it asks for that LOTS can't do yet.
    pub unsupported: Vec<Unsupported>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unsupported {
    Field(String),
    Special(String),
    /// An entry LOTS knows, with something wrong. Says what, and on which
    /// character.
    Wrong(String),
}

/// Where a file keeps a character's type. Scripts follow the format other tools
/// write, which calls it a team.
#[derive(Clone, Copy, Debug)]
pub enum TypeField {
    /// `characterType`, in a rules pack.
    Pack,
    /// `team`, in a script.
    Script,
}

impl TypeField {
    pub fn key(self) -> &'static str {
        match self {
            Self::Pack => "characterType",
            Self::Script => "team",
        }
    }
}

/// Reads a character. `id` was read already, because the two kinds of file are not
/// equally strict about it.
pub fn read(
    id: String,
    from: &Fields,
    field: TypeField,
    character_types: &[CharacterType],
    problems: &mut Problems,
) -> Option<Entry> {
    let name = from.name("name", 60, problems);
    let key = field.key();
    let character_type = from.name(key, 50, problems);
    if let Some(character_type) = &character_type
        && !character_types
            .iter()
            .any(|defined| defined.id == *character_type)
    {
        problems.add(
            from.path(key),
            format!("No character type called \"{character_type}\" in this rules pack."),
        );
    }
    if from.get("ability").is_none() {
        problems.add(from.path("ability"), "This is missing.");
    }
    let ability = from.text("ability", 1000, problems);
    let images = images(from, problems);
    let image = images.first().cloned();
    let first = from.night("firstNight", problems);
    let first_reminder = from.text("firstNightReminder", 1000, problems);
    let other = from.night("otherNight", problems);
    let other_reminder = from.text("otherNightReminder", 1000, problems);
    let mut labels = from.texts("reminders", 20, 60, problems);
    let global = from.texts("remindersGlobal", 20, 60, problems);
    let first_global = global.first().cloned();
    labels.extend(global);
    // The same label twice means there are two of that token.
    let mut seen: Vec<String> = Vec::new();
    let mut copies = std::collections::BTreeMap::new();
    labels.retain(|label| {
        let new = !seen.contains(label);
        if !new {
            *copies.entry(label.clone()).or_insert(1) += 1;
        }
        seen.push(label.clone());
        new
    });
    let mut unsupported: Vec<Unsupported> = from
        .unknown(&KNOWN)
        .into_iter()
        .filter(|unknown| unknown != key)
        .map(Unsupported::Field)
        .collect();
    let changes_setup = match from.get("setup") {
        None => false,
        Some(Value::Bool(changes)) => *changes,
        Some(_) => {
            problems.add(from.path("setup"), "This must be true or false.");
            false
        }
    };
    let mut found = Vec::new();
    let called = name.as_deref().unwrap_or(&id);
    for (at, special) in from.list("special", 20, problems).iter().enumerate() {
        let path = format!("{}[{at}]", from.path("special"));
        let Some(special) = fields::fields(special, path, problems) else {
            continue;
        };
        let first_global = first_global.as_ref();
        match traits::read(
            &special,
            called,
            &labels,
            first_global,
            character_types,
            problems,
        ) {
            Read::Trait(one) if !found.contains(&one) => found.push(one),
            Read::Trait(_) | Read::Nothing => {}
            Read::Unknown(name) => unsupported.push(Unsupported::Special(name)),
            Read::Wrong(why) => unsupported.push(Unsupported::Wrong(why)),
        }
    }
    let pair_rules = pair_rules(&id, from, problems);
    let mut mentions = Vec::new();
    let messages = presets::read(from, 10, field, character_types, &mut mentions, problems);
    Some(Entry {
        character: Character {
            id,
            name: name?,
            character_type: character_type?,
            ability: ability?,
            image,
            images,
            labels,
            copies,
            changes_setup,
            traits: found,
            on_script: true,
            messages,
        },
        first,
        first_reminder: first_reminder.filter(|text| !text.is_empty()),
        other,
        other_reminder: other_reminder.filter(|text| !text.is_empty()),
        pair_rules,
        mentions,
        unsupported,
    })
}

fn pair_rules(id: &str, from: &Fields, problems: &mut Problems) -> Vec<PairRule> {
    let mut rules = Vec::new();
    for (at, rule) in from.list("jinxes", 100, problems).iter().enumerate() {
        let path = format!("{}[{at}]", from.path("jinxes"));
        let Some(rule) = fields::fields(rule, path, problems) else {
            continue;
        };
        let other = rule.name("id", 50, problems);
        let text = rule.name("reason", 1000, problems);
        if other.as_deref() == Some(id) {
            problems.add(
                rule.path("id"),
                "A character can't have a rule for a pair with itself.",
            );
        } else if let (Some(other), Some(text)) = (other, text) {
            rules.push(PairRule {
                characters: [id.into(), other],
                text,
            });
        }
    }
    rules
}

/// One link, or up to three: the first is usual, and the others are for a side.
fn images(from: &Fields, problems: &mut Problems) -> Vec<String> {
    let Some(given) = from.get("image") else {
        return Vec::new();
    };
    let links: Vec<&Value> = match given {
        Value::Array(links) if links.len() <= 3 => links.iter().collect(),
        link => vec![link],
    };
    let good = links.iter().all(|link| {
        link.as_str()
            .is_some_and(|link| link.starts_with("https://") && link.chars().count() <= 500)
    });
    if !good {
        problems.add(
            from.path("image"),
            "This must be a link that starts with https://, or up to three of them, \
             each no longer than 500 characters.",
        );
        return Vec::new();
    }
    let links = links.iter().filter_map(|link| link.as_str());
    links.map(str::to_string).collect()
}

/// Says what some characters ask for that won't happen, each thing once.
pub fn describe<'a>(entries: impl Iterator<Item = &'a Entry>) -> Vec<String> {
    let mut counts: BTreeMap<&Unsupported, u32> = BTreeMap::new();
    for entry in entries {
        for item in &entry.unsupported {
            *counts.entry(item).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .map(|(item, count)| {
            let characters = if count == 1 {
                "character"
            } else {
                "characters"
            };
            match item {
                Unsupported::Field(name) => {
                    format!("The field \"{name}\", on {count} {characters}")
                }
                Unsupported::Special(name) => {
                    format!("The special feature \"{name}\", on {count} {characters}")
                }
                Unsupported::Wrong(why) => format!("{why}."),
            }
        })
        .collect()
}
