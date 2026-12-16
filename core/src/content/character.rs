//! A character, written the same way in a rules pack and in a script.

use std::collections::BTreeMap;

use serde_json::Value;

use super::fields::{self, Fields, Problems};
use super::{Character, PairRule, Side, Team};

/// The trait that lets the storyteller choose who gets which character.
const CHOOSES_ASSIGNMENTS: &str = "distribute-roles";

/// The trait of characters that nobody draws.
const NEVER_DEALT: &str = "bag-disabled";
/// The trait of characters that several players can have.
const REPEATS: &str = "bag-duplicate";
/// The traits that let several players have the same character of one side.
const LETS_REPEAT: [(&str, Side); 2] = [
    ("good-duplicate", Side::Good),
    ("evil-duplicate", Side::Evil),
];

const KNOWN: [&str; 14] = [
    "id",
    "name",
    "team",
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
    /// What it asks for that LOTS can't do yet.
    pub unsupported: Vec<Unsupported>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unsupported {
    Field(String),
    Special(String),
}

/// Reads a character. `id` was read already, because the two kinds of file are not
/// equally strict about it.
pub fn read(id: String, from: &Fields, teams: &[Team], problems: &mut Problems) -> Option<Entry> {
    let name = from.name("name", 60, problems);
    let team = from.name("team", 50, problems);
    if let Some(team) = &team
        && !teams.iter().any(|defined| defined.id == *team)
    {
        problems.add(
            from.path("team"),
            format!("No team called \"{team}\" in this rules pack."),
        );
    }
    if from.get("ability").is_none() {
        problems.add(from.path("ability"), "This is missing.");
    }
    let ability = from.text("ability", 1000, problems);
    let image = image(from, problems);
    let first = from.night("firstNight", problems);
    let first_reminder = from.text("firstNightReminder", 1000, problems);
    let other = from.night("otherNight", problems);
    let other_reminder = from.text("otherNightReminder", 1000, problems);
    let mut labels = from.texts("reminders", 20, 60, problems);
    labels.extend(from.texts("remindersGlobal", 20, 60, problems));
    // The same label twice means it can be used twice, which any label can.
    let mut seen = Vec::new();
    labels.retain(|label| {
        let new = !seen.contains(label);
        seen.push(label.clone());
        new
    });
    let mut unsupported: Vec<Unsupported> = from
        .unknown(&KNOWN)
        .into_iter()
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
    let (mut chooses_assignments, mut never_dealt, mut repeats) = (false, false, false);
    let mut lets_repeat = Vec::new();
    for (at, special) in from.list("special", 20, problems).iter().enumerate() {
        let path = format!("{}[{at}]", from.path("special"));
        let Some(special) = fields::fields(special, path, problems) else {
            continue;
        };
        special.name("type", 50, problems);
        match special.name("name", 50, problems) {
            Some(name) if name == CHOOSES_ASSIGNMENTS => chooses_assignments = true,
            Some(name) if name == NEVER_DEALT => never_dealt = true,
            Some(name) if name == REPEATS => repeats = true,
            Some(name) => match LETS_REPEAT
                .iter()
                .find(|(trait_name, _)| *trait_name == name)
            {
                Some((_, side)) => lets_repeat.push(*side),
                None => unsupported.push(Unsupported::Special(name)),
            },
            None => {}
        }
    }
    let pair_rules = pair_rules(&id, from, problems);
    Some(Entry {
        character: Character {
            id,
            name: name?,
            team: team?,
            ability: ability?,
            image,
            labels,
            chooses_assignments,
            changes_setup,
            never_dealt,
            repeats,
            lets_repeat,
            on_script: true,
        },
        first,
        first_reminder: first_reminder.filter(|text| !text.is_empty()),
        other,
        other_reminder: other_reminder.filter(|text| !text.is_empty()),
        pair_rules,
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

/// One link, or up to three for different occasions. The first is used.
fn image(from: &Fields, problems: &mut Problems) -> Option<String> {
    let links: Vec<&Value> = match from.get("image")? {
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
        return None;
    }
    links.first()?.as_str().map(str::to_string)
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
            }
        })
        .collect()
}
