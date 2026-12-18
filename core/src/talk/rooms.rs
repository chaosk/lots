//! What the voice server has to allow: which conversations there are, who is in
//! each, and what they may send.

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use crate::session::Session;

/// A conversation as the voice server knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Room {
    Circle,
    /// A location, or a chat by day.
    Place(Uuid),
    Night(Uuid),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sends {
    pub microphone: bool,
    pub camera: bool,
    /// Whether the others may know that they are there. Not for spectators.
    pub shown: bool,
}

impl Session {
    /// The conversations that have anyone in them, and always the main circle.
    /// At night nothing about the circle depends on who is in a night chat.
    pub fn rooms(&self) -> BTreeMap<Room, BTreeMap<Uuid, Sends>> {
        let night = self.game.is_night();
        let sends = |who: &Uuid, camera: bool| {
            let speaks = self.speaks(*who);
            Sends {
                microphone: speaks && !self.talks.muted.contains(who),
                camera: speaks && camera,
                shown: speaks,
            }
        };
        let mut rooms = BTreeMap::from([(Room::Circle, BTreeMap::new())]);
        for who in self.people.keys() {
            let place = self.talks.places.get(who);
            let room = place.map_or(Room::Circle, |place| Room::Place(*place));
            let there: &mut BTreeMap<_, _> = rooms.entry(room).or_default();
            there.insert(*who, sends(who, !night));
        }
        for chat in &self.talks.nights {
            let people = chat.tellers.iter().chain([&chat.player]);
            let people = people.map(|who| (*who, sends(who, true)));
            rooms.insert(Room::Night(chat.id), people.collect());
        }
        rooms
    }

    /// Who may see the main circle's cameras from where they are: by day, whoever
    /// is in a location or a chat. They send nothing there, nobody sees them there,
    /// and they don't hear it. Never at night, when the circle shows nothing.
    pub fn watching(&self) -> BTreeSet<Uuid> {
        if self.game.is_night() {
            return BTreeSet::new();
        }
        let away = self.talks.places.keys();
        away.filter(|who| self.people.contains_key(*who))
            .copied()
            .collect()
    }
}
