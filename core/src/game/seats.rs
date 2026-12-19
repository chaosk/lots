//! Life, death and reminders.

use uuid::Uuid;

use super::{Change, Outcome, Phase, Reminder, Seat, Table};
use crate::command::{Rejection, Says};
use crate::content::Content;

pub const MOST_REMINDERS: usize = 30;
const TEXT_LONGEST: usize = 100;

impl Says {
    /// The same, tidied, or why it can't be put on a seat.
    pub(crate) fn checked(&self, content: &Content) -> Result<Self, Rejection> {
        match self {
            Self::Character { character, label } => {
                let found = content.character(character);
                let found = found.ok_or(Rejection::NoSuchCharacter)?;
                if !found.labels.contains(label) {
                    return Err(Rejection::NoSuchLabel);
                }
                Ok(self.clone())
            }
            Self::Custom { text } => Ok(Self::Custom {
                text: clean_text(text)?,
            }),
        }
    }

    /// Puts other words in place of someone's own.
    pub(crate) fn rewrite(&mut self, text: &str) -> Result<(), Rejection> {
        match self {
            Self::Character { .. } => Err(Rejection::NotYourWords),
            Self::Custom { text: before } => {
                *before = clean_text(text)?;
                Ok(())
            }
        }
    }
}

fn clean_text(text: &str) -> Result<String, Rejection> {
    let text = text.trim();
    let good = (1..=TEXT_LONGEST).contains(&text.chars().count());
    if good && !text.chars().any(char::is_control) {
        Ok(text.into())
    } else {
        Err(Rejection::BadText)
    }
}

impl Seat {
    /// Nothing is left to announce, so what only said why goes too.
    fn settle(&mut self) -> Option<Change> {
        self.reminders.retain(|reminder| !reminder.cause);
        self.unannounced.take()
    }
}

impl Table<'_, '_> {
    /// At night only the storyteller sees the change. By day everyone does.
    pub(super) fn mark(&mut self, seat: Uuid, change: Change) -> Outcome {
        let at_night = matches!(self.game.phase, Phase::Night { .. });
        let seat = self.seat(seat)?;
        let becomes_dead = change == Change::Death;
        if seat.dead == becomes_dead {
            // Already so, unless the opposite was only marked.
            if seat.settle().is_some() {
                return Ok(());
            }
            return Err(if seat.dead {
                Rejection::AlreadyDead
            } else {
                Rejection::AlreadyLiving
            });
        }
        if at_night {
            seat.unannounced = Some(change);
        } else {
            seat.dead = becomes_dead;
            seat.settle();
            seat.come_back();
        }
        Ok(())
    }

    pub(super) fn announce(&mut self, seat: Uuid) -> Outcome {
        self.game.day()?;
        let seat = self.seat(seat)?;
        let change = seat.settle().ok_or(Rejection::NothingToAnnounce)?;
        seat.dead = change == Change::Death;
        seat.come_back();
        Ok(())
    }

    pub(super) fn unmark(&mut self, seat: Uuid) -> Outcome {
        self.seat(seat)?.settle();
        Ok(())
    }

    pub(super) fn add_reminder(&mut self, seat: Uuid, says: &Says, cause: bool) -> Outcome {
        let says = says.checked(self.content)?;
        let reminder = Reminder {
            id: self.new_id(),
            says,
            turned: false,
            cause,
        };
        let seat = self.seat(seat)?;
        if seat.reminders.len() >= MOST_REMINDERS {
            return Err(Rejection::TooManyReminders);
        }
        seat.reminders.push(reminder);
        Ok(())
    }

    /// A storyteller's own character, which is in play while they hold it.
    pub(super) fn hold(&mut self, teller: Uuid, character: Option<&str>) -> Outcome {
        if character.is_some_and(|id| self.content.character(id).is_none()) {
            return Err(Rejection::NoSuchCharacter);
        }
        let held = self.game.held.entry(teller).or_default();
        held.character = character.map(str::to_string);
        Ok(())
    }

    pub(super) fn add_held_reminder(&mut self, teller: Uuid, says: &Says) -> Outcome {
        let says = says.checked(self.content)?;
        let reminder = Reminder {
            id: self.new_id(),
            says,
            turned: false,
            cause: false,
        };
        let held = self.game.held.entry(teller).or_default();
        if held.reminders.len() >= MOST_REMINDERS {
            return Err(Rejection::TooManyReminders);
        }
        held.reminders.push(reminder);
        Ok(())
    }

    pub(super) fn reminder(&mut self, id: Uuid) -> Result<&mut Reminder, Rejection> {
        let seats = self
            .game
            .seats
            .iter_mut()
            .flat_map(|seat| &mut seat.reminders);
        let held = self
            .game
            .held
            .values_mut()
            .flat_map(|held| &mut held.reminders);
        seats
            .chain(held)
            .find(|reminder| reminder.id == id)
            .ok_or(Rejection::NoSuchReminder)
    }

    pub(super) fn remove_reminder(&mut self, id: Uuid) -> Outcome {
        self.reminder(id)?;
        for seat in &mut self.game.seats {
            seat.reminders.retain(|reminder| reminder.id != id);
        }
        for held in self.game.held.values_mut() {
            held.reminders.retain(|reminder| reminder.id != id);
        }
        Ok(())
    }
}
