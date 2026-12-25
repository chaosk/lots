//! Players' own screens. A screen says what its player was sent or believes.
//! Nothing here is ever copied from the board, except the
//! character they are assigned.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Outcome, Session};
use crate::command::{Command, Rejection, Says};
use crate::content::{Character, Content, Side, TypeKind};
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
    /// Sent their character while this mutator kept it from them: all they know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_by: Option<String>,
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
    /// When it was placed among their notes, so that the first goes first.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub placed: u64,
}

fn is_zero(placed: &u64) -> bool {
    *placed == 0
}

impl Screen {
    /// As on the board: a character's token placed again takes the place of the
    /// first, unless the pack lists more of it or they want several. Says when
    /// the new one is placed.
    fn make_room(&mut self, content: &Content, says: &Says, duplicates: bool) -> u64 {
        let all = self.suspicions.values().flat_map(|one| &one.notes);
        let placed = all.clone().map(|one| one.placed).max().unwrap_or(0) + 1;
        let Says::Character { character, label } = says else {
            return placed;
        };
        if duplicates {
            return placed;
        }
        let copies = content
            .character(character)
            .map_or(1, |found| found.copies_of(label));
        let mut same: Vec<(u64, Uuid)> = all
            .filter(|one| one.says == *says)
            .map(|one| (one.placed, one.id))
            .collect();
        same.sort_unstable();
        let extra = (same.len() + 1).saturating_sub(copies);
        let going: Vec<Uuid> = same.into_iter().take(extra).map(|(_, id)| id).collect();
        for suspicion in self.suspicions.values_mut() {
            suspicion.notes.retain(|one| !going.contains(&one.id));
        }
        placed
    }

    /// How many hands their own notes let them raise when dead: those of a face-up
    /// token on their own seat of a character with extra hands. Nobody else's
    /// tokens count, so that their screen tells them nothing.
    pub fn extra_hands(&self, content: &Content) -> Option<u8> {
        let notes = self.suspicions.get(&self.seat)?.notes.iter();
        let up = notes.filter(|note| !note.turned);
        let characters = up.filter_map(|note| match &note.says {
            Says::Character { character, .. } => content.character(character),
            Says::Custom { .. } | Says::Pack { .. } => None,
        });
        characters.filter_map(|one| one.extra_hands()).max()
    }

    pub(super) fn blank(person: Uuid, seat: Uuid) -> Self {
        Self {
            person,
            seat,
            character: None,
            alignment: None,
            hidden_by: None,
            suspicions: BTreeMap::new(),
            bluffs: Vec::new(),
        }
    }

    fn note(&mut self, id: Uuid) -> Result<&mut Note, Rejection> {
        let notes = self.suspicions.values_mut();
        notes
            .flat_map(|suspicion| &mut suspicion.notes)
            .find(|note| note.id == id)
            .ok_or(Rejection::NoSuchReminder)
    }
}

impl Session {
    /// How many hands a player raises, if their notes allow more than one. Only a
    /// dead player with the note has any, in a vote for an execution.
    pub(super) fn hands(
        &self,
        content: &Content,
        who: Uuid,
        seat: Uuid,
        hands: Option<u8>,
    ) -> Result<Option<u8>, Rejection> {
        let dead = self.game.seat(seat).is_some_and(|seat| seat.dead);
        let most = self
            .screen(who)
            .and_then(|screen| screen.extra_hands(content));
        let most = most.filter(|_| dead);
        match (hands, most) {
            (Some(0), _) => Err(Rejection::TooManyHands),
            (Some(hands), Some(most)) if hands > most => Err(Rejection::TooManyHands),
            (Some(hands), None) if hands > 1 => Err(Rejection::TooManyHands),
            (hands, Some(_)) => Ok(Some(hands.unwrap_or(1))),
            (_, None) => Ok(None),
        }
    }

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
    /// A mutator in play may keep them from them.
    pub(super) fn hand_out(&mut self, content: &Content) {
        let mut mutators = self.game.mutators.iter();
        let hider = mutators.find(|id| {
            content
                .character(id)
                .is_some_and(Character::hides_characters)
        });
        let hider = hider.cloned();
        for id in self.unsent() {
            let character = self.game.seat(id).and_then(|seat| seat.dealt.clone());
            let character = character.filter(|_| hider.is_none());
            let side = character.as_ref().and_then(|one| content.side_of(one));
            let sitter = self.sitter(id);
            for screen in &mut self.screens {
                if Some(screen.person) == sitter && screen.seat == id {
                    (screen.character, screen.alignment) = (character.clone(), side);
                    screen.hidden_by.clone_from(&hider);
                }
            }
            self.reached.insert(id);
        }
    }

    /// Drops screens and notes of seats that are gone, and what players knew of
    /// themselves before they became travellers.
    pub(super) fn tidy_screens(&mut self, before: &Game) {
        let tellers = self.tellers();
        let game = &self.game;
        self.screens
            .retain(|screen| game.seat(screen.seat).is_some());
        self.reached.retain(|seat| game.seat(*seat).is_some());
        for screen in &mut self.screens {
            screen
                .suspicions
                .retain(|seat, _| game.seat(*seat).is_some() || tellers.contains(seat));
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
        // Notes may be about storytellers too, for what they hold.
        let tellers = self.tellers();
        let there = |seat: &Uuid| {
            let there = seats.contains(seat) || tellers.contains(seat);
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
                    if content.kind_of(character) != Some(TypeKind::Player) {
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
            Command::AddNote {
                seat,
                says,
                duplicates,
            } => {
                there(seat)?;
                let says = says.checked(content)?;
                if screen.suspicions.get(seat).map_or(0, |one| one.notes.len()) >= MOST_NOTES {
                    return Err(Rejection::TooManyReminders);
                }
                let placed = screen.make_room(content, &says, *duplicates);
                let notes = &mut screen.suspicions.entry(*seat).or_default().notes;
                notes.push(Note {
                    id: given.new_id(),
                    says,
                    turned: false,
                    placed,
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
