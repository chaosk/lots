//! What each person in a session is, and which commands that allows.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::Command;

/// Someone's part in a session. Everyone in it has exactly one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Part {
    Storyteller,
    Player { seat: Uuid },
    Spectator,
}

impl Part {
    /// Whether this part may ever do this. Everything that isn't named here is
    /// for storytellers.
    pub fn allows(self, command: &Command) -> bool {
        use Command::*;
        match command {
            AnswerInvitation { .. } => self != Self::Storyteller,
            RaiseHand { .. }
            | OpenMessage { .. }
            | ReplyToMessage { .. }
            | LeaveSeat
            | SetOwnCharacter { .. }
            | SetOwnAlignment { .. }
            | SetOwnBluffs { .. }
            | Suspect { .. }
            | AddNote { .. }
            | TurnNote { .. }
            | RewriteNote { .. }
            | RemoveNote { .. } => matches!(self, Self::Player { .. }),
            Sit { .. } | AskForBoard | StopAskingForBoard => self == Self::Spectator,
            _ => self == Self::Storyteller,
        }
    }
}
