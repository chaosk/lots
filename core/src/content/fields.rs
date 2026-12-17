//! Reading a file's fields one by one, collecting every problem on the way.

use serde_json::{Map, Value};

use super::Problem;

pub type Object = Map<String, Value>;

#[derive(Default)]
pub struct Problems(pub Vec<Problem>);

impl Problems {
    pub fn add(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.0.push(Problem {
            path: path.into(),
            message: message.into(),
        });
    }
}

/// The JSON in a file that isn't too big.
pub fn parse(text: &str, limit: usize) -> Result<Value, Vec<Problem>> {
    let refuse = |message: String| {
        let mut problems = Problems::default();
        problems.add("", message);
        Err(problems.0)
    };
    if text.len() > limit {
        let size = if limit >= 1024 * 1024 {
            format!("{} MB", limit / 1024 / 1024)
        } else {
            format!("{} KB", limit / 1024)
        };
        return refuse(format!("This file is larger than {size}."));
    }
    // Some editors start files with a mark that isn't JSON.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    serde_json::from_str(text).or_else(|err| refuse(format!("This isn't valid JSON: {err}.")))
}

/// One object in a file, and where it is.
pub struct Fields<'a> {
    pub object: &'a Object,
    pub path: String,
}

impl<'a> Fields<'a> {
    pub fn path(&self, field: &str) -> String {
        if self.path.is_empty() {
            field.into()
        } else {
            format!("{}.{field}", self.path)
        }
    }

    /// `null` counts as left out.
    pub fn get(&self, field: &str) -> Option<&'a Value> {
        self.object.get(field).filter(|value| !value.is_null())
    }

    pub fn text(&self, field: &str, max: usize, problems: &mut Problems) -> Option<String> {
        check_text(self.get(field)?, self.path(field), 0, max, problems)
    }

    /// Text that must be there and not be empty.
    pub fn name(&self, field: &str, max: usize, problems: &mut Problems) -> Option<String> {
        match self.get(field) {
            Some(value) => check_text(value, self.path(field), 1, max, problems),
            None => {
                problems.add(self.path(field), "This is missing.");
                None
            }
        }
    }

    /// Such as `#2f6fb3`.
    pub fn color(&self, field: &str, problems: &mut Problems) -> Option<String> {
        let color = self.name(field, 7, problems)?;
        if super::is_color(&color) {
            return Some(color);
        }
        problems.add(
            self.path(field),
            "Write a colour as # and six digits, such as #2f6fb3.",
        );
        None
    }

    pub fn id(&self, field: &str, problems: &mut Problems) -> Option<String> {
        let id = self.name(field, 50, problems)?;
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c);
        if id.chars().all(plain) {
            return Some(id);
        }
        problems.add(
            self.path(field),
            format!("Use only small letters, digits, - and _ in an ID, not \"{id}\"."),
        );
        None
    }

    pub fn whole(
        &self,
        field: &str,
        range: std::ops::RangeInclusive<u32>,
        problems: &mut Problems,
    ) -> Option<u32> {
        let path = self.path(field);
        let Some(value) = self.get(field) else {
            problems.add(path, "This is missing.");
            return None;
        };
        check_whole(value, path, range, problems)
    }

    /// A place in the night. Zero, like nothing at all, means there is none.
    pub fn night(&self, field: &str, problems: &mut Problems) -> Option<f64> {
        let value = self.get(field)?;
        match value
            .as_f64()
            .filter(|number| number.is_finite() && *number >= 0.0)
        {
            Some(number) => (number > 0.0).then_some(number),
            None => {
                problems.add(self.path(field), "This must be a number, 0 or more.");
                None
            }
        }
    }

    pub fn list(&self, field: &str, max: usize, problems: &mut Problems) -> &'a [Value] {
        let path = self.path(field);
        match self.get(field) {
            None => &[],
            Some(Value::Array(list)) if list.len() <= max => list,
            Some(Value::Array(_)) => {
                problems.add(path, format!("This has more than {max} entries."));
                &[]
            }
            Some(_) => {
                problems.add(path, "This must be a list.");
                &[]
            }
        }
    }

    pub fn texts(
        &self,
        field: &str,
        max: usize,
        each: usize,
        problems: &mut Problems,
    ) -> Vec<String> {
        self.list(field, max, problems)
            .iter()
            .enumerate()
            .filter_map(|(at, value)| {
                let path = format!("{}[{at}]", self.path(field));
                check_text(value, path, 1, each, problems)
            })
            .collect()
    }

    pub fn unknown(&self, known: &[&str]) -> Vec<String> {
        self.object
            .keys()
            .filter(|field| !known.contains(&field.as_str()))
            .cloned()
            .collect()
    }
}

/// An object, or a problem.
pub fn fields<'a>(value: &'a Value, path: String, problems: &mut Problems) -> Option<Fields<'a>> {
    match value {
        Value::Object(object) => Some(Fields { object, path }),
        _ => {
            problems.add(path, "This must be an object, written in { }.");
            None
        }
    }
}

pub fn check_whole(
    value: &Value,
    path: String,
    range: std::ops::RangeInclusive<u32>,
    problems: &mut Problems,
) -> Option<u32> {
    let number = value
        .as_u64()
        .and_then(|number| u32::try_from(number).ok())
        .filter(|number| range.contains(number));
    if number.is_none() {
        let (from, to) = (range.start(), range.end());
        problems.add(
            path,
            format!("This must be a whole number from {from} to {to}."),
        );
    }
    number
}

fn check_text(
    value: &Value,
    path: String,
    min: usize,
    max: usize,
    problems: &mut Problems,
) -> Option<String> {
    let Value::String(text) = value else {
        problems.add(path, "This must be text.");
        return None;
    };
    let length = text.chars().count();
    if length > max {
        problems.add(path, format!("This is longer than {max} characters."));
    } else if length < min || (min > 0 && text.trim().is_empty()) {
        problems.add(path, "This is empty.");
    } else {
        return Some(text.clone());
    }
    None
}
