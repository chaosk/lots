//! Players' own screens. A screen says what its player was sent or believes.
//! Nothing here is ever copied from the board, except by sending characters.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Outcome, Session};
use crate::command::{Command, Rejection, Says};
use crate::content::{Content, Side, TeamKind};
use crate::game::{Game, Given};
use crate::part::Part;

const MOST_NOTES: usize = 20;

/// Belongs to one person in one seat, and only they see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub person: Uuid,
    pub seat: Uuid,
    pub character: Option<String>,
    pub alignment: Option<Side>,
    /// What they think of each seat.
    pub suspicions: BTreeMap<Uuid, Suspicion>,
    pub bluffs: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suspicion {
    pub character: Option<String>,
    pub alignment: Option<Side>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: Uuid,
    pub says: Says,
}

impl Screen {
    pub(super) fn blank(person: Uuid, seat: Uuid) -> Self {
        Self {
            person,
            seat,
            character: None,
            alignment: None,
            suspicions: BTreeMap::new(),
            bluffs: Vec::new(),
        }
    }
}

impl Session {
    pub fn screen(&self, person: Uuid) -> Option<&Screen> {
        let Some(Part::Player { seat }) = self.part_of(person) else {
            return None;
        };
        let mut screens = self.screens.iter();
        screens.find(|screen| screen.person == person && screen.seat == seat)
    }

    /// Someone sat down. They get their own screen for this seat back, unless
    /// someone else sat there in between.
    pub(super) fn take_screen(&mut self, person: Uuid, seat: Uuid) {
        self.screens
            .retain(|screen| screen.seat != seat || screen.person == person);
        if !self.screens.iter().any(|screen| screen.seat == seat) {
            self.screens.push(Screen::blank(person, seat));
        }
    }

    pub(super) fn send_characters(&mut self) -> Outcome {
        if self.sent {
            return Err(Rejection::CharactersSent);
        }
        let ordinary = || self.game.seats.iter().filter(|seat| !seat.traveller);
        if !ordinary().any(|seat| seat.dealt.is_some()) {
            return Err(Rejection::NotDealt);
        }
        let held: Vec<_> = ordinary()
            .filter_map(|seat| {
                let sitter = self.sitter(seat.id)?;
                Some((sitter, seat.id, seat.character.clone(), seat.alignment))
            })
            .collect();
        for (person, seat, character, alignment) in held {
            for screen in &mut self.screens {
                if screen.person == person && screen.seat == seat {
                    (screen.character, screen.alignment) = (character.clone(), alignment);
                }
            }
        }
        self.sent = true;
        Ok(())
    }

    /// Drops screens and notes of seats that are gone, and what players knew of
    /// themselves before they became travellers.
    pub(super) fn tidy_screens(&mut self, before: &Game) {
        let game = &self.game;
        self.screens
            .retain(|screen| game.seat(screen.seat).is_some());
        for screen in &mut self.screens {
            screen
                .suspicions
                .retain(|seat, _| game.seat(*seat).is_some());
            let traveller = |game: &Game| game.seat(screen.seat).is_some_and(|seat| seat.traveller);
            if traveller(game) && !traveller(before) {
                (screen.character, screen.alignment) = (None, None);
            }
        }
    }

    pub(super) fn write_down(
        &mut self,
        content: &Content,
        who: Uuid,
        own: Uuid,
        command: &Command,
        given: &mut Given,
    ) -> Outcome {
        let known = |character: &Option<String>| match character {
            Some(id) if content.character(id).is_none() => Err(Rejection::NoSuchCharacter),
            _ => Ok(()),
        };
        let seats: Vec<Uuid> = self.game.seats.iter().map(|seat| seat.id).collect();
        let there = |seat: &Uuid| {
            let there = seats.contains(seat);
            there.then_some(()).ok_or(Rejection::NoSuchSeat)
        };
        let most = content
            .size(self.game.players())
            .map_or(0, |size| size.bluffs);
        let screen = self
            .screens
            .iter_mut()
            .find(|screen| screen.person == who && screen.seat == own)
            .ok_or(Rejection::NoSuchSeat)?;
        match command {
            Command::SetOwnCharacter { character } => {
                known(character)?;
                screen.character.clone_from(character);
            }
            Command::SetOwnAlignment { alignment } => screen.alignment = *alignment,
            Command::SetOwnBluffs { characters } => {
                if characters.len() as u32 > most {
                    return Err(Rejection::TooManyBluffs { most });
                }
                screen.bluffs.clear();
                for character in characters {
                    if content.kind_of(character) != Some(TeamKind::Player) {
                        return Err(Rejection::NoSuchCharacter);
                    }
                    if !screen.bluffs.contains(character) {
                        screen.bluffs.push(character.clone());
                    }
                }
            }
            Command::Suspect {
                seat,
                character,
                alignment,
            } => {
                there(seat)?;
                known(character)?;
                let suspicion = screen.suspicions.entry(*seat).or_default();
                suspicion.character.clone_from(character);
                suspicion.alignment = *alignment;
            }
            Command::AddNote { seat, says } => {
                there(seat)?;
                let says = says.checked(content)?;
                let notes = &mut screen.suspicions.entry(*seat).or_default().notes;
                if notes.len() >= MOST_NOTES {
                    return Err(Rejection::TooManyMarkers);
                }
                notes.push(Note {
                    id: given.new_id(),
                    says,
                });
            }
            Command::RemoveNote { note } => {
                for suspicion in screen.suspicions.values_mut() {
                    suspicion.notes.retain(|one| one.id != *note);
                }
            }
            _ => return Err(Rejection::NotAllowed),
        }
        let nothing = Suspicion::default();
        screen.suspicions.retain(|_, one| *one != nothing);
        Ok(())
    }
}
