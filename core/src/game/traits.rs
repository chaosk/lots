//! What the traits of the characters in a game come to: which are in play,
//! whether a seat's character has its ability, and which character type a seat counts as.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::command::Says;
use crate::content::{Character, Content, NightStep, Time, Trait};

use super::live_vote::Counts;
use super::{Game, Nomination, Outcome, Phase, Reminder, Seat, Table, VoteKind};
use crate::command::Rejection;

impl Game {
    /// Whether this character is dealt to a seat, is a mutator in play, or is held
    /// by a storyteller.
    pub fn in_play(&self, character: &str) -> bool {
        let id = Some(character);
        self.seats
            .iter()
            .any(|seat| seat.character.as_deref() == id)
            || self.mutators.iter().any(|one| one == character)
            || self
                .held
                .values()
                .any(|held| held.character.as_deref() == id)
    }

    /// The characters in play that have a trait like this.
    pub fn in_play_with<'a>(
        &'a self,
        content: &'a Content,
        wanted: impl Fn(&Trait) -> bool + 'a,
    ) -> impl Iterator<Item = &'a Character> + 'a {
        let characters = content.characters.iter();
        characters.filter(move |one| one.has(&wanted) && self.in_play(&one.id))
    }

    /// When it is, for an entry's `time`.
    pub fn time(&self) -> Time {
        match self.phase {
            Phase::Setup => Time::Pregame,
            Phase::Day { .. } => Time::Day,
            Phase::Night { .. } => Time::Night,
            Phase::Ended => Time::Never,
        }
    }
}

impl Table<'_, '_> {
    /// Every dead player has their final vote again, from a character that does
    /// that, in play at its time.
    pub(super) fn give_final_votes_back(&mut self, character: &str) -> Outcome {
        let found = self.content.character(character);
        let found = found.ok_or(Rejection::NoSuchCharacter)?;
        let time = found.traits.iter().find_map(|one| match one {
            Trait::FinalVotesBack { time } => Some(*time),
            _ => None,
        });
        let time = time.ok_or(Rejection::NoSuchTrait)?;
        if !self.game.in_play(character) {
            return Err(Rejection::NotInPlay);
        }
        if !time.allows(self.game.time()) {
            return Err(Rejection::NotNow);
        }
        for seat in self.game.seats.iter_mut().filter(|seat| seat.dead) {
            (seat.final_vote_spent, seat.spent_in_secret) = (false, false);
        }
        Ok(())
    }
}

/// What a reminder token says, whoever's it is.
pub fn text(says: &Says) -> &str {
    match says {
        Says::Character { label, .. } => label,
        Says::Custom { text } => text,
        Says::Pack { reminder } => reminder,
    }
}

/// Whether it is a token of this character, of any text.
pub fn of(says: &Says, character: &str) -> bool {
    matches!(says, Says::Character { character: one, .. } if one == character)
}

/// The seat's tokens of this character that count: those face up.
pub fn face_up<'a>(seat: &'a Seat, character: &'a str) -> impl Iterator<Item = &'a Reminder> {
    let up = seat.reminders.iter().filter(|one| !one.turned);
    up.filter(move |one| of(&one.says, character))
}

/// Which characters' tokens change what a hand counts for.
pub fn counts(content: &Content) -> Counts {
    let characters = content.characters.iter();
    Counts {
        multipliers: characters
            .clone()
            .filter_map(|one| Some((one.id.clone(), one.multiplier()?)))
            .collect(),
        extra_hands: characters
            .filter(|one| one.extra_hands().is_some())
            .map(|one| one.id.clone())
            .collect(),
    }
}

/// What a voter's hand counts for, and whether it keeps their final vote.
#[derive(Clone, Copy)]
pub(super) struct Weighed {
    weight: i32,
    free: bool,
}

impl Nomination {
    /// The hands of a dead player whose notes allow them count only while the
    /// storyteller's token is on their seat too. Then they keep their final vote.
    /// The hands come first, and then any multiplier.
    pub(super) fn weigh(&self, seat: &Seat, counts: &Counts) -> Weighed {
        let raised = self.hands.get(&seat.id).copied();
        let token = counts
            .extra_hands
            .iter()
            .any(|one| face_up(seat, one).next().is_some());
        let extra = raised.filter(|_| token && seat.dead && self.kind == VoteKind::Execution);
        let hands = extra.map_or(1, i32::from);
        Weighed {
            weight: hands.saturating_mul(seat.weight(&counts.multipliers)),
            free: extra.is_some(),
        }
    }

    pub(super) fn keep(&mut self, seat: Uuid, weighed: Weighed) {
        if weighed.weight != 1 {
            self.weights.insert(seat, weighed.weight);
        }
        if weighed.free && !self.free.contains(&seat) {
            self.free.push(seat);
        }
    }

    /// What this seat's vote counts for. Missing means once.
    pub fn weight(&self, seat: Uuid) -> i32 {
        self.weights.get(&seat).copied().unwrap_or(1)
    }

    /// These seats' votes together.
    pub(super) fn sum<'a>(&self, seats: impl Iterator<Item = &'a Uuid>) -> i32 {
        seats.fold(0, |sum, seat| sum.saturating_add(self.weight(*seat)))
    }
}

impl Seat {
    /// What its vote counts for: each face-up token of a character with a
    /// multiplier multiplies it.
    pub fn weight(&self, multipliers: &BTreeMap<String, i32>) -> i32 {
        let up = self.reminders.iter().filter(|one| !one.turned);
        let by = up.filter_map(|one| match &one.says {
            Says::Character { character, .. } => multipliers.get(character),
            Says::Custom { .. } | Says::Pack { .. } => None,
        });
        by.fold(1, |weight, by| weight.saturating_mul(*by))
    }

    /// Whether its character is one with which only the dead vote.
    pub fn holds_dead_only(&self, content: &Content) -> bool {
        let character = self
            .character
            .as_deref()
            .and_then(|id| content.character(id));
        character.is_some_and(|one| one.has(|one| matches!(one, Trait::DeadOnly)))
    }

    /// Whether, while it sits here, only the dead vote in executions.
    pub fn lets_only_the_dead_vote(&self, content: &Content) -> bool {
        !self.dead && self.holds_dead_only(content) && self.has_ability(content)
    }

    /// Whether its character has its ability, as far as traits go: no face-up
    /// token says it hasn't.
    pub fn has_ability(&self, content: &Content) -> bool {
        let up = self.reminders.iter().filter(|one| !one.turned);
        !up.map(|one| text(&one.says))
            .any(|said| content.no_ability.iter().any(|text| text == said))
    }

    /// The character type its player counts as in lists of a character type's players: the one a
    /// face-up token names, or their character's.
    pub fn counted_type(&self, content: &Content) -> Option<String> {
        let up = self.reminders.iter().filter(|one| !one.turned);
        let mut named = up.filter_map(|one| match &one.says {
            Says::Character { character, .. } => content.character(character)?.replace_type(),
            Says::Custom { .. } | Says::Pack { .. } => None,
        });
        if let Some(character_type) = named.next_back() {
            return Some(character_type.clone());
        }
        let character = self.character.as_deref()?;
        Some(content.character(character)?.character_type.clone())
    }
}

impl Nomination {
    /// Whether this seat may raise a hand in it.
    pub fn may_vote(&self, content: &Content, seat: &Seat) -> bool {
        match self.kind {
            VoteKind::Exile => true,
            VoteKind::Execution if self.only_dead => seat.dead || seat.holds_dead_only(content),
            VoteKind::Execution => content.votes.may_vote(seat.dead, seat.final_vote_spent),
        }
    }
}

/// One more step in a night: a character that wakes at another's step too,
/// because its token lies on that seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakenTurn {
    /// Which step of the night it follows: that of the seat's character.
    pub after: usize,
    pub character: String,
    /// The seats with that character, if any.
    pub holders: Vec<Uuid>,
    /// The seat the token lies on.
    pub at: Uuid,
}

/// The extra steps of a night with these steps, in order. A token counts while
/// it is face up, and only at a seat whose character wakes that night. With a
/// condition, only holders with that token of their own count, and without any
/// there is no step.
pub fn turns_taken(content: &Content, seats: &[Seat], steps: &[NightStep]) -> Vec<TakenTurn> {
    let mut turns = Vec::new();
    for seat in seats {
        let Some(own) = seat.character.as_deref() else {
            continue;
        };
        let Some(after) = steps
            .iter()
            .position(|step| step.character && step.id == own)
        else {
            continue;
        };
        for token in seat.reminders.iter().filter(|one| !one.turned) {
            let Says::Character { character, label } = &token.says else {
                continue;
            };
            let Some(found) = content.character(character) else {
                continue;
            };
            for (wanted, when) in found.takes_turn() {
                if wanted != label {
                    continue;
                }
                let holders = seats
                    .iter()
                    .filter(|one| one.character.as_ref() == Some(character))
                    .filter(|one| {
                        when.is_none_or(|when| {
                            face_up(one, character).any(|mine| text(&mine.says) == when)
                        })
                    });
                let holders: Vec<Uuid> = holders.map(|one| one.id).collect();
                if when.is_some() && holders.is_empty() {
                    continue;
                }
                turns.push(TakenTurn {
                    after,
                    character: character.clone(),
                    holders,
                    at: seat.id,
                });
            }
        }
    }
    // Steps in night order, and at one step in the order of the circle.
    turns.sort_by_key(|turn| turn.after);
    turns
}
