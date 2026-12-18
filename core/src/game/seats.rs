//! Life, death and markers.

use uuid::Uuid;

use super::{Change, Marker, Outcome, Phase, Seat, Table};
use crate::command::{Rejection, Says};
use crate::content::Content;

pub const MOST_MARKERS: usize = 30;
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
        self.markers.retain(|marker| !marker.cause);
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

    pub(super) fn add_marker(&mut self, seat: Uuid, says: &Says, cause: bool) -> Outcome {
        let says = says.checked(self.content)?;
        let marker = Marker {
            id: self.new_id(),
            says,
            turned: false,
            cause,
        };
        let seat = self.seat(seat)?;
        if seat.markers.len() >= MOST_MARKERS {
            return Err(Rejection::TooManyMarkers);
        }
        seat.markers.push(marker);
        Ok(())
    }

    pub(super) fn marker(&mut self, id: Uuid) -> Result<&mut Marker, Rejection> {
        let seats = self.game.seats.iter_mut();
        seats
            .flat_map(|seat| &mut seat.markers)
            .find(|marker| marker.id == id)
            .ok_or(Rejection::NoSuchMarker)
    }

    pub(super) fn remove_marker(&mut self, id: Uuid) -> Outcome {
        self.marker(id)?;
        for seat in &mut self.game.seats {
            seat.markers.retain(|marker| marker.id != id);
        }
        Ok(())
    }
}
