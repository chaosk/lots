//! Scripts, and combining one with its rules pack.

use std::collections::BTreeSet;

use serde_json::Value;

use super::character::{self, Entry, TypeField};
use super::fields::{self, Fields, Problems};
use super::ids;
use super::pack::Pack;
use super::presets;
use super::{About, Content, NightStep, PairRule, Problem, SCRIPT_BYTES, TypeKind};

/// A complete character has all of these.
const CHARACTER: [&str; 3] = ["name", "team", "ability"];
const INFORMATION: [&str; 6] = [
    "id",
    "name",
    "author",
    "firstNight",
    "otherNight",
    "bootlegger",
];

#[derive(Default)]
struct Information {
    about: About,
    first: Option<Vec<String>>,
    other: Option<Vec<String>>,
    extra_rules: Vec<String>,
    unsupported: Vec<String>,
}

impl Content {
    /// Reads a script that uses this pack, or lists everything wrong with it.
    pub fn read(pack: &Pack, script: &str) -> Result<Self, Vec<Problem>> {
        let mut file = fields::parse(script, SCRIPT_BYTES)?;
        if pack.ignores_underscores {
            ids::in_script(&mut file);
        }
        let mut problems = Problems::default();
        let Value::Array(file) = file else {
            problems.add("", "A script must be a list, written in [ ].");
            return Err(problems.0);
        };
        let mut information = None;
        let mut taken = BTreeSet::new();
        let mut entries: Vec<Entry> = Vec::new();
        for (at, value) in file.iter().enumerate() {
            let path = format!("[{at}]");
            let (id, object) = match value {
                Value::String(id) => (id.as_str(), None),
                Value::Object(object) => match object.get("id").and_then(Value::as_str) {
                    Some(id) => (id, Some(object)),
                    None => {
                        problems.add(format!("{path}.id"), "This is missing.");
                        continue;
                    }
                },
                _ => {
                    problems.add(path, "This must be a character's ID or an object.");
                    continue;
                }
            };
            if let (Some(object), "_meta") = (object, id) {
                if information.is_some() {
                    problems.add(path, "A script can have only one _meta entry.");
                } else {
                    information = Some(read_information(&Fields { object, path }, &mut problems));
                }
                continue;
            }
            if id.trim().is_empty() || id.chars().count() > 50 {
                problems.add(path, "A character's ID must be 1 to 50 letters long.");
                continue;
            }
            if !taken.insert(id.to_string()) {
                problems.add(path, format!("\"{id}\" is on the script more than once."));
                continue;
            }
            let given = |object: &fields::Object| {
                CHARACTER.map(|field| object.get(field).is_some_and(|value| !value.is_null()))
            };
            match object.filter(|object| given(object).contains(&true)) {
                Some(object) => {
                    let missing: Vec<&str> = CHARACTER
                        .into_iter()
                        .zip(given(object))
                        .filter_map(|(field, given)| (!given).then_some(field))
                        .collect();
                    if !missing.is_empty() {
                        let missing = missing.join(" and ");
                        problems.add(
                            path,
                            format!("The character \"{id}\" is missing its {missing}."),
                        );
                        continue;
                    }
                    let from = Fields { object, path };
                    if pack.steps.iter().any(|step| step.id == id) {
                        problems.add(
                            from.path("id"),
                            format!("\"{id}\" is a night step in this rules pack."),
                        );
                    }
                    entries.extend(character::read(
                        id.into(),
                        &from,
                        TypeField::Script,
                        &pack.character_types,
                        &mut problems,
                    ));
                }
                None => match pack
                    .characters
                    .iter()
                    .find(|entry| entry.character.id == id)
                {
                    // Its pair rules stay the pack's, so that the script's own win.
                    Some(entry) => entries.push(Entry {
                        pair_rules: Vec::new(),
                        ..entry.clone()
                    }),
                    None => problems.add(
                        path,
                        format!("Neither this script nor the rules pack defines \"{id}\"."),
                    ),
                },
            }
        }
        let own = entries.iter().filter(|entry| entry.character.on_script);
        let mentions: Vec<_> = own.flat_map(|entry| entry.mentions.clone()).collect();
        let exists = |id: &str| {
            let mut all = entries.iter().chain(&pack.characters);
            all.any(|entry| entry.character.id == id)
        };
        presets::check_mentions(&mentions, exists, &mut problems);
        if entries.is_empty() && problems.0.is_empty() {
            problems.add("", "This script has no characters.");
        }
        if !problems.0.is_empty() {
            return Err(problems.0);
        }
        Ok(combine(pack, information.unwrap_or_default(), entries))
    }
}

impl Pack {
    /// Everything in it, to look at. Nothing is played with this, so there is
    /// no script.
    pub fn contents(&self) -> Content {
        let content = combine(self, Information::default(), self.characters.clone());
        Content {
            script: About::default(),
            ..content
        }
    }
}

fn read_information(from: &Fields, problems: &mut Problems) -> Information {
    let mut order = |field: &str| {
        from.get(field)
            .map(|_| from.texts(field, 1000, 50, problems))
    };
    let (first, other) = (order("firstNight"), order("otherNight"));
    Information {
        about: About {
            name: from.text("name", 100, problems).unwrap_or_default(),
            author: from.text("author", 100, problems),
            version: None,
        },
        first,
        other,
        extra_rules: from.texts("bootlegger", 50, 1000, problems),
        unsupported: from
            .unknown(&INFORMATION)
            .into_iter()
            .map(|field| format!("The field \"{field}\" in the script's information"))
            .collect(),
    }
}

fn combine(pack: &Pack, information: Information, mut entries: Vec<Entry>) -> Content {
    let Information {
        mut about,
        first,
        other,
        extra_rules,
        mut unsupported,
    } = information;
    if about.name.trim().is_empty() {
        about.name = "Unnamed script".into();
    }
    for entry in &pack.characters {
        let kind = pack
            .character_types
            .iter()
            .find(|character_type| character_type.id == entry.character.character_type)
            .map(|character_type| character_type.kind);
        let extra = matches!(kind, Some(TypeKind::Traveller | TypeKind::Mutator));
        if extra
            && !entries
                .iter()
                .any(|other| other.character.id == entry.character.id)
        {
            let mut entry = entry.clone();
            entry.character.on_script = false;
            entries.push(entry);
        }
    }
    let pair_rules = pair_rules(pack, &entries);
    unsupported.extend(pack.unsupported.iter().cloned());
    unsupported.extend(character::describe(
        entries.iter().filter(|entry| entry.character.on_script),
    ));
    let first_night = night(pack, &entries, first.as_deref(), true, &mut unsupported);
    let other_night = night(pack, &entries, other.as_deref(), false, &mut unsupported);
    Content {
        pack: pack.about.clone(),
        script: about,
        extra_rules,
        character_types: pack.character_types.clone(),
        setup: pack.setup.clone(),
        sizes: pack.sizes.clone(),
        votes: pack.votes,
        sides: pack.sides.clone(),
        terms: pack.terms.clone(),
        characters: entries.into_iter().map(|entry| entry.character).collect(),
        pair_rules,
        first_night,
        other_night,
        death_reminders: pack.death_reminders.clone(),
        reminders: pack.reminders.clone(),
        no_ability: pack.no_ability.clone(),
        locations: pack.locations.clone(),
        footnote: pack.footnote.clone(),
        messages: pack.messages.clone(),
        unsupported,
    }
}

/// The script's, then the pack's for pairs that the script has no rule for.
fn pair_rules(pack: &Pack, entries: &[Entry]) -> Vec<PairRule> {
    let listed = |id: &String| {
        let mut entries = entries.iter().map(|entry| &entry.character);
        entries.any(|character| character.on_script && character.id == *id)
    };
    let mut rules: Vec<PairRule> = Vec::new();
    for source in [entries, &pack.characters] {
        let before = rules.len();
        for rule in source.iter().flat_map(|entry| &entry.pair_rules) {
            let (earlier, here) = rules.split_at(before);
            let decided = earlier.iter().any(|other| other.same_pair(rule));
            // Files may have it on both characters.
            let repeated = here
                .iter()
                .any(|other| other.same_pair(rule) && other.text == rule.text);
            if !decided && !repeated && rule.characters.iter().all(listed) {
                rules.push(rule.clone());
            }
        }
    }
    rules
}

/// One night's steps, in the script's own order if it has one, and otherwise
/// by their numbers.
fn night(
    pack: &Pack,
    entries: &[Entry],
    order: Option<&[String]>,
    first: bool,
    unsupported: &mut Vec<String>,
) -> Vec<NightStep> {
    let steps = pack.steps.iter().map(|step| {
        let number = if first { step.first } else { step.other };
        let step = NightStep {
            id: step.id.clone(),
            name: step.name.clone(),
            reminder: step.reminder.clone(),
            character: false,
        };
        (number, step)
    });
    let characters = entries.iter().map(|entry| {
        let (number, reminder) = if first {
            (entry.first, &entry.first_reminder)
        } else {
            (entry.other, &entry.other_reminder)
        };
        let step = NightStep {
            id: entry.character.id.clone(),
            name: entry.character.name.clone(),
            reminder: reminder.clone(),
            character: true,
        };
        (number, step)
    });
    let mut all: Vec<(Option<f64>, NightStep)> = steps.chain(characters).collect();
    let Some(order) = order else {
        all.retain(|(number, _)| number.is_some());
        // Sorting keeps the order of equal numbers.
        all.sort_by(|(a, _), (b, _)| a.unwrap_or(0.0).total_cmp(&b.unwrap_or(0.0)));
        return all.into_iter().map(|(_, step)| step).collect();
    };
    let mut sorted: Vec<NightStep> = Vec::new();
    for id in order {
        if sorted.iter().any(|step| step.id == *id) {
            continue;
        }
        match all.iter().find(|(_, step)| step.id == *id) {
            Some((_, step)) => sorted.push(step.clone()),
            None => {
                let night = if first { "first" } else { "other" };
                unsupported.push(format!(
                    "\"{id}\" in the {night} night order, which is neither a character nor a night step here"
                ));
            }
        }
    }
    sorted
}
