//! Pointing votes (007): those taking part point at a player at the same time,
//! and a countdown fixes the result. Nobody else hears of it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Game, Outcome, Phase, Table};
use crate::command::Rejection;
use crate::content::Trait;

/// How long the 3-2-1 countdown takes.
pub const POINTING_COUNTDOWN_MS: i64 = 3_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PointingVote {
    pub id: Uuid,
    /// Whose trait started it.
    pub character: String,
    /// The character type taking part. Without one, every player does, and everyone
    /// sees it.
    pub character_type: Option<String>,
    /// When it started, for the history.
    pub phase: Phase,
    /// Seats, fixed as it starts.
    pub taking_part: Vec<Uuid>,
    /// From seat to seat. Missing means not pointing.
    pub arrows: BTreeMap<Uuid, Uuid>,
    /// When the countdown ends. After it, arrows can't change.
    pub frozen_at: Option<i64>,
}

impl PointingVote {
    pub fn frozen(&self, now: i64) -> bool {
        self.frozen_at.is_some_and(|at| now >= at)
    }

    /// Whether whoever sits in this seat, or nobody's seat, receives it.
    pub fn seen_from(&self, seat: Option<Uuid>) -> bool {
        self.character_type.is_none() || seat.is_some_and(|seat| self.taking_part.contains(&seat))
    }

    /// The seats with the most arrows, and how many that is. Nobody, without any.
    pub fn most(&self) -> (Vec<Uuid>, usize) {
        let mut counts: BTreeMap<Uuid, usize> = BTreeMap::new();
        for at in self.arrows.values() {
            *counts.entry(*at).or_default() += 1;
        }
        let most = counts.values().copied().max().unwrap_or(0);
        let seats = counts.into_iter().filter(|(_, count)| *count == most);
        (seats.map(|(seat, _)| seat).collect(), most)
    }

    /// A seat has left: its arrow goes, and the arrows at it.
    pub(super) fn forget(&mut self, seat: Uuid) {
        self.taking_part.retain(|one| *one != seat);
        self.arrows.retain(|from, at| *from != seat && *at != seat);
    }
}

impl Game {
    /// A player's arrow, set, changed, or taken back.
    pub(crate) fn point(&self, seat: Uuid, at: Option<Uuid>, now: i64) -> Result<Self, Rejection> {
        if at.is_some_and(|at| self.seat(at).is_none()) {
            return Err(Rejection::NoSuchSeat);
        }
        let mut game = self.clone();
        // Those outside a character type's pointing hear what they would with none, or the
        // answer would tell them it runs.
        let pointing = (game.pointing.as_mut())
            .filter(|pointing| pointing.taking_part.contains(&seat))
            .ok_or(Rejection::NoPointing)?;
        if pointing.frozen(now) {
            return Err(Rejection::PointingFrozen);
        }
        match at {
            Some(at) => pointing.arrows.insert(seat, at),
            None => pointing.arrows.remove(&seat),
        };
        Ok(game)
    }

    /// Puts the pointing vote away. A fixed result stays in the history.
    pub(super) fn end_pointing(&mut self, now: i64) {
        if let Some(pointing) = self.pointing.take()
            && pointing.frozen(now)
        {
            self.pointed.push(pointing);
        }
    }
}

impl Table<'_, '_> {
    pub(super) fn start_pointing(&mut self, character: &str) -> Outcome {
        let found = self.content.character(character);
        let found = found.ok_or(Rejection::NoSuchCharacter)?;
        let pointing = found.traits.iter().find_map(|one| match one {
            Trait::Pointing {
                time,
                character_type,
            } => Some((*time, character_type.clone())),
            _ => None,
        });
        let (time, character_type) = pointing.ok_or(Rejection::NoSuchTrait)?;
        if !self.game.in_play(character) {
            return Err(Rejection::NotInPlay);
        }
        if !time.allows(self.game.time()) {
            return Err(Rejection::NotNow);
        }
        if self.game.open_vote().is_some() {
            return Err(Rejection::NominationOpen);
        }
        if self.game.pointing.is_some() {
            return Err(Rejection::PointingOpen);
        }
        let seats = self.game.seats.iter();
        let taking_part = seats.filter(|seat| match &character_type {
            Some(character_type) => {
                seat.counted_type(self.content).as_ref() == Some(character_type)
            }
            None => true,
        });
        let taking_part = taking_part.map(|seat| seat.id).collect();
        self.game.pointing = Some(PointingVote {
            id: self.new_id(),
            character: character.into(),
            character_type,
            phase: self.game.phase,
            taking_part,
            arrows: BTreeMap::new(),
            frozen_at: None,
        });
        Ok(())
    }

    pub(super) fn freeze_pointing(&mut self) -> Outcome {
        let now = self.given.now;
        let pointing = self.game.pointing.as_mut().ok_or(Rejection::NoPointing)?;
        if pointing.frozen_at.is_some() {
            return Err(Rejection::PointingFrozen);
        }
        pointing.frozen_at = Some(now + POINTING_COUNTDOWN_MS);
        Ok(())
    }

    pub(super) fn stop_pointing(&mut self) -> Outcome {
        if self.game.pointing.is_none() {
            return Err(Rejection::NoPointing);
        }
        self.game.end_pointing(self.given.now);
        Ok(())
    }
}
