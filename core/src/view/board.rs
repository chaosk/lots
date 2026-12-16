//! Everything on the storytellers' board, and what they need to run the session.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::StepKey;
use crate::content::{Content, Side};
use crate::game::{Change, Nomination, Phase, Seat, Timer};
use crate::part::Part;
use crate::session::{Access, Around, Session};

use super::Sitter;

/// The storyteller's board.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub phase: Phase,
    /// When this night or day began.
    pub since: Option<i64>,
    pub seats: Vec<Seat>,
    pub gone: BTreeMap<Uuid, String>,
    pub mutators: Vec<String>,
    pub chosen: Vec<String>,
    /// Whether a mutator in play lets the storyteller assign characters.
    pub may_assign: bool,
    pub assigned: BTreeMap<Uuid, String>,
    /// Seats that need a character: everyone but travellers.
    pub players: u32,
    /// The pack's name for a game of this size.
    pub size: Option<String>,
    /// The pack's usual number of characters per team.
    pub usual: Option<BTreeMap<String, u32>>,
    pub bluffs: Vec<String>,
    pub bluffs_wanted: u32,
    /// Tonight's order. Empty by day.
    pub night: Vec<NightLine>,
    pub votes: Vec<Nomination>,
    pub timer: Timer,
    pub reveal: Option<RevealView>,
    pub way_back: Option<BackTo>,
    /// Which game of this session it is, from 1.
    pub number: u32,
    /// Whether the characters now assigned have been sent out.
    pub sent: bool,
    /// Seats that someone sits in.
    pub sitters: BTreeMap<Uuid, Sitter>,
    pub spectators: u32,
    pub ends_at: Option<i64>,
    /// For those who can change things. Without it, the board is only to look at.
    pub managing: Option<Managing>,
    /// Asked to become a storyteller, while only looking.
    pub invited: bool,
}

/// What storytellers know about the session and the people in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Managing {
    /// Everyone, storytellers first, then players around the circle.
    pub people: Vec<PersonHere>,
    /// Who can't come back, with their names.
    pub removed: BTreeMap<Uuid, String>,
    pub locked: bool,
    /// Whether this storyteller owns the session.
    pub owner: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonHere {
    pub id: Uuid,
    pub name: String,
    pub part: Part,
    /// Since when they haven't been connected.
    pub away: Option<i64>,
    pub invited: bool,
    pub board: Option<Access>,
    /// Whether this is the one looking.
    pub you: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightLine {
    pub step: StepKey,
    pub name: String,
    pub reminder: Option<String>,
    pub done: bool,
    /// Its player is dead, as everyone knows.
    pub dead: bool,
    pub unannounced: Option<Change>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevealView {
    /// Hidden even here until it is shown, as others may see this screen.
    pub winner: Option<Side>,
    pub seats: Vec<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackTo {
    pub phase: Phase,
    pub until: i64,
}

impl Session {
    pub(super) fn board(
        &self,
        content: &Content,
        around: &Around,
        managing: Option<Managing>,
    ) -> Board {
        let game = &self.game;
        let players = game.players();
        let size = content.size(players);
        let sitters = game.seats.iter().filter_map(|seat| {
            let sitter = self.sitter_of(seat.id, around);
            (sitter != Sitter::Nobody).then_some((seat.id, sitter))
        });
        Board {
            phase: game.phase,
            since: game.since,
            seats: game.seats.clone(),
            gone: game.gone.clone(),
            mutators: game.mutators.clone(),
            chosen: game.chosen.clone(),
            may_assign: game.may_assign(content),
            assigned: game.assigned.clone(),
            players,
            size: size.map(|size| size.name.clone()),
            usual: content.setup.get(&players).cloned(),
            bluffs: game.bluffs.clone(),
            bluffs_wanted: size.map_or(0, |size| size.bluffs),
            night: game.night(content),
            votes: game.nominations.clone(),
            timer: game.timer,
            reveal: game.reveal.as_ref().map(|reveal| RevealView {
                winner: reveal.winner_shown.then_some(reveal.winner),
                seats: reveal.seats.clone(),
            }),
            way_back: game.way_back.as_ref().map(|back| BackTo {
                phase: back.phase,
                until: back.until,
            }),
            number: self.number,
            sent: self.sent,
            sitters: sitters.collect(),
            spectators: self.spectators(around),
            ends_at: around.ends_at,
            managing,
            invited: false,
        }
    }

    pub(super) fn managing(&self, who: Uuid, around: &Around) -> Managing {
        let name = |id: &Uuid| around.names.get(id).cloned().unwrap_or_default();
        let place = |part| match part {
            Part::Storyteller => (0, 0),
            Part::Player { seat } => {
                let place = self.game.seats.iter().position(|one| one.id == seat);
                (1, place.unwrap_or_default())
            }
            Part::Spectator => (2, 0),
        };
        let mut people: Vec<_> = self
            .people
            .iter()
            .map(|(id, person)| PersonHere {
                id: *id,
                name: name(id),
                part: person.part,
                away: around.away.get(id).copied(),
                invited: self.invited.contains(id),
                board: self.board_access.get(id).copied(),
                you: *id == who,
            })
            .collect();
        people.sort_by_cached_key(|person| (place(person.part), person.name.to_lowercase()));
        Managing {
            people,
            removed: self
                .removed
                .iter()
                // Not those whose accounts are gone.
                .filter_map(|id| Some((*id, around.names.get(id)?.clone())))
                .collect(),
            locked: self.locked,
            owner: self.owner == who,
        }
    }
}
