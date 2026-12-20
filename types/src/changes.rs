//! What changed in someone's view since the last one they were sent, so that
//! only that is sent. Each person's view is worked out in full first, so they
//! are never sent anything they couldn't see in it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One step into a view: a field or a map's key, or a place in a list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Step {
    At(usize),
    Key(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Change {
    /// This value there, in place of what was, or added at the end of a list.
    Set { path: Vec<Step>, value: Value },
    /// A map's key is gone.
    Remove { path: Vec<Step> },
    /// A list is shorter.
    Shorten { path: Vec<Step>, length: usize },
}

/// What makes `before` into `after`.
pub fn between(before: &Value, after: &Value) -> Vec<Change> {
    let mut changes = Vec::new();
    compare(before, after, &mut Vec::new(), &mut changes);
    changes
}

fn compare(before: &Value, after: &Value, path: &mut Vec<Step>, changes: &mut Vec<Change>) {
    if before == after {
        return;
    }
    match (before, after) {
        (Value::Object(was), Value::Object(is)) => {
            for (key, value) in is {
                path.push(Step::Key(key.clone()));
                match was.get(key) {
                    Some(old) => compare(old, value, path, changes),
                    None => changes.push(Change::Set {
                        path: path.clone(),
                        value: value.clone(),
                    }),
                }
                path.pop();
            }
            for key in was.keys().filter(|key| !is.contains_key(*key)) {
                let mut path = path.clone();
                path.push(Step::Key(key.clone()));
                changes.push(Change::Remove { path });
            }
        }
        (Value::Array(was), Value::Array(is)) => {
            for (at, value) in is.iter().enumerate() {
                path.push(Step::At(at));
                match was.get(at) {
                    Some(old) => compare(old, value, path, changes),
                    None => changes.push(Change::Set {
                        path: path.clone(),
                        value: value.clone(),
                    }),
                }
                path.pop();
            }
            if is.len() < was.len() {
                changes.push(Change::Shorten {
                    path: path.clone(),
                    length: is.len(),
                });
            }
        }
        _ => changes.push(Change::Set {
            path: path.clone(),
            value: after.clone(),
        }),
    }
}

/// Makes the last view into the next. False if they don't fit it, and then
/// the view is no good any more.
pub fn apply(view: &mut Value, changes: &[Change]) -> bool {
    changes
        .iter()
        .all(|change| apply_one(view, change).is_some())
}

fn apply_one(view: &mut Value, change: &Change) -> Option<()> {
    match change {
        Change::Set { path, value } => {
            let Some((last, parent)) = path.split_last() else {
                *view = value.clone();
                return Some(());
            };
            match (walk(view, parent)?, last) {
                (Value::Object(map), Step::Key(key)) => {
                    map.insert(key.clone(), value.clone());
                }
                (Value::Array(list), Step::At(at)) if *at < list.len() => {
                    list[*at] = value.clone();
                }
                (Value::Array(list), Step::At(at)) if *at == list.len() => {
                    list.push(value.clone());
                }
                _ => return None,
            }
        }
        Change::Remove { path } => {
            let (Step::Key(key), parent) = path.split_last()? else {
                return None;
            };
            walk(view, parent)?.as_object_mut()?.remove(key)?;
        }
        Change::Shorten { path, length } => {
            let list = walk(view, path)?.as_array_mut()?;
            if *length > list.len() {
                return None;
            }
            list.truncate(*length);
        }
    }
    Some(())
}

fn walk<'a>(mut at: &'a mut Value, path: &[Step]) -> Option<&'a mut Value> {
    for step in path {
        at = match (at, step) {
            (Value::Object(map), Step::Key(key)) => map.get_mut(key)?,
            (Value::Array(list), Step::At(index)) => list.get_mut(*index)?,
            _ => return None,
        };
    }
    Some(at)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[track_caller]
    fn round_trip(before: Value, after: Value) -> Vec<Change> {
        let changes = between(&before, &after);
        let sent: Vec<Change> =
            serde_json::from_str(&serde_json::to_string(&changes).unwrap()).unwrap();
        let mut view = before;
        assert!(apply(&mut view, &sent));
        assert_eq!(view, after);
        changes
    }

    #[test]
    fn the_same_view_has_no_changes() {
        let view = json!({ "a": [1, { "b": null }], "c": "d" });
        assert!(round_trip(view.clone(), view).is_empty());
    }

    #[test]
    fn only_what_changed_is_sent() {
        let changes = round_trip(
            json!({ "hands": [1, 2], "seats": [{ "name": "Ada" }, { "name": "Bo" }] }),
            json!({ "hands": [1, 2, 3], "seats": [{ "name": "Ada" }, { "name": "Cy" }] }),
        );
        assert_eq!(changes.len(), 2);
    }

    #[test]
    fn lists_and_maps_shrink_and_grow() {
        round_trip(
            json!({ "list": [1, 2, 3], "map": { "x": 1, "y": 2 }, "gone": true }),
            json!({ "list": [1], "map": { "y": 3, "z": [] }, "new": { "deep": [null] } }),
        );
        round_trip(json!([1, [2, 3]]), json!([[], [2], 4, 5]));
        round_trip(json!({ "a": 1 }), json!("something else"));
    }

    #[test]
    fn changes_that_dont_fit_are_refused() {
        let mut view = json!({ "list": [1] });
        let far = Change::Set {
            path: vec![Step::Key("list".into()), Step::At(3)],
            value: json!(2),
        };
        assert!(!apply(&mut view, &[far]));
        let longer = Change::Shorten {
            path: vec![Step::Key("list".into())],
            length: 2,
        };
        assert!(!apply(&mut view, &[longer]));
        let missing = Change::Remove {
            path: vec![Step::Key("nothing".into())],
        };
        assert!(!apply(&mut view, &[missing]));
    }
}
