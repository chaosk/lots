//! Players' own screens. A screen says what its player was sent or believes.
//! Nothing here is ever copied from the board, except the
//! character they are assigned.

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
    #[serde(default)]
    pub turned: bool,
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

    fn note(&mut self, id: Uuid) -> Result<&mut Note, Rejection> {
        let notes = self.suspicions.values_mut();
        notes
            .flat_map(|suspicion| &mut suspicion.notes)
            .find(|note| note.id == id)
            .ok_or(Rejection::NoSuchMarker)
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

    /// Players whose character hasn't reached them, because nobody sat there when
    /// it was assigned.
    pub(crate) fn unsent(&self) -> Vec<Uuid> {
        self.game
            .seats
            .iter()
            .filter(|seat| !seat.traveller && seat.dealt.is_some())
            .map(|seat| seat.id)
            .filter(|seat| !self.reached.contains(seat) && self.sitter(*seat).is_some())
            .collect()
    }

    /// Shows those players the character they were assigned, whatever became of
    /// it since.
    pub(super) fn hand_out(&mut self, content: &Content) {
        for id in self.unsent() {
            let character = self.game.seat(id).and_then(|seat| seat.dealt.clone());
            let side = character.as_ref().and_then(|one| content.side_of(one));
            let sitter = self.sitter(id);
            for screen in &mut self.screens {
                if Some(screen.person) == sitter && screen.seat == id {
                    (screen.character, screen.alignment) = (character.clone(), side);
                }
            }
            self.reached.insert(id);
        }
    }

    pub(super) fn send_characters(&mut self, content: &Content) -> Outcome {
        let mut seats = self.game.seats.iter();
        if !seats.any(|seat| !seat.traveller && seat.dealt.is_some()) {
            return Err(Rejection::NotDealt);
        }
        if self.unsent().is_empty() {
            return Err(Rejection::CharactersSent);
        }
        self.hand_out(content);
        Ok(())
    }

    /// Drops screens and notes of seats that are gone, and what players knew of
    /// themselves before they became travellers.
    pub(super) fn tidy_screens(&mut self, before: &Game) {
        let game = &self.game;
        self.screens
            .retain(|screen| game.seat(screen.seat).is_some());
        self.reached.retain(|seat| game.seat(*seat).is_some());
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
        let screen = self
            .screens
            .iter_mut()
            .find(|screen| screen.person == who && screen.seat == own)
            .ok_or(Rejection::NoSuchSeat)?;
        // Their own notes, which they keep whatever they were told.
        let most = content.most_bluffs();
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
                    turned: false,
                });
            }
            Command::TurnNote { note, turned } => {
                screen.note(*note)?.turned = *turned;
            }
            Command::RewriteNote { note, text } => {
                screen.note(*note)?.says.rewrite(text)?;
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
