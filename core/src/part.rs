//! What each person in a game may do.

use serde::{Deserialize, Serialize};

use crate::command::Command;

/// Someone's part in a game. People without one can't tell that it exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Storyteller,
}

impl Part {
    pub fn allows(self, _command: &Command) -> bool {
        match self {
            Self::Storyteller => true,
        }
    }
}
