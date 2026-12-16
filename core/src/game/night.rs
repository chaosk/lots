//! Phases, and the order of the night.

use super::{Game, Outcome, Phase, Table, WAY_BACK_MS, WayBack};
use crate::command::{Rejection, StepKey, Warning};
use crate::content::Content;
use crate::view::NightLine;

impl Game {
    /// Tonight's steps: the pack's own, and one for each seat or mutator whose
    /// character has one. Empty by day.
    pub(crate) fn night(&self, content: &Content) -> Vec<NightLine> {
        let Phase::Night { number } = self.phase else {
            return Vec::new();
        };
        let steps = if number == 1 {
            &content.first_night
        } else {
            &content.other_night
        };
        let mut lines = Vec::new();
        for step in steps {
            let mut add = |seat: Option<&super::Seat>| {
                let key = StepKey {
                    id: step.id.clone(),
                    seat: seat.map(|seat| seat.id),
                };
                lines.push(NightLine {
                    done: self.ticks.contains(&key),
                    step: key,
                    name: step.name.clone(),
                    reminder: step.reminder.clone(),
                    dead: seat.is_some_and(|seat| seat.dead),
                    unannounced: seat.and_then(|seat| seat.unannounced),
                });
            };
            if !step.character || self.mutators.contains(&step.id) {
                add(None);
            }
            if step.character {
                self.seats
                    .iter()
                    .filter(|seat| seat.character.as_ref() == Some(&step.id))
                    .for_each(|seat| add(Some(seat)));
            }
        }
        lines
    }
}

impl Table<'_, '_> {
    pub(super) fn advance(&mut self) -> Outcome {
        let next = match self.game.phase {
            Phase::Setup => {
                let without = self
                    .game
                    .seats
                    .iter()
                    .filter(|seat| !seat.traveller && seat.character.is_none())
                    .count();
                if without > 0 {
                    self.warnings.push(Warning::SeatsWithoutCharacters {
                        seats: without as u32,
                    });
                }
                Phase::Night { number: 1 }
            }
            Phase::Night { number } => Phase::Day { number },
            Phase::Day { number } => Phase::Night { number: number + 1 },
            Phase::Ended => return Err(Rejection::GameEnded),
        };
        let game = &mut self.game;
        game.way_back = Some(WayBack {
            until: self.given.now + WAY_BACK_MS,
            phase: game.phase,
            since: game.since,
            ticks: std::mem::take(&mut game.ticks),
            nominations: game.nominations.clone(),
        });
        game.phase = next;
        game.since = Some(self.given.now);
        Ok(())
    }

    pub(super) fn go_back(&mut self) -> Outcome {
        let back = self.game.way_back.take();
        let back = back
            .filter(|back| self.given.now <= back.until)
            .ok_or(Rejection::TooLateToGoBack)?;
        let game = &mut self.game;
        game.phase = back.phase;
        game.since = back.since;
        game.ticks = back.ticks;
        game.nominations = back.nominations;
        Ok(())
    }

    pub(super) fn tick(&mut self, step: &StepKey, done: bool) -> Outcome {
        if !matches!(self.game.phase, Phase::Night { .. }) {
            return Err(Rejection::OnlyAtNight);
        }
        let lines = self.game.night(self.content);
        if !lines.iter().any(|line| line.step == *step) {
            return Err(Rejection::NoSuchStep);
        }
        self.game.ticks.retain(|tick| tick != step);
        if done {
            self.game.ticks.push(step.clone());
        }
        Ok(())
    }
}
