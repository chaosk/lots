//! What everyone in a session may know. Each field is chosen on purpose: leaving
//! something out is safe, and adding something shows it to every player.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::content::{Content, Side};
use crate::game::{Nomination, Phase, Timer};
use crate::part::Part;
use crate::session::{Around, Session};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Public {
    /// Which game of this session it is, from 1.
    pub number: u32,
    pub phase: Phase,
    /// When this night or day began.
    pub since: Option<i64>,
    pub seats: Vec<PublicSeat>,
    /// Names of seats that have left, for the history.
    pub gone: BTreeMap<Uuid, String>,
    pub mutators: Vec<String>,
    /// Everyone but travellers.
    pub players: u32,
    pub size: Option<String>,
    pub usual: Option<BTreeMap<String, u32>>,
    pub bluffs_wanted: u32,
    pub votes: Vec<Nomination>,
    pub timer: Timer,
    /// Once the final reveal has begun.
    pub reveal: Option<PublicReveal>,
    pub spectators: u32,
    /// When the session will be deleted, while no storyteller is connected.
    pub ends_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSeat {
    pub id: Uuid,
    pub name: String,
    pub traveller: bool,
    /// Only a traveller's, or one shown in the final reveal.
    pub character: Option<String>,
    /// Only one shown in the final reveal.
    pub alignment: Option<Side>,
    pub dead: bool,
    pub final_vote_spent: bool,
    pub sitter: Sitter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Sitter {
    Nobody,
    Here,
    Away { since: i64 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicReveal {
    /// Once it is shown.
    pub winner: Option<Side>,
    pub seats: Vec<Uuid>,
}

impl Session {
    pub(super) fn public(&self, content: &Content, around: &Around) -> Public {
        let game = &self.game;
        let players = game.players();
        let size = content.size(players);
        let shown = |seat: &Uuid| {
            let reveal = game.reveal.as_ref();
            reveal.is_some_and(|reveal| reveal.seats.contains(seat))
        };
        let seats = game.seats.iter().map(|seat| {
            let shown = shown(&seat.id);
            let open = seat.traveller || shown;
            PublicSeat {
                id: seat.id,
                name: seat.name.clone(),
                traveller: seat.traveller,
                character: seat.character.clone().filter(|_| open),
                alignment: seat.alignment.filter(|_| shown),
                dead: seat.dead,
                final_vote_spent: seat.final_vote_spent,
                sitter: self.sitter_of(seat.id, around),
            }
        });
        Public {
            number: self.number,
            phase: game.phase,
            since: game.since,
            seats: seats.collect(),
            gone: game.gone.clone(),
            mutators: game.mutators.clone(),
            players,
            size: size.map(|size| size.name.clone()),
            usual: content.setup.get(&players).cloned(),
            bluffs_wanted: size.map_or(0, |size| size.bluffs),
            votes: game.nominations.clone(),
            timer: game.timer,
            reveal: game.reveal.as_ref().map(|reveal| PublicReveal {
                winner: reveal.winner_shown.then_some(reveal.winner),
                seats: reveal.seats.clone(),
            }),
            spectators: self.spectators(around),
            ends_at: around.ends_at,
        }
    }

    pub(super) fn sitter_of(&self, seat: Uuid, around: &Around) -> Sitter {
        match self.sitter(seat) {
            None => Sitter::Nobody,
            Some(person) => match around.away.get(&person) {
                None => Sitter::Here,
                Some(since) => Sitter::Away { since: *since },
            },
        }
    }

    /// How many are watching now.
    pub(super) fn spectators(&self, around: &Around) -> u32 {
        let watching = self
            .people
            .iter()
            .filter(|(id, person)| person.part == Part::Spectator && !around.away.contains_key(id));
        watching.count() as u32
    }
}
