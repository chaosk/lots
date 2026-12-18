//! Sound and pictures. LOTS decides who is where and what they may send, and a
//! voice server carries it. See `specs/005-voice-and-video/contracts/voice.md`.

mod line;
mod livekit;
mod recorder;

use std::sync::Arc;

use chrono::{DateTime, Utc};
use lots_core::talk::Sends;
use uuid::Uuid;

use crate::config::VoiceServer;
use crate::error::Result;
use lots_types::VoiceTraffic;

pub use line::{Conversation, Line, Person, Report, Wanted};
pub use livekit::LiveKit;
pub use recorder::{Order, Recorder};

/// The voice server, or what stands in for it in tests.
#[derive(Clone)]
pub enum Voice {
    LiveKit(Arc<LiveKit>),
    Recorder(Recorder),
}

/// Whether whoever is taken out may come back with a new pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    Moved,
    ForGood,
}

impl Voice {
    pub fn new(server: VoiceServer) -> Result<Self> {
        Ok(Self::LiveKit(Arc::new(LiveKit::new(server)?)))
    }

    /// Where browsers find it.
    pub fn url(&self) -> String {
        match self {
            Self::LiveKit(livekit) => livekit.url(),
            Self::Recorder(_) => "ws://voice.invalid".into(),
        }
    }

    /// Makes sure a conversation exists.
    pub async fn open(&self, conversation: &str) -> Result<()> {
        match self {
            Self::LiveKit(livekit) => livekit.open(conversation).await,
            Self::Recorder(recorder) => recorder.note(Order::Open(conversation.into())),
        }
    }

    /// What it has carried, if it says.
    pub async fn traffic(&self) -> Option<VoiceTraffic> {
        match self {
            Self::LiveKit(livekit) => livekit.traffic().await,
            Self::Recorder(_) => None,
        }
    }

    /// Ends a conversation for everyone in it.
    pub async fn close(&self, conversation: &str) -> Result<()> {
        match self {
            Self::LiveKit(livekit) => livekit.close(conversation).await,
            Self::Recorder(recorder) => recorder.note(Order::Close(conversation.into())),
        }
    }

    /// Lets one person into one conversation, soon, and only to listen.
    pub fn pass(&self, conversation: &str, who: Uuid, shown: bool, now: DateTime<Utc>) -> String {
        match self {
            Self::LiveKit(livekit) => livekit.pass(conversation, who, shown, now),
            Self::Recorder(recorder) => recorder.pass(conversation, who, shown),
        }
    }

    /// Sets what someone may send there. False if they aren't there.
    pub async fn allow(&self, conversation: &str, who: Uuid, sends: Sends) -> Result<bool> {
        match self {
            Self::LiveKit(livekit) => livekit.allow(conversation, who, sends).await,
            Self::Recorder(recorder) => recorder
                .note(Order::Allow(conversation.into(), who, sends))
                .map(|()| true),
        }
    }

    /// Takes someone out, and their passes with them.
    pub async fn remove(
        &self,
        conversation: &str,
        who: Uuid,
        removal: Removal,
        now: DateTime<Utc>,
    ) -> Result<()> {
        match self {
            Self::LiveKit(livekit) => livekit.remove(conversation, who, removal, now).await,
            Self::Recorder(recorder) => {
                recorder.note(Order::Remove(conversation.into(), who, removal))
            }
        }
    }
}
