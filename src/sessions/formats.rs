//! Sessions written by an older LOTS. Migrations upgrade every saved session
//! once, but while a deploy goes on, an older LOTS can still be running and
//! write its own format after that. Each step takes a session one format further.

use lots_core::messages::Message;
use lots_core::session::Session;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// How sessions are written now. Raise it when an older LOTS couldn't read them,
/// and add a step from the one before.
/// From 4, night messages are kept beside the rest, since they change least.
/// From 5, a pointing vote says which character type takes part, not team.
pub const FORMAT: i32 = 5;
/// The oldest that can still be read. Older ones were only ever upgraded by
/// migrations, before anything could have written them again.
const OLDEST: i32 = 3;

/// A saved session, whatever format it was written in. The error says why not.
pub fn read(format: i32, state: &str, messages: &str) -> Result<Session, String> {
    if format == FORMAT {
        let mut session: Session = parse(state)?;
        session.messages = parse(messages).map_err(|err| format!("its night messages: {err}"))?;
        return Ok(session);
    }
    if !(OLDEST..FORMAT).contains(&format) {
        return Err(format!("it is in format {format}"));
    }
    let mut state: Value = parse(state)?;
    let mut messages: Value = parse(messages)?;
    for from in format..FORMAT {
        step(from, &mut state, &mut messages)?;
    }
    let mut session: Session = from_value(state)?;
    session.messages = from_value::<Vec<Message>>(messages)?;
    Ok(session)
}

/// From one format to the next.
fn step(from: i32, state: &mut Value, messages: &mut Value) -> Result<(), String> {
    let state = state
        .as_object_mut()
        .ok_or_else(|| "its state isn't an object".to_string())?;
    match from {
        // The night messages were in the rest of the state.
        3 => {
            *messages = state.remove("messages").unwrap_or(Value::Array(Vec::new()));
            Ok(())
        }
        // Pointing votes named the team taking part.
        4 => {
            let Some(game) = state.get_mut("game").and_then(Value::as_object_mut) else {
                return Ok(());
            };
            let rename = |vote: &mut Value| {
                let Some(vote) = vote.as_object_mut() else {
                    return;
                };
                if let Some(team) = vote.remove("team") {
                    vote.insert("characterType".into(), team);
                }
            };
            if let Some(pointed) = game.get_mut("pointed").and_then(Value::as_array_mut) {
                pointed.iter_mut().for_each(rename);
            }
            if let Some(pointing) = game.get_mut("pointing") {
                rename(pointing);
            }
            Ok(())
        }
        _ => Err(format!("nothing upgrades format {from}")),
    }
}

fn parse<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|err| err.to_string())
}

fn from_value<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One of each, saved by LOTS itself. Each has a pointing vote, which named
    /// a team before format 5.
    const FIVE: &str = include_str!("saved/format-5.json");
    const FOUR: &str = include_str!("saved/format-4.json");
    const THREE: &str = include_str!("saved/format-3.json");

    fn split(saved: &str) -> (String, String) {
        let saved: Value = serde_json::from_str(saved).unwrap();
        (saved["state"].to_string(), saved["messages"].to_string())
    }

    fn five() -> (String, String) {
        split(FIVE)
    }

    /// Whatever changes how a session is written changes this too, so it has to
    /// be decided: either the change reads what is saved, or the format goes up.
    #[test]
    fn a_session_is_written_as_it_was_saved() {
        let (state, messages) = five();
        let session = read(FORMAT, &state, &messages).unwrap();
        let mut written = serde_json::to_value(&session).unwrap();
        let written_messages = written["messages"].take();
        written["messages"] = Value::Array(Vec::new());
        assert_eq!(written, serde_json::from_str::<Value>(&state).unwrap());
        assert_eq!(
            written_messages,
            serde_json::from_str::<Value>(&messages).unwrap()
        );
    }

    #[test]
    fn every_older_format_reads_as_the_same_session() {
        let (state, messages) = five();
        let now = serde_json::to_value(read(FORMAT, &state, &messages).unwrap()).unwrap();
        let (state, messages) = split(FOUR);
        let four = read(4, &state, &messages).unwrap();
        // An older LOTS left the night messages column as it was made.
        let three = read(3, THREE, "[]").unwrap();
        assert_eq!(three.messages.len(), 1);
        for then in [four, three] {
            assert_eq!(serde_json::to_value(&then).unwrap(), now);
            let pointed = &then.game.pointed[0];
            assert_eq!(pointed.character_type.as_deref(), Some("wrecker"));
        }
    }

    #[test]
    fn a_format_that_is_too_old_or_too_new_is_refused() {
        let (state, messages) = five();
        for format in [OLDEST - 1, FORMAT + 1] {
            let refused = read(format, &state, &messages).unwrap_err();
            assert_eq!(refused, format!("it is in format {format}"));
        }
    }
}
