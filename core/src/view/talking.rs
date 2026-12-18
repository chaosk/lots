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
    /// By a storyteller.
    pub muted: bool,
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
        let mut watched = BTreeSet::new();
        for (who, place) in &talks.places {
            if self.part_of(*who) == Some(Part::Spectator) {
                watched.insert(*place);
            }
        }
        let locations = talks.locations.iter();
        let locations = locations.map(|one| (one.id, Some(one.name.clone())));
        let chats = talks.chats.iter().map(|chat| (*chat, None));
        let places = locations.chain(chats).map(|(id, name)| Place {
            id,
            name,
            watched: watched.contains(&id),
        });

        let talker = |id: Uuid, seat| Talker {
            id,
            name: around.names.get(&id).cloned().unwrap_or_default(),
            seat,
            at: talks.places.get(&id).copied(),
            muted: talks.muted.contains(&id),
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
                    .cloned()
                    .collect(),
            },
        })
    }
}
