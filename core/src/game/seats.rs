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
            Self::Pack { reminder } => {
                let known = content.reminders.iter().any(|one| one.text == *reminder);
                known.then(|| self.clone()).ok_or(Rejection::NoSuchLabel)
            }
        }
    }

    /// Puts other words in place of someone's own.
    pub(crate) fn rewrite(&mut self, text: &str) -> Result<(), Rejection> {
        match self {
            Self::Character { .. } | Self::Pack { .. } => Err(Rejection::NotYourWords),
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

    /// Dies or comes back now, as by day.
    pub(super) fn change_now(&mut self, change: Change) {
        self.dead = change == Change::Death;
        self.settle();
        self.come_back();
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
            seat.change_now(change);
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

    pub(super) fn add_reminder(
        &mut self,
        seat: Uuid,
        says: &Says,
        cause: bool,
        duplicates: bool,
    ) -> Outcome {
        let says = says.checked(self.content)?;
        if self.seat(seat)?.reminders.len() >= MOST_REMINDERS {
            return Err(Rejection::TooManyReminders);
        }
        let reminder = Reminder {
            id: self.new_id(),
            placed: self.make_room(&says, duplicates),
            says,
            turned: false,
            cause,
        };
        self.seat(seat)?.reminders.push(reminder);
        Ok(())
    }

    /// See [`make_room`].
    fn make_room(&mut self, says: &Says, duplicates: bool) -> u64 {
        let game = &mut self.game;
        let seats = game.seats.iter_mut().map(|seat| &mut seat.reminders);
        let held = game.held.values_mut().map(|held| &mut held.reminders);
        make_room(self.content, seats.chain(held).collect(), says, duplicates)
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

    pub(super) fn add_held_reminder(
        &mut self,
        teller: Uuid,
        says: &Says,
        duplicates: bool,
    ) -> Outcome {
        let says = says.checked(self.content)?;
        let held = self.game.held.get(&teller);
        if held.is_some_and(|held| held.reminders.len() >= MOST_REMINDERS) {
            return Err(Rejection::TooManyReminders);
        }
        let reminder = Reminder {
            id: self.new_id(),
            placed: self.make_room(&says, duplicates),
            says,
            turned: false,
            cause: false,
        };
        let held = self.game.held.entry(teller).or_default();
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

/// Makes room among these tokens for one more that says this: unless duplicates
/// are wanted, those of a character placed first go while as many as the pack
/// lists are out. Gives the new one its place in the order.
pub fn make_room(
    content: &Content,
    mut places: Vec<&mut Vec<Reminder>>,
    says: &Says,
    duplicates: bool,
) -> u64 {
    let all = places.iter().flat_map(|reminders| reminders.iter());
    let placed = all.clone().map(|one| one.placed).max().unwrap_or(0) + 1;
    let Says::Character { character, label } = says else {
        return placed;
    };
    if duplicates {
        return placed;
    }
    let copies = content.character(character);
    let copies = copies.map_or(1, |found| found.copies_of(label));
    let mut same: Vec<(u64, Uuid)> = all
        .filter(|one| one.says == *says)
        .map(|one| (one.placed, one.id))
        .collect();
    same.sort_unstable();
    let extra = (same.len() + 1).saturating_sub(copies);
    let going: Vec<Uuid> = same.into_iter().take(extra).map(|(_, id)| id).collect();
    for reminders in &mut places {
        reminders.retain(|one| !going.contains(&one.id));
    }
    placed
}
