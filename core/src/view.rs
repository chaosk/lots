//! What one person may see. The server builds this for each of them and sends
//! nothing else.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::StepKey;
use crate::content::{Content, Side};
use crate::game::{Change, Game, Nomination, Phase, Seat, Timer};
use crate::part::Part;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "part", rename_all = "camelCase")]
pub enum View {
    Storyteller(Box<Board>),
}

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

impl Game {
    /// What `who` may see. Nothing, if they have no part in this game.
    pub fn view(&self, content: &Content, who: Uuid) -> Option<View> {
        match self.part_of(who)? {
            Part::Storyteller => Some(View::Storyteller(Box::new(self.board(content)))),
        }
    }

    fn board(&self, content: &Content) -> Board {
        let players = self.players();
        let size = content.size(players);
        Board {
            phase: self.phase,
            since: self.since,
            seats: self.seats.clone(),
            gone: self.gone.clone(),
            mutators: self.mutators.clone(),
            chosen: self.chosen.clone(),
            may_assign: self.may_assign(content),
            assigned: self.assigned.clone(),
            players,
            size: size.map(|size| size.name.clone()),
            usual: content.setup.get(&players).cloned(),
            bluffs: self.bluffs.clone(),
            bluffs_wanted: size.map_or(0, |size| size.bluffs),
            night: self.night(content),
            votes: self.nominations.clone(),
            timer: self.timer,
            reveal: self.reveal.as_ref().map(|reveal| RevealView {
                winner: reveal.winner_shown.then_some(reveal.winner),
                seats: reveal.seats.clone(),
            }),
            way_back: self.way_back.as_ref().map(|back| BackTo {
                phase: back.phase,
                until: back.until,
            }),
        }
    }
}
