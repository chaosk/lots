//! Who talks where, as one person may know it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::part::Part;
use crate::session::{Around, Session};
use crate::talk::{NightChat, Request};

/// Only on servers with voice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Talking {
    /// Locations, and then the private chats that go on by day.
    pub places: Vec<Place>,
    /// Everyone who can speak: storytellers, then players around the circle.
    pub people: Vec<Talker>,
    pub called_at: Option<i64>,
    pub you: Yours,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub id: Uuid,
    /// A private chat has none.
    pub name: Option<String>,
    /// Whether any spectator listens. How many is nobody's business.
    pub watched: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Talker {
    pub id: Uuid,
    pub name: String,
    /// `None` for a storyteller.
    pub seat: Option<Uuid>,
    /// `None` for the main circle. At night that goes for everyone, whatever else
    /// they do.
    pub at: Option<Uuid>,
    /// When their own picture last changed, if they have one.
    #[serde(default)]
    pub picture: Option<i64>,
}

/// What nobody else is told, unless it concerns them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Yours {
    pub id: Uuid,
    pub at: Option<Uuid>,
    pub following: Option<Uuid>,
    /// Their own request, or what became of it.
    pub asked: Option<Request>,
    /// Requests they can answer.
    pub asks: Vec<Request>,
    /// A player's own night chat. For storytellers, all of them.
    pub nights: Vec<NightChat>,
}

impl Session {
    pub(super) fn talking(&self, who: Uuid, around: &Around) -> Option<Talking> {
        if !around.voice {
            return None;
        }
        let talks = &self.talks;
        // Someone who lost the connection keeps their place for a moment, but
        // others see them in the main circle until they are back.
        let here = |id: &Uuid| *id == who || !around.away.contains_key(id);
        let at = |id: &Uuid| talks.places.get(id).copied().filter(|_| here(id));
        let mut watched = BTreeSet::new();
        let mut used = BTreeSet::new();
        for (id, place) in talks.places.iter().filter(|(id, _)| here(id)) {
            let listens = self.part_of(*id) == Some(Part::Spectator);
            if listens {
                watched.insert(*place);
            }
            // A chat goes with the last who speaks there, and stays for whoever
            // looks.
            if !listens || *id == who {
                used.insert(*place);
            }
        }
        let locations = talks.locations.iter();
        let locations = locations.map(|one| (one.id, Some(one.name.clone())));
        let chats = talks.chats.iter().filter(|chat| used.contains(*chat));
        let chats = chats.map(|chat| (*chat, None));
        let places = locations.chain(chats).map(|(id, name)| Place {
            id,
            name,
            watched: watched.contains(&id),
        });

        let talker = |id: Uuid, seat| Talker {
            id,
            name: around.names.get(&id).cloned().unwrap_or_default(),
            seat,
            at: at(&id),
            picture: around.pictures.get(&id).copied(),
        };
        let tellers = self.people.iter();
        let tellers = tellers.filter(|(_, person)| person.part == Part::Storyteller);
        let mut people: Vec<Talker> = tellers.map(|(id, _)| talker(*id, None)).collect();
        people.sort_by_cached_key(|one| one.name.to_lowercase());
        for seat in &self.game.seats {
            people.extend(self.sitter(seat.id).map(|id| talker(id, Some(seat.id))));
        }

        let is_teller = self.part_of(who) == Some(Part::Storyteller);
        let nights = talks.nights.iter();
        let requests = talks.requests.iter();
        Some(Talking {
            places: places.collect(),
            people,
            called_at: talks.called_at,
            you: Yours {
                id: who,
                at: talks.places.get(&who).copied(),
                following: talks.following.get(&who).copied(),
                asked: requests.clone().find(|one| one.from == who).copied(),
                asks: requests
                    .filter(|one| self.may_answer(one, who))
                    .copied()
                    .collect(),
                nights: nights
                    .filter(|chat| is_teller || chat.player == who)
                    .filter_map(|chat| {
                        let mut chat = chat.clone();
                        chat.tellers.retain(here);
                        // It is the player's: without them it isn't shown, and
                        // they still see it while no storyteller is there.
                        let tellers = !chat.tellers.is_empty() || chat.player == who;
                        (here(&chat.player) && tellers).then_some(chat)
                    })
                    .collect(),
            },
        })
    }
}
