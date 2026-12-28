//! Rules packs.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::character::{self, Entry, TypeField};
use super::fields::{self, Fields, Problems, check_whole};
use super::ids;
use super::presets::{self, Preset};
use super::{
    About, CharacterType, Counted, DeadVotes, PACK_BYTES, PackReminder, Problem, Side, Sides, Size,
    Terms, Ties, TypeKind, Votes,
};
use crate::talk::{LOCATION_LONGEST, MOST_LOCATIONS};

/// A rules pack that passed every check.
#[derive(Debug)]
pub struct Pack {
    pub(super) about: About,
    pub(super) character_types: Vec<CharacterType>,
    pub(super) setup: BTreeMap<u32, BTreeMap<String, u32>>,
    pub(super) sizes: Vec<Size>,
    pub(super) votes: Votes,
    pub(super) sides: Sides,
    pub(super) terms: Terms,
    pub(super) steps: Vec<Step>,
    pub(super) death_reminders: Vec<String>,
    /// Reminder tokens of no character.
    pub(super) reminders: Vec<PackReminder>,
    /// Reminder token texts that take a seat's ability away, for traits.
    pub(super) no_ability: Vec<String>,
    /// Where people can go to talk by day.
    pub(super) locations: Vec<String>,
    pub(super) footnote: Option<String>,
    pub(super) characters: Vec<Entry>,
    pub(super) messages: Vec<Preset>,
    /// Fields of the pack itself that LOTS doesn't know.
    pub(super) unsupported: Vec<String>,
    /// Whether underscores in character IDs count, here and in scripts.
    pub(super) ignores_underscores: bool,
}

/// Where people can go to talk by day: as many and as long as storytellers can
/// make them, and each one once.
fn locations(file: &Fields, problems: &mut Problems) -> Vec<String> {
    let names = file.texts("locations", MOST_LOCATIONS, LOCATION_LONGEST, problems);
    let names: Vec<String> = names.iter().map(|name| name.trim().to_string()).collect();
    for (at, name) in names.iter().enumerate() {
        if names[..at].contains(name) {
            problems.add(
                format!("locations[{at}]"),
                "Each location needs a name of its own.",
            );
        }
    }
    names
}

/// Reminder tokens of no character: each its text, or the text with a picture
/// and the side it stands for. Up to 20, each text once.
fn reminders(file: &Fields, problems: &mut Problems) -> Vec<PackReminder> {
    let Some(given) = file.get("reminders") else {
        return Vec::new();
    };
    let Some(given) = given.as_array().filter(|all| all.len() <= 20) else {
        problems.add(
            "reminders",
            "This must be a list of up to 20 reminder tokens.",
        );
        return Vec::new();
    };
    let mut all: Vec<PackReminder> = Vec::new();
    for (at, one) in given.iter().enumerate() {
        let path = format!("reminders[{at}]");
        let (text, image, side) = match one {
            Value::String(text) => (Some(text.as_str()), None, None),
            Value::Object(fields) => (
                fields.get("text").and_then(Value::as_str),
                fields.get("image"),
                fields.get("side"),
            ),
            _ => (None, None, None),
        };
        let text = text.map(str::trim).filter(|text| {
            (1..=60).contains(&text.chars().count()) && !text.chars().any(char::is_control)
        });
        let Some(text) = text else {
            problems.add(
                path,
                "This must be the token's text, up to 60 characters, or an object with \
                 that as its \"text\".",
            );
            continue;
        };
        let image = match image {
            None => None,
            Some(Value::String(link))
                if link.starts_with("https://") && link.chars().count() <= 500 =>
            {
                Some(link.clone())
            }
            Some(_) => {
                problems.add(
                    format!("{path}.image"),
                    "This must be a link that starts with https://, no longer than 500 \
                     characters.",
                );
                None
            }
        };
        let side = match side.and_then(Value::as_str) {
            None if side.is_none() => None,
            Some("good") => Some(Side::Good),
            Some("evil") => Some(Side::Evil),
            _ => {
                problems.add(format!("{path}.side"), "This must be \"good\" or \"evil\".");
                None
            }
        };
        if all.iter().any(|before| before.text == text) {
            problems.add(path, "Each reminder token needs a text of its own.");
            continue;
        }
        all.push(PackReminder {
            text: text.to_string(),
            image,
            side,
        });
    }
    all
}

/// A night step that isn't a character's.
#[derive(Debug)]
pub(super) struct Step {
    pub id: String,
    pub name: String,
    pub reminder: Option<String>,
    pub first: Option<f64>,
    pub other: Option<f64>,
}

/// The version of the rules pack format this release reads. Version 1 called
/// character types teams.
pub const FORMAT_VERSION: u64 = 2;

const KNOWN: [&str; 18] = [
    "format",
    "formatVersion",
    "name",
    "author",
    "version",
    "characterTypes",
    "setup",
    "sizes",
    "votes",
    "sides",
    "terms",
    "nightSteps",
    "deathReminders",
    "reminders",
    "noAbility",
    "locations",
    "footnote",
    "messages",
];

impl Pack {
    /// Reads a file, or lists everything wrong with it.
    pub fn read(text: &str) -> Result<Self, Vec<Problem>> {
        let mut file = fields::parse(text, PACK_BYTES)?;
        let mut problems = Problems::default();
        let ignores_underscores = ids::ignored(&file, &mut problems);
        if ignores_underscores {
            ids::in_pack(&mut file);
        }
        let Some(file) = fields::fields(&file, String::new(), &mut problems) else {
            return Err(problems.0);
        };
        // The rest of another format would only confuse.
        if file.get("format") != Some(&json!("lots-rules-pack")) {
            problems.add(
                "format",
                "This isn't a LOTS rules pack: its format must be \"lots-rules-pack\".",
            );
            return Err(problems.0);
        }
        if file.get("formatVersion") == Some(&json!(1)) {
            problems.add(
                "formatVersion",
                "This rules pack is in format version 1, which called character types teams. \
                 To read it, set \"formatVersion\" to 2, rename \"teams\" to \"characterTypes\", \
                 and rename each character's \"team\" to \"characterType\", as well as \"team\" \
                 in the players of its messages.",
            );
            return Err(problems.0);
        }
        if file.get("formatVersion") != Some(&json!(FORMAT_VERSION)) {
            problems.add(
                "formatVersion",
                format!("This version of LOTS reads only format version {FORMAT_VERSION}."),
            );
            return Err(problems.0);
        }
        let name = file.name("name", 100, &mut problems);
        let author = file.text("author", 100, &mut problems);
        let version = file.text("version", 50, &mut problems);
        let character_types = character_types(&file, &mut problems);
        let setup = setup(&file, &character_types, &mut problems);
        let sizes = sizes(&file, &mut problems);
        let votes = votes(&file, &mut problems);
        let sides = sides(&file, &mut problems);
        let terms = terms(&file, &mut problems);
        let steps = steps(&file, &mut problems);
        let death_reminders = file.texts("deathReminders", 20, 60, &mut problems);
        let reminders = reminders(&file, &mut problems);
        let no_ability = file.texts("noAbility", 20, 60, &mut problems);
        let locations = locations(&file, &mut problems);
        let footnote = file.text("footnote", 200, &mut problems);
        let characters = characters(&file, &character_types, &steps, &mut problems);
        let mut mentions = Vec::new();
        let messages = presets::read(
            &file,
            50,
            TypeField::Pack,
            &character_types,
            &mut mentions,
            &mut problems,
        );
        mentions.extend(characters.iter().flat_map(|one| one.mentions.clone()));
        let exists = |id: &str| characters.iter().any(|one| one.character.id == id);
        presets::check_mentions(&mentions, exists, &mut problems);
        let known: Vec<&str> = KNOWN
            .into_iter()
            .chain(["characters", ids::FIELD])
            .collect();
        let unsupported = file
            .unknown(&known)
            .into_iter()
            .map(|field| format!("The field \"{field}\" in the rules pack"))
            .collect();
        match name {
            Some(name) if problems.0.is_empty() => Ok(Self {
                about: About {
                    name,
                    author,
                    version,
                },
                character_types,
                setup,
                sizes,
                votes,
                sides,
                terms,
                steps,
                death_reminders,
                reminders,
                no_ability,
                locations,
                footnote: footnote.filter(|text| !text.is_empty()),
                characters,
                messages,
                unsupported,
                ignores_underscores,
            }),
            _ => Err(problems.0),
        }
    }

    pub fn name(&self) -> &str {
        &self.about.name
    }

    pub fn sides(&self) -> &Sides {
        &self.sides
    }

    /// What it asks for that LOTS can't do yet.
    pub fn unsupported(&self) -> Vec<String> {
        let mut all = self.unsupported.clone();
        all.extend(character::describe(self.characters.iter()));
        all
    }
}

/// Every object in a list, with its place.
fn each<'a>(
    file: &Fields<'a>,
    field: &str,
    max: usize,
    problems: &mut Problems,
) -> Vec<Fields<'a>> {
    file.list(field, max, problems)
        .iter()
        .enumerate()
        .filter_map(|(at, value)| fields::fields(value, format!("{field}[{at}]"), problems))
        .collect()
}

/// An ID that nothing in `taken` has.
fn new_id(from: &Fields, taken: &mut BTreeSet<String>, problems: &mut Problems) -> Option<String> {
    let id = from.id("id", problems)?;
    if taken.insert(id.clone()) {
        return Some(id);
    }
    problems.add(
        from.path("id"),
        format!("The ID \"{id}\" is used more than once."),
    );
    None
}

fn character_types(file: &Fields, problems: &mut Problems) -> Vec<CharacterType> {
    let before = problems.0.len();
    let mut taken = BTreeSet::new();
    let mut character_types = Vec::new();
    for character_type in each(file, "characterTypes", 20, problems) {
        let id = new_id(&character_type, &mut taken, problems);
        let name = character_type.name("name", 60, problems);
        let color = character_type.color("color", problems);
        let kind = match character_type.get("kind").and_then(Value::as_str) {
            Some("player") => Some(TypeKind::Player),
            Some("traveller") => Some(TypeKind::Traveller),
            Some("mutator") => Some(TypeKind::Mutator),
            _ => {
                problems.add(
                    character_type.path("kind"),
                    "This must be player, traveller or mutator.",
                );
                None
            }
        };
        let side = match (kind, character_type.get("side").and_then(Value::as_str)) {
            (Some(TypeKind::Player), Some("good")) => Some(Side::Good),
            (Some(TypeKind::Player), Some("evil")) => Some(Side::Evil),
            (Some(TypeKind::Player), _) => {
                problems.add(
                    character_type.path("side"),
                    "A player character type needs a side: good or evil.",
                );
                None
            }
            _ if character_type.get("side").is_some() => {
                problems.add(
                    character_type.path("side"),
                    "Only player character types have a side.",
                );
                None
            }
            _ => None,
        };
        let sees_bluffs = match character_type.get("seesBluffs") {
            None => false,
            Some(Value::Bool(sees)) if !sees || kind != Some(TypeKind::Player) => {
                if *sees && kind.is_some() {
                    problems.add(
                        character_type.path("seesBluffs"),
                        "Only player character types see bluffs.",
                    );
                }
                false
            }
            Some(Value::Bool(_)) => true,
            Some(_) => {
                problems.add(
                    character_type.path("seesBluffs"),
                    "This must be true or false.",
                );
                false
            }
        };
        let listed = match character_type.get("listed") {
            None => None,
            Some(Value::Bool(listed)) => Some(*listed),
            Some(_) => {
                problems.add(character_type.path("listed"), "This must be true or false.");
                None
            }
        };
        if let (Some(id), Some(name), Some(kind)) = (id, name, kind) {
            character_types.push(CharacterType {
                id,
                name,
                color: color.unwrap_or_default(),
                kind,
                side,
                sees_bluffs,
                listed,
            });
        }
    }
    if character_types.is_empty() && problems.0.len() == before {
        problems.add(
            "characterTypes",
            "A rules pack needs at least one character type.",
        );
    }
    character_types
}

fn setup(
    file: &Fields,
    character_types: &[CharacterType],
    problems: &mut Problems,
) -> BTreeMap<u32, BTreeMap<String, u32>> {
    let mut setup = BTreeMap::new();
    let Some(value) = file.get("setup") else {
        return setup;
    };
    let Some(counts) = fields::fields(value, "setup".into(), problems) else {
        return setup;
    };
    for (key, value) in counts.object {
        let path = counts.path(key);
        let players = key
            .parse::<u32>()
            .ok()
            .filter(|players| (1..=99).contains(players) && players.to_string() == *key);
        let Some(players) = players else {
            problems.add(
                path,
                "Name each entry with a number of players, from 1 to 99.",
            );
            continue;
        };
        let Some(per_type) = fields::fields(value, path.clone(), problems) else {
            continue;
        };
        let before = problems.0.len();
        let mut numbers = BTreeMap::new();
        for (character_type, number) in per_type.object {
            let path = per_type.path(character_type);
            match character_types
                .iter()
                .find(|defined| defined.id == *character_type)
            {
                None => problems.add(
                    path,
                    format!("No character type called \"{character_type}\" in this rules pack."),
                ),
                Some(defined) if defined.kind != TypeKind::Player => {
                    problems.add(path, "Only player character types have setup numbers.");
                }
                Some(_) => {
                    if let Some(number) = check_whole(number, path, 0..=20, problems) {
                        numbers.insert(character_type.clone(), number);
                    }
                }
            }
        }
        let sum: u32 = numbers.values().sum();
        if problems.0.len() == before && sum != players {
            problems.add(
                path,
                format!("These numbers add up to {sum}, not {players}."),
            );
        }
        setup.insert(players, numbers);
    }
    setup
}

fn sizes(file: &Fields, problems: &mut Problems) -> Vec<Size> {
    let mut sizes: Vec<Size> = Vec::new();
    for size in each(file, "sizes", 20, problems) {
        let name = size.name("name", 60, problems);
        let min = size.whole("min", 1..=99, problems);
        let max = size.whole("max", 1..=99, problems);
        let bluffs = size.whole("bluffs", 0..=20, problems);
        let (Some(name), Some(min), Some(max), Some(bluffs)) = (name, min, max, bluffs) else {
            continue;
        };
        if min > max {
            problems.add(size.path, "Its min is above its max.");
            continue;
        }
        if let Some(other) = sizes
            .iter()
            .find(|other| min <= other.max && other.min <= max)
        {
            problems.add(
                size.path,
                format!(
                    "This overlaps \"{}\". A player count can have only one size.",
                    other.name
                ),
            );
            continue;
        }
        sizes.push(Size {
            name,
            min,
            max,
            bluffs,
        });
    }
    sizes
}

fn votes(file: &Fields, problems: &mut Problems) -> Votes {
    let mut votes = Votes::default();
    let Some(value) = file.get("votes") else {
        return votes;
    };
    let Some(from) = fields::fields(value, "votes".into(), problems) else {
        return votes;
    };
    for (field, requirement) in [
        ("execution", &mut votes.execution),
        ("exile", &mut votes.exile),
    ] {
        let Some(value) = from.get(field) else {
            continue;
        };
        let Some(from) = fields::fields(value, from.path(field), problems) else {
            continue;
        };
        let share = from
            .get("share")
            .and_then(Value::as_array)
            .and_then(|share| {
                let number = |at: usize| {
                    let number = u32::try_from(share.get(at)?.as_u64()?).ok()?;
                    (1..=100).contains(&number).then_some(number)
                };
                (share.len() == 2).then_some([number(0)?, number(1)?])
            });
        match share {
            Some(share) => requirement.share = share,
            None => problems.add(
                from.path("share"),
                "Write a share as two whole numbers from 1 to 100, such as [1, 2] for half.",
            ),
        }
        match from.get("of").and_then(Value::as_str) {
            Some("living") => requirement.of = Counted::Living,
            Some("everyone") => requirement.of = Counted::Everyone,
            _ => problems.add(from.path("of"), "This must be living or everyone."),
        }
    }
    match from.get("dead").map(Value::as_str) {
        None => {}
        Some(Some("once")) => votes.dead = DeadVotes::Once,
        Some(Some("never")) => votes.dead = DeadVotes::Never,
        Some(Some("always")) => votes.dead = DeadVotes::Always,
        Some(_) => problems.add(from.path("dead"), "This must be once, never or always."),
    }
    match from.get("ties").map(Value::as_str) {
        None => {}
        Some(Some("nobody")) => votes.ties = Ties::Nobody,
        Some(Some("first")) => votes.ties = Ties::First,
        Some(Some("last")) => votes.ties = Ties::Last,
        Some(_) => problems.add(from.path("ties"), "This must be nobody, first or last."),
    }
    if let Some(value) = from.get("nominations")
        && let Some(from) = fields::fields(value, from.path("nominations"), problems)
    {
        for (field, limit) in [
            ("made", &mut votes.nominations.made),
            ("received", &mut votes.nominations.received),
        ] {
            // Elsewhere null is the same as nothing. Here it takes the limit away.
            match from.object.get(field) {
                None => {}
                Some(Value::Null) => *limit = None,
                Some(number) => {
                    let number = check_whole(number, from.path(field), 1..=20, problems);
                    *limit = number.or(*limit);
                }
            }
        }
    }
    votes
}

fn sides(file: &Fields, problems: &mut Problems) -> Sides {
    let mut sides = Sides::default();
    let Some(value) = file.get("sides") else {
        return sides;
    };
    let Some(from) = fields::fields(value, "sides".into(), problems) else {
        return sides;
    };
    for (field, name) in [("good", &mut sides.good), ("evil", &mut sides.evil)] {
        if from.get(field).is_some()
            && let Some(new) = from.name(field, 30, problems)
        {
            *name = new;
        }
    }
    if sides.good.to_lowercase() == sides.evil.to_lowercase() {
        problems.add("sides", "The two sides need different names.");
    }
    sides
}

fn terms(file: &Fields, problems: &mut Problems) -> Terms {
    let mut terms = Terms::default();
    let Some(value) = file.get("terms") else {
        return terms;
    };
    let Some(from) = fields::fields(value, "terms".into(), problems) else {
        return terms;
    };
    for (field, term) in [
        ("circle", &mut terms.circle),
        ("mutators", &mut terms.mutators),
    ] {
        if from.get(field).is_some() {
            *term = from.name(field, 30, problems);
        }
    }
    for field in from.unknown(&Terms::FIELDS) {
        problems.add("terms", format!("LOTS has no word called \"{field}\"."));
    }
    terms
}

fn steps(file: &Fields, problems: &mut Problems) -> Vec<Step> {
    let mut taken = BTreeSet::new();
    let mut steps = Vec::new();
    for step in each(file, "nightSteps", 50, problems) {
        let id = new_id(&step, &mut taken, problems);
        let name = step.name("name", 60, problems);
        let reminder = step.text("reminder", 1000, problems);
        let first = step.night("firstNight", problems);
        let other = step.night("otherNight", problems);
        if let (Some(id), Some(name)) = (id, name) {
            steps.push(Step {
                id,
                name,
                reminder: reminder.filter(|text| !text.is_empty()),
                first,
                other,
            });
        }
    }
    steps
}

fn characters(
    file: &Fields,
    character_types: &[CharacterType],
    steps: &[Step],
    problems: &mut Problems,
) -> Vec<Entry> {
    let mut taken = BTreeSet::new();
    let mut characters = Vec::new();
    for from in each(file, "characters", 500, problems) {
        let id = new_id(&from, &mut taken, problems);
        if let Some(id) = &id
            && steps.iter().any(|step| step.id == *id)
        {
            problems.add(
                from.path("id"),
                format!("\"{id}\" is already a night step."),
            );
        }
        // The other fields are checked even without a usable ID.
        let character = character::read(
            id.clone().unwrap_or_default(),
            &from,
            TypeField::Pack,
            character_types,
            problems,
        );
        if id.is_some() {
            characters.extend(character);
        }
    }
    characters
}
