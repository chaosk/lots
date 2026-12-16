//! Life, death and markers.

use uuid::Uuid;

use super::{Change, Marker, Outcome, Phase, Table};
use crate::command::{Rejection, Says};
use crate::content::Content;

const MOST_MARKERS: usize = 30;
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
            Self::Custom { text } => {
                let text = text.trim();
                let good = (1..=TEXT_LONGEST).contains(&text.chars().count());
                if !good || text.chars().any(char::is_control) {
                    return Err(Rejection::BadText);
                }
                Ok(Self::Custom { text: text.into() })
            }
        }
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
            if seat.unannounced.take().is_some() {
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
            seat.unannounced = None;
        }
        Ok(())
    }

    pub(super) fn announce(&mut self, seat: Uuid) -> Outcome {
        self.game.day()?;
        let seat = self.seat(seat)?;
        let change = seat
            .unannounced
            .take()
            .ok_or(Rejection::NothingToAnnounce)?;
        seat.dead = change == Change::Death;
        Ok(())
    }

    pub(super) fn add_marker(&mut self, seat: Uuid, says: &Says) -> Outcome {
        let says = says.checked(self.content)?;
        let marker = Marker {
            id: self.new_id(),
            says,
        };
        self.put_marker(seat, marker)
    }

    fn put_marker(&mut self, seat: Uuid, marker: Marker) -> Outcome {
        let seat = self.seat(seat)?;
        if seat.markers.len() >= MOST_MARKERS {
            return Err(Rejection::TooManyMarkers);
        }
        seat.markers.push(marker);
        Ok(())
    }

    pub(super) fn move_marker(&mut self, marker: Uuid, seat: Uuid) -> Outcome {
        self.seat(seat)?;
        let marker = self.take_marker(marker)?;
        self.put_marker(seat, marker)
    }

    pub(super) fn take_marker(&mut self, marker: Uuid) -> Result<Marker, Rejection> {
        for seat in &mut self.game.seats {
            if let Some(at) = seat.markers.iter().position(|one| one.id == marker) {
                return Ok(seat.markers.remove(at));
            }
        }
        Err(Rejection::NoSuchMarker)
    }
}
