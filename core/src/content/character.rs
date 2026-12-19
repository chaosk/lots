//! A character, written the same way in a rules pack and in a script.

use std::collections::BTreeMap;

use serde_json::Value;

use super::fields::{self, Fields, Problems};
use super::presets::{self, Mention};
use super::{Character, PairRule, Side, Team};

/// The trait that lets the storyteller choose who gets which character.
const CHOOSES_ASSIGNMENTS: &str = "distribute-roles";

/// The trait of characters that nobody draws.
const NEVER_DEALT: &str = "bag-disabled";
/// The trait of characters that take another one's place in the final reveal. The
/// reminder that does it is the first of its `remindersGlobal`.
const REPLACES: (&str, &str) = ("reveal", "replace-character");
/// The trait of characters whose player is shown the board at night.
const SEES_BOARD: (&str, &str) = ("signal", "grimoire");
/// The trait of characters that several players can have.
const REPEATS: &str = "bag-duplicate";
/// LOTS's own: while the mutator is in play, there are bluffs at any number of
/// players.
const GIVES_BLUFFS: &str = "gives-bluffs";
/// The traits that let several players have the same character of one side.
const LETS_REPEAT: [(&str, Side); 2] = [
    ("good-duplicate", Side::Good),
    ("evil-duplicate", Side::Evil),
];

const KNOWN: [&str; 15] = [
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
    let (mut sees_board, mut gives_bluffs) = (false, false);
    let mut lets_repeat = Vec::new();
    let mut replaces_with = None;
    for (at, special) in from.list("special", 20, problems).iter().enumerate() {
        let path = format!("{}[{at}]", from.path("special"));
        let Some(special) = fields::fields(special, path, problems) else {
            continue;
        };
        let kind = special.name("type", 50, problems);
        match special.name("name", 50, problems) {
            Some(name) if name == CHOOSES_ASSIGNMENTS => chooses_assignments = true,
            Some(name) if name == NEVER_DEALT => never_dealt = true,
            Some(name) if name == REPEATS => repeats = true,
            Some(name) if name == GIVES_BLUFFS => gives_bluffs = true,
            Some(name) if (kind.as_deref(), name.as_str()) == (Some(REPLACES.0), REPLACES.1) => {
                replaces_with.clone_from(&first_global);
            }
            Some(name)
                if (kind.as_deref(), name.as_str()) == (Some(SEES_BOARD.0), SEES_BOARD.1) =>
            {
                sees_board = true;
            }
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
    let mut mentions = Vec::new();
    let messages = presets::read(from, 10, teams, &mut mentions, problems);
    Some(Entry {
        character: Character {
            id,
            name: name?,
            team: team?,
            ability: ability?,
            image,
            images,
            labels,
            chooses_assignments,
            gives_bluffs,
            changes_setup,
            never_dealt,
            replaces_with,
            sees_board,
            repeats,
            lets_repeat,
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
            }
        })
        .collect()
}
