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
    /// For a player, another player beside them, and storytellers read along. For
    /// a storyteller, a player, and nobody else reads it.
    Player { person: Uuid },
    /// One storyteller, for a player or another storyteller. Nobody else reads it.
    Teller { person: Uuid },
    /// What two players write to each other, as storytellers read it. Nobody
    /// writes here.
    Between { one: Uuid, other: Uuid },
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

/// The kinds of place that text is written in. What two people write to each
/// other is one conversation, whichever of them writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Players and storytellers, with spectators reading along.
    Everyone,
    /// Spectators and storytellers.
    Spectators,
    /// One player to another, beside them. Storytellers read along.
    Direct,
    /// A storyteller to a player.
    ToPlayer,
    /// A player to a storyteller.
    ToTeller,
    /// One storyteller to another.
    TellerToTeller,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Everyone,
        Self::Spectators,
        Self::Direct,
        Self::ToPlayer,
        Self::ToTeller,
        Self::TellerToTeller,
    ];
    /// Only the two people in them read these.
    pub const PRIVATE: [Self; 3] = [Self::ToPlayer, Self::ToTeller, Self::TellerToTeller];

    /// What it is called where messages are kept.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Spectators => "spectators",
            Self::Direct => "direct",
            Self::ToPlayer => "to_player",
            Self::ToTeller => "to_storyteller",
            Self::TellerToTeller => "between_storytellers",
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
            (_, Reader::Spectator) if to != Talk::Spectators => {
                Err("Only players and storytellers can write here.")
            }
            (Talk::Everyone, _) => channel(Kind::Everyone, None),
            (Talk::Spectators, Reader::Player) => {
                Err("Only spectators and storytellers can write here.")
            }
            (Talk::Spectators, _) => channel(Kind::Spectators, None),
            (Talk::Teller { person }, _) => match session.part_of(person) {
                Some(Part::Storyteller) if person != from => {
                    let kind = match reader {
                        Reader::Storyteller => Kind::TellerToTeller,
                        _ => Kind::ToTeller,
                    };
                    channel(kind, Some(person))
                }
                _ => Err("They aren't a storyteller now."),
            },
            (Talk::Player { person }, Reader::Storyteller) => match session.part_of(person) {
                Some(Part::Player { .. }) => channel(Kind::ToPlayer, Some(person)),
                _ => Err("They aren't playing now."),
            },
            // Only to those beside (feature 006).
            (Talk::Player { person }, _) => {
                if session.neighbours(from).contains(&person) {
                    channel(Kind::Direct, Some(person))
                } else if session.fellows(from).iter().any(|one| one.person == person) {
                    Err(ONLY_BESIDE)
                } else {
                    Err("They aren't playing now.")
                }
            }
            (Talk::Between { .. }, _) => Err("Only the two players can write there."),
        }
    }

    /// Who a direct message between players is for.
    pub fn between_players(self) -> Option<Uuid> {
        self.with.filter(|_| self.kind == Kind::Direct)
    }

    /// How this looks to `who`, if they may read what `from` wrote here.
    pub fn seen_by(self, who: Uuid, reader: Reader, from: Uuid) -> Option<Talk> {
        let with = self.with;
        // Of two people, the one who isn't reading.
        let other = || match (from == who, with == Some(who)) {
            (true, _) => with,
            (false, true) => Some(from),
            (false, false) => None,
        };
        match (self.kind, reader) {
            (Kind::Everyone, _) => Some(Talk::Everyone),
            (Kind::Spectators, Reader::Storyteller | Reader::Spectator) => Some(Talk::Spectators),
            (Kind::Direct, Reader::Player) => Some(Talk::Player { person: other()? }),
            // The same for both directions.
            (Kind::Direct, Reader::Storyteller) => {
                let with = with?;
                let (one, other) = (from.min(with), from.max(with));
                Some(Talk::Between { one, other })
            }
            (Kind::ToPlayer | Kind::ToTeller | Kind::TellerToTeller, Reader::Spectator) => None,
            (kind @ (Kind::ToPlayer | Kind::ToTeller | Kind::TellerToTeller), _) => {
                let person = other()?;
                // What the other one is: the player, or a storyteller.
                let player = match kind {
                    Kind::ToPlayer => Some(person) == with,
                    Kind::ToTeller => person == from,
                    _ => false,
                };
                Some(if player {
                    Talk::Player { person }
                } else {
                    Talk::Teller { person }
                })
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
        let none = Vec::new;
        match reader {
            Reader::Storyteller => Self {
                all: vec![Kind::Everyone, Kind::Spectators, Kind::Direct],
                with_them: Kind::PRIVATE.to_vec(),
                by_them: Kind::PRIVATE.to_vec(),
            },
            Reader::Spectator => Self {
                all: vec![Kind::Everyone, Kind::Spectators],
                with_them: none(),
                by_them: none(),
            },
            Reader::Player => {
                let theirs = [Kind::Direct]
                    .into_iter()
                    .chain(Kind::PRIVATE)
                    .collect::<Vec<_>>();
                Self {
                    all: vec![Kind::Everyone],
                    with_them: theirs.clone(),
                    by_them: theirs,
                }
            }
        }
    }

    /// Whether `who` might read what `from` wrote there.
    pub fn admits(&self, channel: Channel, who: Uuid, from: Uuid) -> bool {
        self.all.contains(&channel.kind)
            || (channel.with == Some(who) && self.with_them.contains(&channel.kind))
            || (from == who && self.by_them.contains(&channel.kind))
    }
}
