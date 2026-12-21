//! The final reveal.

use uuid::Uuid;

use super::{Outcome, Phase, Reveal, Seat, Table};
use crate::command::{Rejection, Says};
use crate::content::{Content, Side};

impl Seat {
    /// As the final reveal shows it. A reminder can say that this player really is
    /// another character than the one they played as, which is then the second.
    pub fn truth(&self, content: &Content) -> (Self, Option<String>) {
        let same = (self.clone(), None);
        // One that is upside down doesn't count, and the newest goes first.
        let reminders = self
            .reminders
            .iter()
            .rev()
            .filter(|reminder| !reminder.turned);
        let real = reminders.filter_map(|reminder| match &reminder.says {
            Says::Character { character, label } => content
                .character(character)
                .filter(|found| found.replaces_with() == Some(label)),
            Says::Custom { .. } | Says::Pack { .. } => None,
        });
        let Some(real) = real.into_iter().next() else {
            return same;
        };
        let Some(played) = self.character.clone().filter(|one| *one != real.id) else {
            return same;
        };
        let mut seat = self.clone();
        // Unless a storyteller changed their side, it goes with the character.
        if seat.alignment == content.side_of(&played) {
            seat.alignment = content.side_of(&real.id);
        }
        seat.character = Some(real.id.clone());
        (seat, Some(played))
    }
}

impl Table<'_, '_> {
    pub(super) fn revealing(&mut self) -> Result<&mut Reveal, Rejection> {
        self.game.reveal.as_mut().ok_or(Rejection::NoReveal)
    }

    pub(super) fn start_reveal(&mut self, winner: Side) -> Outcome {
        if self.game.reveal.is_some() {
            return Err(Rejection::RevealOpen);
        }
        self.game.reveal = Some(Reveal {
            winner,
            winner_shown: false,
            seats: Vec::new(),
        });
        Ok(())
    }

    pub(super) fn reveal_seat(&mut self, seat: Uuid) -> Outcome {
        self.seat(seat)?;
        let reveal = self.revealing()?;
        if !reveal.seats.contains(&seat) {
            reveal.seats.push(seat);
        }
        Ok(())
    }

    /// Shows whatever is left, and ends the game.
    pub(super) fn finish_reveal(&mut self) -> Outcome {
        let seats: Vec<Uuid> = self.game.seats.iter().map(|seat| seat.id).collect();
        for seat in seats {
            self.reveal_seat(seat)?;
        }
        self.revealing()?.winner_shown = true;
        self.game.phase = Phase::Ended;
        self.game.since = None;
        self.game.way_back = None;
        Ok(())
    }
}
