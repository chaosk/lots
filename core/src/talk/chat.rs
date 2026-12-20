//! Who writes where in text, and who may read it. Nobody is told that there is
//! something they may not read, except that everyone sees when one player passes
//! another a message.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::part::Part;
use crate::session::Session;

/// Why a player can't text another player (feature 006).
pub const ONLY_BESIDE: &str = "You can write only to the players beside you.";

/// Who someone writes with, as they see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Talk {
    /// Players and storytellers write, and spectators read along.
    Everyone,
    /// Spectators and storytellers. Players don't know about it.
    Spectators,
    /// One player with all storytellers, as that player sees it.
    Storytellers,
    /// For a player, another player. For a storyteller, any player, and the
    /// other storytellers read it too.
    Player { person: Uuid },
    /// What two players write to each other, as storytellers read it. Nobody
    /// writes here.
    Between { one: Uuid, other: Uuid },
    /// Storytellers among themselves. Nobody else knows that it is there.
    Tellers,
}

/// What someone is, as far as text is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    Storyteller,
    Player,
    Spectator,
}

impl From<Part> for Reader {
    fn from(part: Part) -> Self {
        match part {
            Part::Storyteller => Self::Storyteller,
            Part::Player { .. } => Self::Player,
            Part::Spectator => Self::Spectator,
        }
    }
}

/// The kinds of place that text is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Players and storytellers, with spectators reading along.
    Everyone,
    /// Spectators and storytellers.
    Spectators,
    /// One player and the storytellers.
    Storytellers,
    /// One player to another.
    Direct,
    /// Storytellers among themselves.
    Tellers,
}

impl Kind {
    pub const ALL: [Self; 5] = [
        Self::Everyone,
        Self::Spectators,
        Self::Storytellers,
        Self::Direct,
        Self::Tellers,
    ];

    /// What it is called where messages are kept.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Spectators => "spectators",
            Self::Storytellers => "storytellers",
            Self::Direct => "direct",
            Self::Tellers => "tellers",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// Where a message goes, the same for everyone who reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    pub kind: Kind,
    /// The player who talks with storytellers, or who a direct message is for.
    pub with: Option<Uuid>,
}

impl Channel {
    /// Where `from` writes with `to`, or why they can't.
    pub fn of(session: &Session, from: Uuid, to: Talk) -> Result<Self, &'static str> {
        let Some(reader) = session.part_of(from).map(Reader::from) else {
            return Err("You aren't in this session.");
        };
        let channel = |kind, with| Ok(Self { kind, with });
        match (to, reader) {
            (Talk::Everyone, Reader::Spectator) => {
                Err("Only players and storytellers can write here.")
            }
            (Talk::Everyone, _) => channel(Kind::Everyone, None),
            (Talk::Spectators, Reader::Player) => {
                Err("Only spectators and storytellers can write here.")
            }
            (Talk::Spectators, _) => channel(Kind::Spectators, None),
            (Talk::Storytellers, Reader::Player) => channel(Kind::Storytellers, Some(from)),
            (Talk::Player { person }, Reader::Storyteller) => match session.part_of(person) {
                Some(Part::Player { .. }) => channel(Kind::Storytellers, Some(person)),
                _ => Err("They aren't playing now."),
            },
            // Only to those beside (feature 006).
            (Talk::Player { person }, Reader::Player) => {
                if session.neighbours(from).contains(&person) {
                    channel(Kind::Direct, Some(person))
                } else if session.fellows(from).iter().any(|one| one.person == person) {
                    Err(ONLY_BESIDE)
                } else {
                    Err("They aren't playing now.")
                }
            }
            (Talk::Between { .. }, _) => Err("Only the two players can write there."),
            (Talk::Tellers, Reader::Storyteller) => channel(Kind::Tellers, None),
            (Talk::Tellers, _) => Err("Only storytellers can write there."),
            (Talk::Storytellers | Talk::Player { .. }, _) => Err("Only players can write there."),
        }
    }

    /// Who a direct message between players is for.
    pub fn between_players(self) -> Option<Uuid> {
        self.with.filter(|_| self.kind == Kind::Direct)
    }

    /// How this looks to `who`, if they may read what `from` wrote here.
    pub fn seen_by(self, who: Uuid, reader: Reader, from: Uuid) -> Option<Talk> {
        match (self.kind, reader) {
            (Kind::Everyone, _) => Some(Talk::Everyone),
            (Kind::Spectators, Reader::Storyteller | Reader::Spectator) => Some(Talk::Spectators),
            (Kind::Tellers, Reader::Storyteller) => Some(Talk::Tellers),
            (Kind::Storytellers, Reader::Storyteller) => Some(Talk::Player { person: self.with? }),
            (Kind::Storytellers, Reader::Player) if self.with == Some(who) => {
                Some(Talk::Storytellers)
            }
            (Kind::Direct, Reader::Player) if from == who => {
                Some(Talk::Player { person: self.with? })
            }
            (Kind::Direct, Reader::Player) if self.with == Some(who) => {
                Some(Talk::Player { person: from })
            }
            // The same for both directions.
            (Kind::Direct, Reader::Storyteller) => {
                let with = self.with?;
                let (one, other) = (from.min(with), from.max(with));
                Some(Talk::Between { one, other })
            }
            _ => None,
        }
    }
}

/// The most someone could read, by kind, so that a search for their messages
/// needn't look at the rest. [`Channel::seen_by`] still decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Readable {
    /// Whoever wrote there, and with whomever.
    pub all: Vec<Kind>,
    /// Where it is with them.
    pub with_them: Vec<Kind>,
    /// Where they wrote it.
    pub by_them: Vec<Kind>,
}

impl Readable {
    pub fn by(reader: Reader) -> Self {
        match reader {
            Reader::Storyteller => Self {
                all: Kind::ALL.to_vec(),
                with_them: Vec::new(),
                by_them: Vec::new(),
            },
            Reader::Spectator => Self {
                all: vec![Kind::Everyone, Kind::Spectators],
                with_them: Vec::new(),
                by_them: Vec::new(),
            },
            Reader::Player => Self {
                all: vec![Kind::Everyone],
                with_them: vec![Kind::Storytellers, Kind::Direct],
                by_them: vec![Kind::Direct],
            },
        }
    }

    /// Whether `who` might read what `from` wrote there.
    pub fn admits(&self, channel: Channel, who: Uuid, from: Uuid) -> bool {
        self.all.contains(&channel.kind)
            || (channel.with == Some(who) && self.with_them.contains(&channel.kind))
            || (from == who && self.by_them.contains(&channel.kind))
    }
}
