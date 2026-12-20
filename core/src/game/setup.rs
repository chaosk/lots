//! Choosing and dealing characters.

use uuid::Uuid;

use super::Seat;
use super::{Before, MOST_SEATS, Outcome, Phase, Table};
use crate::command::{Rejection, Warning};
use crate::content::{Content, Side, TeamKind, Time, Trait};

/// Whether a character makes its seat a traveller's, or why it can't be on a seat.
/// None makes it an ordinary one.
pub(super) fn seat_kind(content: &Content, character: Option<&str>) -> Result<bool, Rejection> {
    match character.map(|character| content.kind_of(character)) {
        None | Some(Some(TeamKind::Player)) => Ok(false),
        Some(Some(TeamKind::Traveller)) => Ok(true),
        Some(Some(TeamKind::Mutator)) => Err(Rejection::WrongKindOfCharacter),
        Some(None) => Err(Rejection::NoSuchCharacter),
    }
}

impl Seat {
    /// Takes a character. Whoever becomes an evil character is evil, until the
    /// storyteller says otherwise; without one, they stay on their side.
    pub(super) fn take(&mut self, content: &Content, character: Option<&str>, traveller: bool) {
        let turns = self.traveller != traveller;
        self.traveller = traveller;
        self.character = character.map(str::to_string);
        if turns || character.is_some() {
            self.alignment = character.and_then(|character| content.side_of(character));
        }
    }
}

fn count(characters: &[String], character: &str) -> usize {
    characters.iter().filter(|one| *one == character).count()
}

impl Table<'_, '_> {
    pub(super) fn check_kind(&self, character: &str, kind: TeamKind) -> Outcome {
        match self.content.kind_of(character) {
            None => Err(Rejection::NoSuchCharacter),
            Some(found) if found == kind => Ok(()),
            Some(_) => Err(Rejection::WrongKindOfCharacter),
        }
    }

    pub(super) fn choose_characters(&mut self, characters: &[String]) -> Outcome {
        for character in characters {
            self.check_kind(character, TeamKind::Player)?;
            if self
                .content
                .character(character)
                .is_some_and(|character| character.never_dealt())
            {
                return Err(Rejection::NeverDealt);
            }
        }
        if characters.len() > MOST_SEATS {
            return Err(Rejection::CircleFull);
        }
        for character in self.content.unexplained(characters, &self.game.mutators) {
            // What allowed them may be leaving just now. Then they stay.
            if count(characters, &character) > count(&self.game.chosen, &character) {
                return Err(Rejection::OnlyOnce);
            }
        }
        // Characters picked for seats stay, chosen or not.
        self.game.chosen = characters.to_vec();
        Ok(())
    }

    pub(super) fn add_mutator(&mut self, character: &str) -> Outcome {
        self.check_kind(character, TeamKind::Mutator)?;
        if count(&self.game.mutators, character) == 0 {
            self.game.mutators.push(character.into());
        }
        Ok(())
    }

    pub(super) fn remove_mutator(&mut self, character: &str) -> Outcome {
        self.game.mutators.retain(|one| one != character);
        if !self.game.may_assign(self.content) {
            self.game.assigned.clear();
        }
        Ok(())
    }

    pub(super) fn assign_character(&mut self, seat: Uuid, character: Option<&str>) -> Outcome {
        if !self.game.may_assign(self.content) {
            return Err(Rejection::RandomOnly);
        }
        if self.seat(seat)?.traveller {
            return Err(Rejection::WrongKindOfCharacter);
        }
        self.game.assigned.remove(&seat);
        let Some(character) = character else {
            return Ok(());
        };
        let most = count(&self.game.chosen, character);
        if most == 0 {
            return Err(Rejection::NotChosen);
        }
        let holders: Vec<Uuid> = self
            .game
            .assigned
            .iter()
            .filter(|(_, held)| *held == character)
            .map(|(holder, _)| *holder)
            .collect();
        if holders.len() >= most {
            // One of a kind goes from its holder to this seat. Among several,
            // nobody can tell which one was meant.
            let [holder] = holders[..] else {
                return Err(Rejection::AssignedTooOften);
            };
            self.game.assigned.remove(&holder);
        }
        self.game.assigned.insert(seat, character.into());
        Ok(())
    }

    pub(super) fn deal(&mut self) -> Outcome {
        let (characters, seats) = (self.game.chosen.len() as u32, self.game.players());
        if characters != seats || seats == 0 {
            return Err(Rejection::CharactersDontMatch { characters, seats });
        }
        for character in self
            .content
            .unexplained(&self.game.chosen, &self.game.mutators)
        {
            self.warnings
                .push(Warning::DuplicateCharacter { character });
        }
        let mut left = self.game.chosen.clone();
        for character in self.game.assigned.values() {
            if let Some(at) = left.iter().position(|one| one == character) {
                left.remove(at);
            }
        }
        self.shuffle(&mut left);
        // With chosen assignments, they are only on the board until sent out.
        let sent = !self.game.may_assign(self.content);
        for seat in &mut self.game.seats {
            if seat.traveller {
                // Whatever an earlier deal gave them no longer counts.
                seat.dealt = None;
                continue;
            }
            let character = self.game.assigned.get(&seat.id).cloned();
            let character = character.or_else(|| left.pop());
            seat.alignment = character
                .as_ref()
                .and_then(|character| self.content.side_of(character));
            seat.dealt = character.clone().filter(|_| sent);
            seat.character = character;
        }
        self.game.bluffs.clear();
        self.game.before = Before::Prepared;
        Ok(())
    }

    /// Deals what the board gives each player now, with chosen assignments. The
    /// session shows it to them.
    pub(super) fn send_characters(&mut self) -> Outcome {
        let mutators = self.game.mutators.iter();
        let times = mutators.filter_map(|id| self.content.character(id));
        let times: Vec<Time> = times
            .flat_map(|one| &one.traits)
            .filter_map(|one| match one {
                Trait::ChoosesAssignments { time } => Some(*time),
                _ => None,
            })
            .collect();
        if times.is_empty() {
            return Err(Rejection::RandomOnly);
        }
        let now = self.game.time();
        if !times.iter().any(|time| time.allows(now)) {
            return Err(Rejection::NotNow);
        }
        for seat in self.game.seats.iter_mut().filter(|seat| !seat.traveller) {
            seat.dealt.clone_from(&seat.character);
        }
        Ok(())
    }

    /// Bluffs go once the game has no place for them, as when the mutator that
    /// gave them leaves, and the last go when there are fewer places.
    pub(super) fn fit_bluffs(&mut self) {
        let most = self.game.bluffs_in_truth(self.content);
        self.game.bluffs.truncate(most as usize);
    }

    pub(super) fn set_bluffs(&mut self, characters: &[String]) -> Outcome {
        let most = self.game.bluffs_in_truth(self.content);
        if characters.len() as u32 > most {
            return Err(Rejection::TooManyBluffs { most });
        }
        let mut bluffs: Vec<String> = Vec::new();
        for character in characters {
            self.check_kind(character, TeamKind::Player)?;
            if bluffs.contains(character) {
                continue;
            }
            let held = self
                .game
                .seats
                .iter()
                .any(|seat| seat.character.as_ref() == Some(character));
            let undealt = self.game.phase == Phase::Setup && self.game.chosen.contains(character);
            let good = self.content.side_of(character) == Some(Side::Good);
            if (held || undealt || !good) && !self.game.bluffs.contains(character) {
                self.warnings.push(Warning::BluffInPlay {
                    character: character.clone(),
                });
            }
            bluffs.push(character.clone());
        }
        self.game.bluffs = bluffs;
        Ok(())
    }

    /// A traveller's character makes it a traveller's seat, and any other character, or
    /// none, makes it an ordinary one. Until the first night, ordinary characters only
    /// come from assigning them.
    pub(super) fn set_character(&mut self, seat: Uuid, character: Option<&str>) -> Outcome {
        let traveller = seat_kind(self.content, character)?;
        let voting = self.game.open_vote().is_some();
        let in_setup = self.game.phase == Phase::Setup;
        let content = self.content;
        // Unless the storyteller chooses who gets which, as assigning would.
        let chooses = self.game.may_assign(self.content);
        let found = self.seat(seat)?;
        let (turns, dealt) = (found.traveller != traveller, found.dealt.is_some());
        if turns && voting {
            // The vote would be of the wrong kind.
            return Err(Rejection::VoteOpen);
        }
        if in_setup && !traveller && !dealt && character.is_some() && !chooses {
            return Err(Rejection::NotDealt);
        }
        // After assigning, the storyteller can still change them. Players keep
        // what they were shown.
        found.take(content, character, traveller);
        // Someone who joined late: this is the character they start with. Before
        // the game, with chosen assignments, it is dealt when it is sent out.
        if !traveller && !dealt && !(in_setup && chooses) {
            found.dealt.clone_from(&found.character);
        }
        if turns && traveller {
            self.game.assigned.remove(&seat);
        }
        // Chosen by hand before the game, it stays when the rest are assigned.
        if in_setup && chooses && !traveller {
            match character {
                Some(character) => self.game.assigned.insert(seat, character.to_string()),
                None => self.game.assigned.remove(&seat),
            };
        }
        Ok(())
    }
}
