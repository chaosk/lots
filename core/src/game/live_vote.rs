//! Votes in which a pointer goes around the circle, and each player's choice
//! counts as it is when the pointer leaves them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::traits::counts;
use super::{Game, Nomination, Outcome, Phase, Table, VoteState};
use crate::command::{Rejection, Sign};
use crate::content::{Content, DeadVotes, Trait};

const COUNTDOWN_MS: i64 = 3_000;
/// How long the pointer can rest on each player.
pub const PACE_MS: std::ops::RangeInclusive<u32> = 500..=3_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pointer {
    /// Clockwise from the player after the nominee, who comes last.
    pub order: Vec<Uuid>,
    /// None, or how long everyone can get ready.
    pub countdown_ms: i64,
    pub per_seat_ms: i64,
    pub run: Run,
    /// How many seats in the order can no longer change their choice.
    pub locked: usize,
    /// Which characters' tokens change what a vote counts for, from when it
    /// started, so that each vote is weighed as the pointer leaves it.
    #[serde(default, flatten)]
    pub counts: Counts,
}

/// Which characters' face-up tokens change what a hand counts for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    /// What each multiplies a vote by.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub multipliers: BTreeMap<String, i32>,
    /// Those that let a dead player's extra hands count.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_hands: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Run {
    /// When it would have started, had it never been paused.
    Running {
        since: i64,
    },
    Paused {
        after_ms: i64,
    },
}

impl Pointer {
    /// Time spent running.
    pub fn elapsed(&self, now: i64) -> i64 {
        match self.run {
            Run::Running { since } => (now - since).max(0),
            Run::Paused { after_ms } => after_ms,
        }
    }

    /// When the pointer leaves a place in the order, in time spent running.
    fn leaves(&self, place: usize) -> i64 {
        self.countdown_ms + self.per_seat_ms * (place as i64 + 1)
    }

    pub fn is_locked(&self, seat: Uuid) -> bool {
        self.order[..self.locked].contains(&seat)
    }

    /// Whether it has left everyone.
    pub fn is_done(&self) -> bool {
        self.locked == self.order.len()
    }

    /// Where the pointer is, or nowhere yet during the countdown.
    pub fn place(&self, now: i64) -> Option<usize> {
        let moving = self.elapsed(now) - self.countdown_ms;
        (moving >= 0).then(|| ((moving / self.per_seat_ms) as usize).min(self.order.len() - 1))
    }
}

impl Nomination {
    /// Whether everyone has been asked.
    pub fn is_over(&self) -> bool {
        self.pointer.as_ref().is_some_and(Pointer::is_done)
    }

    /// Votes that can no longer change, and those that still can.
    pub fn counted(&self) -> (i32, i32) {
        let Some(pointer) = &self.pointer else {
            return (self.total(), 0);
        };
        let locked = self.voters.iter().filter(|seat| pointer.is_locked(**seat));
        let locked = self.sum(locked);
        (locked, self.total() - locked)
    }

    /// How many votes there are up to a seat, which then has one.
    pub fn count_at(&self, seat: Uuid) -> Option<i32> {
        let pointer = self.pointer.as_ref()?;
        let place = pointer.order.iter().position(|one| *one == seat)?;
        let passed = pointer.order[..=place].iter();
        let passed = passed.filter(|one| self.voters.contains(one));
        self.voters.contains(&seat).then(|| self.sum(passed))
    }
}

impl Game {
    fn pointing(&self) -> Option<(&Nomination, &Pointer)> {
        let vote = self.open_vote()?;
        Some((vote, vote.pointer.as_ref()?))
    }

    pub(crate) fn due(&self) -> Option<i64> {
        let (_, pointer) = self.pointing()?;
        match pointer.run {
            Run::Running { since } if !pointer.is_done() => {
                Some(since + pointer.leaves(pointer.locked))
            }
            _ => None,
        }
    }

    fn change_open_vote(&mut self, change: impl FnOnce(&mut Nomination)) {
        let mut votes = self.nominations.iter_mut();
        if let Some(vote) = votes.find(|vote| vote.state == VoteState::Open) {
            change(vote);
        }
    }

    /// Locks every choice whose time is up. The vote stays open after the last
    /// one, for the storyteller to decide what follows.
    pub(crate) fn catch_up(&self, now: i64) -> Option<Self> {
        if self.due()? > now {
            return None;
        }
        let mut game = self.clone();
        let seats = self.seats.clone();
        game.change_open_vote(|vote| {
            let Some(pointer) = &vote.pointer else {
                return;
            };
            let elapsed = pointer.elapsed(now);
            let mut locked = pointer.locked;
            let mut weighed = Vec::new();
            while locked < pointer.order.len() && pointer.leaves(locked) <= elapsed {
                let seat = pointer.order[locked];
                let sitting = seats.iter().find(|one| one.id == seat);
                if let Some(sitting) = sitting.filter(|_| vote.voters.contains(&seat)) {
                    let counts = &pointer.counts;
                    weighed.push((seat, vote.weigh(sitting, counts)));
                }
                locked += 1;
            }
            for (seat, weighed) in weighed {
                vote.keep(seat, weighed);
            }
            if let Some(pointer) = &mut vote.pointer {
                pointer.locked = locked;
            }
        });
        Some(game)
    }

    /// Pauses a running pointer where it last reached someone. How long ago it
    /// stopped doesn't matter.
    pub(crate) fn reopen(&self) -> Option<Self> {
        let (_, pointer) = self.pointing()?;
        if pointer.is_done() || matches!(pointer.run, Run::Paused { .. }) {
            return None;
        }
        let after_ms = match pointer.locked {
            0 => 0,
            locked => pointer.leaves(locked - 1),
        };
        let mut game = self.clone();
        game.change_open_vote(|vote| {
            if let Some(pointer) = &mut vote.pointer {
                pointer.run = Run::Paused { after_ms };
            }
        });
        Some(game)
    }

    /// Pauses the pointer, if it runs.
    pub(crate) fn hold(&self, now: i64) -> Option<Self> {
        let caught_up = self.catch_up(now);
        let mut game = caught_up.clone().unwrap_or_else(|| self.clone());
        let runs = game.pointing().is_some_and(|(_, pointer)| {
            !pointer.is_done() && matches!(pointer.run, Run::Running { .. })
        });
        if !runs {
            return caught_up;
        }
        game.change_open_vote(|vote| {
            if let Some(pointer) = &mut vote.pointer {
                let after_ms = pointer.elapsed(now);
                pointer.run = Run::Paused { after_ms };
            }
        });
        Some(game)
    }

    /// A storyteller asks to speak, with their own id among the seats' hands. They
    /// don't vote, so there is nothing to ask during a vote.
    pub(crate) fn raise_teller_hand(
        &self,
        who: Uuid,
        raised: bool,
        sign: Sign,
        now: i64,
    ) -> Result<Self, Rejection> {
        let mut game = self.catch_up(now).unwrap_or_else(|| self.clone());
        if game.phase == Phase::Ended || game.reveal.is_some() {
            return Err(Rejection::GameEnded);
        }
        if game.open_vote().is_some() {
            return Err(Rejection::NotAllowed);
        }
        game.hands.retain(|hand| *hand != who);
        if raised {
            game.hands.push(who);
        }
        game.show_sign(who, raised, sign);
        Ok(game)
    }

    /// A vote while the pointer goes around, and a request for attention otherwise.
    pub(crate) fn raise_hand(
        &self,
        content: &Content,
        seat: Uuid,
        raised: bool,
        hands: Option<u8>,
        sign: Sign,
        now: i64,
    ) -> Result<Self, Rejection> {
        let mut game = self.catch_up(now).unwrap_or_else(|| self.clone());
        // From the nomination on, a hand is a vote. Before that, it asks to speak.
        let Some(vote) = game.open_vote() else {
            if game.phase == Phase::Ended || game.reveal.is_some() {
                return Err(Rejection::GameEnded);
            }
            game.hands.retain(|hand| *hand != seat);
            if raised {
                game.hands.push(seat);
            }
            game.show_sign(seat, raised, sign);
            return Ok(game);
        };
        if vote
            .pointer
            .as_ref()
            .is_some_and(|pointer| pointer.is_locked(seat))
        {
            return Err(Rejection::ChoiceLocked);
        }
        let sitting = game.seat(seat).ok_or(Rejection::NoSuchSeat)?;
        if raised && !vote.may_vote(content, sitting) {
            return Err(match content.votes.dead {
                _ if vote.only_dead => Rejection::OnlyTheDead,
                DeadVotes::Never => Rejection::DeadDontVote,
                DeadVotes::Once | DeadVotes::Always => Rejection::NoVoteLeft,
            });
        }
        game.change_open_vote(|vote| {
            vote.voters.retain(|voter| *voter != seat);
            vote.hands.remove(&seat);
            if raised {
                vote.voters.push(seat);
                if let Some(hands) = hands {
                    vote.hands.insert(seat, hands);
                }
            }
        });
        Ok(game)
    }

    /// A hand shows its sign while it is up, and signs of hands gone go.
    fn show_sign(&mut self, hand: Uuid, raised: bool, sign: Sign) {
        let hands = &self.hands;
        self.signs
            .retain(|one, _| *one != hand && hands.contains(one));
        if raised && !sign.is_hand() {
            self.signs.insert(hand, sign);
        }
    }

    /// What the hands that are up show, where it isn't only a hand.
    pub fn signs_up(&self) -> BTreeMap<Uuid, Sign> {
        let mut signs = self.signs.clone();
        signs.retain(|one, _| self.hands.contains(one));
        signs
    }

    /// Whoever sits here is leaving. What is locked stays.
    pub(crate) fn lower_hand(&mut self, seat: Uuid, now: i64) {
        if let Some(caught_up) = self.catch_up(now) {
            *self = caught_up;
        }
        self.hands.retain(|hand| *hand != seat);
        self.change_open_vote(|vote| {
            let pointer = vote.pointer.as_ref();
            if pointer.is_none_or(|pointer| !pointer.is_locked(seat)) {
                vote.voters.retain(|voter| *voter != seat);
                vote.hands.remove(&seat);
            }
        });
    }
}

impl Table<'_, '_> {
    pub(super) fn start_pointer(
        &mut self,
        nomination: Uuid,
        per_seat_ms: u32,
        countdown: bool,
    ) -> Outcome {
        if !PACE_MS.contains(&per_seat_ms) {
            return Err(Rejection::BadPace);
        }
        let nominee = self.open(nomination)?.nominee;
        let mut order: Vec<Uuid> = self.game.seats.iter().map(|seat| seat.id).collect();
        let place = order.iter().position(|seat| *seat == nominee);
        order.rotate_left(place.ok_or(Rejection::NoSuchSeat)? + 1);
        let since = self.given.now;
        // Hands raised since the nomination stay up, and the pointer counts them.
        // Starting again begins from nothing.
        self.game.hands.clear();
        let counts = counts(self.content);
        let vote = self.open(nomination)?;
        if vote.pointer.is_some() {
            vote.voters.clear();
            vote.hands.clear();
        }
        vote.weights.clear();
        vote.free.clear();
        vote.pointer = Some(Pointer {
            order,
            countdown_ms: if countdown { COUNTDOWN_MS } else { 0 },
            per_seat_ms: per_seat_ms.into(),
            run: Run::Running { since },
            locked: 0,
            counts,
        });
        Ok(())
    }

    /// Only before the pointer starts, so nobody has seen a hand.
    pub(super) fn set_secret(&mut self, nomination: Uuid, secret: bool) -> Outcome {
        let characters = self.content.characters.iter();
        let offered = characters
            .filter(|one| one.on_script)
            .any(|one| one.has(|one| matches!(one, Trait::SecretVotes)));
        if !offered {
            return Err(Rejection::NoSuchTrait);
        }
        let vote = self.open(nomination)?;
        if vote.pointer.is_some() {
            return Err(Rejection::PointerRuns);
        }
        vote.secret = secret;
        Ok(())
    }

    pub(super) fn reset_pointer(&mut self, nomination: Uuid) -> Outcome {
        let vote = self.open(nomination)?;
        if vote.pointer.take().is_none() {
            return Err(Rejection::NoPointer);
        }
        vote.voters.clear();
        vote.hands.clear();
        vote.weights.clear();
        vote.free.clear();
        self.game.hands.clear();
        Ok(())
    }

    fn pointer(&mut self, nomination: Uuid) -> Result<&mut Pointer, Rejection> {
        let vote = self.open(nomination)?;
        let pointer = vote.pointer.as_mut().ok_or(Rejection::NoPointer)?;
        if pointer.is_done() {
            return Err(Rejection::PointerDone);
        }
        Ok(pointer)
    }

    pub(super) fn pause_pointer(&mut self, nomination: Uuid) -> Outcome {
        let now = self.given.now;
        let pointer = self.pointer(nomination)?;
        let after_ms = pointer.elapsed(now);
        pointer.run = Run::Paused { after_ms };
        Ok(())
    }

    pub(super) fn resume_pointer(&mut self, nomination: Uuid) -> Outcome {
        let now = self.given.now;
        let pointer = self.pointer(nomination)?;
        let Run::Paused { after_ms } = pointer.run else {
            return Err(Rejection::PointerRuns);
        };
        pointer.run = Run::Running {
            since: now - after_ms,
        };
        Ok(())
    }
}
