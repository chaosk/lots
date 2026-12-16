//! The final reveal.

use uuid::Uuid;

use super::{Outcome, Phase, Reveal, Table};
use crate::command::Rejection;
use crate::content::Side;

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
