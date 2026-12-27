//! Sessions written by an older LOTS. Migrations upgrade every saved session
//! once, but while a deploy goes on, an older LOTS can still be running and
//! write its own format after that. Each step takes a session one format further.

use std::collections::BTreeMap;

use lots_core::command::Sign;
use lots_core::game::{Game, Nomination, PointingVote};
use lots_core::messages::Message;
use lots_core::session::Session;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// How sessions are written now. Raise it when an older LOTS couldn't read them,
/// and add a step from the one before.
/// From 4, night messages are kept beside the rest, since they change least.
/// From 5, a pointing vote says which character type takes part, not team.
/// From 6, votes are kept beside the rest too, since they change most.
pub const FORMAT: i32 = 6;
/// The oldest that can still be read. Older ones were only ever upgraded by
/// migrations, before anything could have written them again.
const OLDEST: i32 = 3;

/// What changes with every raised hand and every step of the pointer: the
/// nominations and their votes, hands up apart from a vote, what they show, and
/// a pointing vote. The rest of a session stays as it is meanwhile, so it isn't
/// written again.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Votes {
    #[serde(default)]
    nominations: Vec<Nomination>,
    #[serde(default)]
    hands: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    signs: BTreeMap<Uuid, Sign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pointing: Option<PointingVote>,
}

impl Votes {
    /// Takes them out of a game, which keeps none.
    pub fn take(game: &mut Game) -> Self {
        Self {
            nominations: std::mem::take(&mut game.nominations),
            hands: std::mem::take(&mut game.hands),
            signs: std::mem::take(&mut game.signs),
            pointing: game.pointing.take(),
        }
    }

    pub fn of(game: &Game) -> Self {
        Self {
            nominations: game.nominations.clone(),
            hands: game.hands.clone(),
            signs: game.signs.clone(),
            pointing: game.pointing.clone(),
        }
    }

    pub fn put(self, game: &mut Game) {
        game.nominations = self.nominations;
        game.hands = self.hands;
        game.signs = self.signs;
        game.pointing = self.pointing;
    }
}

/// A saved session, whatever format it was written in. The error says why not.
/// Only today's format reads `votes`: before, they were in the rest of the state,
/// and an older LOTS leaves the column as it was.
pub fn read(format: i32, state: &str, messages: &str, votes: &str) -> Result<Session, String> {
    if format == FORMAT {
        let mut session: Session = parse(state)?;
        session.messages = parse(messages).map_err(|err| format!("its night messages: {err}"))?;
        let votes: Votes = parse(votes).map_err(|err| format!("its votes: {err}"))?;
        votes.put(&mut session.game);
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
        // The votes were in the rest of the state, where they are read from still.
        5 => Ok(()),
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
    const SIX: &str = include_str!("saved/format-6.json");
    const FIVE: &str = include_str!("saved/format-5.json");
    const FOUR: &str = include_str!("saved/format-4.json");
    const THREE: &str = include_str!("saved/format-3.json");

    /// The state, night messages and votes, as their columns keep them.
    fn split(saved: &str) -> (String, String, String) {
        let saved: Value = serde_json::from_str(saved).unwrap();
        let votes = saved.get("votes").map_or("{}".into(), Value::to_string);
        (
            saved["state"].to_string(),
            saved["messages"].to_string(),
            votes,
        )
    }

    fn six() -> (String, String, String) {
        split(SIX)
    }

    /// Whatever changes how a session is written changes this too, so it has to
    /// be decided: either the change reads what is saved, or the format goes up.
    #[test]
    fn a_session_is_written_as_it_was_saved() {
        let (state, messages, votes) = six();
        let mut session = read(FORMAT, &state, &messages, &votes).unwrap();
        let written_votes = serde_json::to_value(Votes::take(&mut session.game)).unwrap();
        let mut written = serde_json::to_value(&session).unwrap();
        let written_messages = written["messages"].take();
        written["messages"] = Value::Array(Vec::new());
        assert_eq!(written, serde_json::from_str::<Value>(&state).unwrap());
        assert_eq!(
            written_messages,
            serde_json::from_str::<Value>(&messages).unwrap()
        );
        assert_eq!(
            written_votes,
            serde_json::from_str::<Value>(&votes).unwrap()
        );
    }

    #[test]
    fn every_older_format_reads_as_the_same_session() {
        let (state, messages, votes) = six();
        let now = read(FORMAT, &state, &messages, &votes).unwrap();
        let now = serde_json::to_value(now).unwrap();
        let (state, messages, _) = split(FIVE);
        // An older LOTS leaves the votes column as it was: they are in the state.
        let five = read(5, &state, &messages, r#"{"hands":["stale"]}"#).unwrap();
        let (state, messages, _) = split(FOUR);
        let four = read(4, &state, &messages, "{}").unwrap();
        // An older LOTS left the night messages column as it was made.
        let three = read(3, THREE, "[]", "{}").unwrap();
        assert_eq!(three.messages.len(), 1);
        for then in [five, four, three] {
            assert_eq!(serde_json::to_value(&then).unwrap(), now);
            let pointed = &then.game.pointed[0];
            assert_eq!(pointed.character_type.as_deref(), Some("wrecker"));
        }
    }

    #[test]
    fn a_format_that_is_too_old_or_too_new_is_refused() {
        let (state, messages, votes) = six();
        for format in [OLDEST - 1, FORMAT + 1] {
            let refused = read(format, &state, &messages, &votes).unwrap_err();
            assert_eq!(refused, format!("it is in format {format}"));
        }
    }
}
