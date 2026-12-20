//! Phases: from setting up to nights and days, and the way back.

use super::{Before, Outcome, Phase, Table, WAY_BACK_MS, WayBack};
use crate::command::Rejection;

impl Table<'_, '_> {
    pub(super) fn advance(&mut self) -> Outcome {
        let next = match self.game.phase {
            // Nothing begins until characters are assigned. Games saved before this
            // was kept only show that by having some.
            Phase::Setup if self.game.before != Before::Prepared && !self.has_characters() => {
                self.game.before = match self.game.before {
                    Before::Night => Before::Day,
                    _ => Before::Night,
                };
                self.game.hands.clear();
                return Ok(());
            }
            Phase::Setup => {
                let seats = self.game.seats.iter();
                let without = seats.filter(|seat| seat.character.is_none()).count();
                if without > 0 {
                    let seats = without as u32;
                    return Err(Rejection::SeatsWithoutCharacters { seats });
                }
                Phase::Night { number: 1 }
            }
            Phase::Night { number } => Phase::Day { number },
            Phase::Day { number } => Phase::Night { number: number + 1 },
            Phase::Ended => return Err(Rejection::GameEnded),
        };
        let game = &mut self.game;
        game.end_pointing(self.given.now);
        game.way_back = Some(WayBack {
            until: self.given.now + WAY_BACK_MS,
            phase: game.phase,
            since: game.since,
            nominations: game.nominations.clone(),
            marked: game.marked.take(),
        });
        game.hands.clear();
        game.phase = next;
        game.since = Some(self.given.now);
        Ok(())
    }

    fn has_characters(&self) -> bool {
        let mut players = self.game.seats.iter().filter(|seat| !seat.traveller);
        players.any(|seat| seat.character.is_some())
    }

    pub(super) fn go_back(&mut self) -> Outcome {
        let back = self.game.way_back.take();
        let back = back
            .filter(|back| self.given.now <= back.until)
            .ok_or(Rejection::TooLateToGoBack)?;
        let game = &mut self.game;
        game.phase = back.phase;
        game.since = back.since;
        game.nominations = back.nominations;
        game.marked = back.marked;
        game.hands.clear();
        Ok(())
    }
}
