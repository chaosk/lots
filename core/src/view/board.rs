//! Everything on the storytellers' board, and what they need to run the session.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::Sign;
use crate::content::{Content, Side};
use crate::game::{Before, Held, Nomination, Phase, PointingVote, Seat, Timer};
use crate::messages::Message;
use crate::part::Part;
use crate::session::{Access, Around, Session};

use super::public::{pronouns_of, sitter_of};
use super::{Onlooker, Sitter, Talking, Teller};

/// The storyteller's board.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub phase: Phase,
    /// Where it is while the phase is setting up.
    #[serde(default)]
    pub before: Before,
    /// When this night or day began.
    pub since: Option<i64>,
    pub seats: Vec<Seat>,
    pub gone: BTreeMap<Uuid, String>,
    pub mutators: Vec<String>,
    pub chosen: Vec<String>,
    /// Whether a mutator in play lets the storyteller assign characters.
    pub may_assign: bool,
    pub assigned: BTreeMap<Uuid, String>,
    /// Seats that need a character: everyone but travellers.
    pub players: u32,
    /// The pack's name for a game of this size.
    pub size: Option<String>,
    /// The pack's usual number of characters per character type.
    pub usual: Option<BTreeMap<String, u32>>,
    pub bluffs: Vec<String>,
    pub bluffs_wanted: u32,
    pub votes: Vec<Nomination>,
    #[serde(default)]
    pub pointing: Option<PointingVote>,
    /// Fixed results of pointing votes in this game.
    #[serde(default)]
    pub pointed: Vec<PointingVote>,
    /// Who is marked for execution.
    pub marked: Option<Uuid>,
    /// Seats whose players have a hand up.
    pub hands: Vec<Uuid>,
    /// What those hands show, where it isn't only a hand.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub signs: BTreeMap<Uuid, Sign>,
    pub timer: Timer,
    pub reveal: Option<RevealView>,
    /// From the final reveal on, `seats` has what everyone really is. This has
    /// what those played as who turned out to be another character.
    #[serde(default)]
    pub played_as: BTreeMap<Uuid, String>,
    /// Which tokens on the seats everyone sees. To players and spectators, they
    /// are the storytellers', and only they change them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub public_reminders: BTreeSet<Uuid>,
    /// To a player: the mutator that kept their character from them, which their
    /// token shows for a moment as it arrives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_by: Option<String>,
    pub way_back: Option<BackTo>,
    /// Which game of this session it is, from 1.
    pub number: u32,
    /// Players who haven't been sent the character they were assigned, because
    /// they sat down later.
    pub unsent: Vec<Uuid>,
    /// Those of the newest night that has any, and how many there were before.
    pub messages: Vec<Message>,
    pub earlier_messages: usize,
    /// Seats that someone sits in.
    pub sitters: BTreeMap<Uuid, Sitter>,
    /// Of those who sit there, if they gave any.
    pub pronouns: BTreeMap<Uuid, String>,
    /// Those watching now, in order of their names.
    pub spectators: Vec<Onlooker>,
    /// In order of their names.
    #[serde(default)]
    pub storytellers: Vec<Teller>,
    /// What storytellers hold, by their account.
    #[serde(default)]
    pub held: BTreeMap<Uuid, Held>,
    pub ends_at: Option<i64>,
    /// For those who can change things. Without it, the board is only to look at.
    pub managing: Option<Managing>,
    /// Asked to become a storyteller, while only looking.
    pub invited: bool,
    /// Who talks where, and what of that is this person's own.
    #[serde(default)]
    pub talking: Option<Talking>,
    /// A game at a table, which only its storyteller uses.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_person: bool,
}

/// What storytellers know about the session and the people in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Managing {
    /// Everyone, storytellers first, then players around the circle.
    pub people: Vec<PersonHere>,
    /// Who can't come back, with their names.
    pub removed: BTreeMap<Uuid, String>,
    /// Whether this storyteller owns the session.
    pub owner: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonHere {
    pub id: Uuid,
    pub name: String,
    pub part: Part,
    /// Since when they haven't been connected.
    pub away: Option<i64>,
    pub invited: bool,
    pub board: Option<Access>,
    /// Whether this is the one looking.
    pub you: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevealView {
    /// Hidden even here until it is shown, as others may see this screen.
    pub winner: Option<Side>,
    pub seats: Vec<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackTo {
    pub phase: Phase,
    pub until: i64,
}

impl Session {
    pub(super) fn board(
        &self,
        content: &Content,
        around: &Around,
        managing: Option<Managing>,
    ) -> Board {
        let game = &self.game;
        let players = game.players();
        let size = content.size(players);
        let sitting = self.sitters();
        let sitters = game.seats.iter().filter_map(|seat| {
            let sitter = sitter_of(sitting.get(&seat.id), around);
            (sitter != Sitter::Nobody).then_some((seat.id, sitter))
        });
        let pronouns = game.seats.iter();
        let pronouns = pronouns
            .filter_map(|seat| Some((seat.id, pronouns_of(sitting.get(&seat.id), around)?)));
        let mut played_as = BTreeMap::new();
        let seats = game.seats.iter().map(|seat| {
            if game.reveal.is_none() {
                return seat.clone();
            }
            let (seat, played) = seat.truth(content);
            played_as.extend(played.map(|played| (seat.id, played)));
            seat
        });
        let seats = seats.collect();
        let newest = self.newest_night();
        let messages = self.messages.iter();
        let messages: Vec<Message> = messages
            .filter(|message| Some(message.night) == newest)
            .cloned()
            .collect();
        Board {
            phase: game.phase,
            before: game.before,
            since: game.since,
            seats,
            gone: game.gone.clone(),
            mutators: game.mutators.clone(),
            chosen: game.chosen.clone(),
            may_assign: game.may_assign(content),
            assigned: game.assigned.clone(),
            players,
            size: size.map(|size| size.name.clone()),
            usual: content.setup.get(&players).cloned(),
            bluffs: game.bluffs.clone(),
            bluffs_wanted: game.bluffs_in_truth(content),
            votes: game.nominations.clone(),
            pointing: game.pointing.clone(),
            pointed: game.pointed.clone(),
            marked: game.marked,
            hands: game.hands.clone(),
            signs: game.signs_up(),
            timer: game.timer,
            reveal: game.reveal.as_ref().map(|reveal| RevealView {
                winner: reveal.winner_shown.then_some(reveal.winner),
                seats: reveal.seats.clone(),
            }),
            played_as,
            public_reminders: game
                .seats
                .iter()
                .flat_map(|seat| &seat.reminders)
                .filter(|one| super::public::public_token(content, one))
                .map(|one| one.id)
                .collect(),
            hidden_by: None,
            way_back: game.way_back.as_ref().map(|back| BackTo {
                phase: back.phase,
                until: back.until,
            }),
            number: self.number,
            unsent: self.unsent(),
            earlier_messages: self.messages.len() - messages.len(),
            messages,
            sitters: sitters.collect(),
            pronouns: pronouns.collect(),
            spectators: self.spectators(around),
            storytellers: self.storytellers(around),
            held: self.held(),
            ends_at: around.ends_at,
            managing,
            invited: false,
            talking: None,
            in_person: self.in_person,
        }
    }

    /// What those who are storytellers now hold, and nothing empty.
    fn held(&self) -> BTreeMap<Uuid, Held> {
        let held = self.game.held.iter();
        held.filter(|(id, held)| {
            self.part_of(**id) == Some(Part::Storyteller)
                && (held.character.is_some() || !held.reminders.is_empty())
        })
        .map(|(id, held)| (*id, held.clone()))
        .collect()
    }

    pub(super) fn managing(&self, who: Uuid, around: &Around) -> Managing {
        let name = |id: &Uuid| around.names.get(id).cloned().unwrap_or_default();
        let place = |part| match part {
            Part::Storyteller => (0, 0),
            Part::Player { seat } => {
                let place = self.game.seats.iter().position(|one| one.id == seat);
                (1, place.unwrap_or_default())
            }
            Part::Spectator => (2, 0),
        };
        let mut people: Vec<_> = self
            .people
            .iter()
            .map(|(id, person)| PersonHere {
                id: *id,
                name: name(id),
                part: person.part,
                away: around.away.get(id).copied(),
                invited: self.invited.contains(id),
                board: self.board_access.get(id).copied(),
                you: *id == who,
            })
            .collect();
        people.sort_by_cached_key(|person| (place(person.part), person.name.to_lowercase()));
        Managing {
            people,
            removed: self
                .removed
                .iter()
                // Not those whose accounts are gone.
                .filter_map(|id| Some((*id, around.names.get(id)?.clone())))
                .collect(),
            owner: self.owner == who,
        }
    }
}
