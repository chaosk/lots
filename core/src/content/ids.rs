//! A rules pack may say that underscores in character IDs don't count, so that
//! `tea_cup` and `teacup` are one character. Then they are taken out of every
//! character ID, in the pack and in its scripts, before anything else is read.

use serde_json::Value;

use super::fields::Problems;

/// The pack's field that says so.
pub(super) const FIELD: &str = "idsIgnoreUnderscores";

/// Whether the pack says so. Anything but true or false is a problem.
pub(super) fn ignored(file: &Value, problems: &mut Problems) -> bool {
    match file.get(FIELD) {
        None => false,
        Some(Value::Bool(ignored)) => *ignored,
        Some(_) => {
            problems.add(FIELD, "This must be true or false.");
            false
        }
    }
}

fn strip(value: &mut Value) {
    if let Value::String(id) = value {
        id.retain(|letter| letter != '_');
    }
}

fn each(value: Option<&mut Value>, mut change: impl FnMut(&mut Value)) {
    if let Some(Value::Array(all)) = value {
        all.iter_mut().for_each(&mut change);
    }
}

/// The characters that messages name.
fn messages(owner: &mut Value) {
    each(owner.get_mut("messages"), |message| {
        each(message.get_mut("blocks"), |block| {
            each(block.get_mut("characters"), strip);
        });
    });
}

/// A character's own ID, those of its pairs, and those its messages name.
fn character(character: &mut Value) {
    if let Some(id) = character.get_mut("id") {
        strip(id);
    }
    each(character.get_mut("jinxes"), |rule| {
        if let Some(id) = rule.get_mut("id") {
            strip(id);
        }
    });
    messages(character);
}

pub(super) fn in_pack(file: &mut Value) {
    each(file.get_mut("characters"), character);
    // Scripts name night steps in the same lists as characters.
    each(file.get_mut("nightSteps"), |step| {
        if let Some(id) = step.get_mut("id") {
            strip(id);
        }
    });
    messages(file);
}

pub(super) fn in_script(file: &mut Value) {
    each(Some(file), |entry| match entry {
        Value::String(id) if id != "_meta" => strip(entry),
        Value::Object(object) if object.get("id").and_then(Value::as_str) == Some("_meta") => {
            for order in ["firstNight", "otherNight"] {
                each(object.get_mut(order), strip);
            }
        }
        Value::Object(_) => character(entry),
        _ => {}
    });
}
