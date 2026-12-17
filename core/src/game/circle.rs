//! Who sits where.

use uuid::Uuid;

use super::{Before, MOST_SEATS, Outcome, Phase, Seat, Table};
use crate::command::{Rejection, Warning};

const NAME_LONGEST: usize = 40;

fn clean_name(name: &str) -> Result<String, Rejection> {
    let name = name.trim();
    let good = (1..=NAME_LONGEST).contains(&name.chars().count());
    if good && !name.chars().any(char::is_control) {
        Ok(name.into())
    } else {
        Err(Rejection::BadName)
    }
}

/// What a seat is called until it has someone's name.
fn numbered(number: usize) -> String {
    format!("Seat {number}")
}

/// The number in such a name.
fn number(name: &str) -> Option<usize> {
    (1..=MOST_SEATS + 1).find(|number| name == numbered(*number))
}

impl Seat {
    /// Whether it has someone's name, and not only a number.
    pub fn is_named(&self) -> bool {
        number(&self.name).is_none()
    }
}

impl Table<'_, '_> {
    pub(super) fn add_seat(&mut self, name: &str, to: Option<usize>) -> Outcome {
        let name = clean_name(name)?;
        if self.game.seats.len() >= MOST_SEATS {
            return Err(Rejection::CircleFull);
        }
        let id = self.new_id();
        let seats = &mut self.game.seats;
        let at = to.unwrap_or(seats.len()).min(seats.len());
        seats.insert(at, Seat::new(id, name));
        Ok(())
    }

    pub(super) fn add_empty_seat(&mut self) -> Outcome {
        let taken = |name: &String| self.game.seats.iter().any(|seat| seat.name == *name);
        let name = (1..=MOST_SEATS + 1).map(numbered).find(|name| !taken(name));
        self.add_seat(&name.unwrap_or_default(), None)
    }

    fn place(&self, seat: Uuid) -> Result<usize, Rejection> {
        self.game
            .seats
            .iter()
            .position(|one| one.id == seat)
            .ok_or(Rejection::NoSuchSeat)
    }

    pub(super) fn remove_seat(&mut self, seat: Uuid) -> Outcome {
        let at = self.place(seat)?;
        let seat = self.game.seats.remove(at);
        let number = number(&seat.name).unwrap_or(at + 1);
        self.forget(seat);
        self.close_gap(number);
        Ok(())
    }

    /// Numbers the seats without a name on from one that is gone, unless another
    /// one has its number.
    fn close_gap(&mut self, gone: usize) {
        let seats = &mut self.game.seats;
        if seats.iter().any(|seat| number(&seat.name) == Some(gone)) {
            return;
        }
        for seat in seats {
            if let Some(number) = number(&seat.name).filter(|number| *number > gone) {
                seat.name = numbered(number - 1);
            }
        }
    }

    /// Lets go of a seat that has left, and keeps its name for the history.
    fn forget(&mut self, seat: Seat) {
        self.game.assigned.remove(&seat.id);
        self.game.hands.retain(|hand| *hand != seat.id);
        self.game.marked = self.game.marked.filter(|marked| *marked != seat.id);
        if self.game.phase != Phase::Setup {
            self.game.gone.insert(seat.id, seat.name);
        }
    }

    pub(super) fn rename_seat(&mut self, seat: Uuid, name: &str) -> Outcome {
        let name = clean_name(name)?;
        self.seat(seat)?.name = name;
        Ok(())
    }

    pub(super) fn move_seat(&mut self, seat: Uuid, to: usize) -> Outcome {
        let from = self.place(seat)?;
        let seats = &mut self.game.seats;
        let seat = seats.remove(from);
        seats.insert(to.min(seats.len()), seat);
        Ok(())
    }

    pub(super) fn swap_seats(&mut self, seats: [Uuid; 2]) -> Outcome {
        let (a, b) = (self.place(seats[0])?, self.place(seats[1])?);
        self.game.seats.swap(a, b);
        Ok(())
    }

    /// Seats with only a number stay where they are.
    pub(super) fn shuffle_seats(&mut self) -> Outcome {
        if self.game.phase != Phase::Setup {
            self.warnings.push(Warning::ShufflesGame);
        }
        let seats = &self.game.seats;
        let places: Vec<_> = (0..seats.len())
            .filter(|place| seats[*place].is_named())
            .collect();
        let mut named: Vec<_> = places.iter().map(|place| seats[*place].clone()).collect();
        self.shuffle(&mut named);
        for (place, seat) in places.into_iter().zip(named) {
            self.game.seats[place] = seat;
        }
        Ok(())
    }

    pub(super) fn clear_seats(&mut self) -> Outcome {
        if !self.game.seats.is_empty() {
            self.warnings.push(Warning::ClearsSeats);
        }
        for seat in std::mem::take(&mut self.game.seats) {
            self.forget(seat);
        }
        if self.game.before == Before::Prepared {
            self.game.before = Before::Day;
        }
        Ok(())
    }
}
