//! What everyone in a session may know. Each field is chosen on purpose: leaving
//! something out is safe, and adding something shows it to every player.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Says, Sign};
use crate::content::{Character, Content, Side};
use crate::game::{Before, Nomination, Phase, PointingVote, Reminder, Timer, VoteState};
use crate::part::Part;
use crate::session::{Around, Session};

use super::Talking;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Public {
    /// Which game of this session it is, from 1.
    pub number: u32,
    pub phase: Phase,
    /// Where it is while the phase is setting up.
    pub before: Before,
    /// When this night or day began.
    pub since: Option<i64>,
    pub seats: Vec<PublicSeat>,
    /// Names of seats that have left, because the newest vote can be about one.
    pub gone: BTreeMap<Uuid, String>,
    pub mutators: Vec<String>,
    /// Everyone but travellers.
    pub players: u32,
    pub size: Option<String>,
    pub usual: Option<BTreeMap<String, u32>>,
    pub bluffs_wanted: u32,
    /// Only today's newest. The history is for those who see the board.
    pub votes: Vec<Nomination>,
    /// Who is marked for execution.
    pub marked: Option<Uuid>,
    /// Seats whose players have a hand up. At night, a player only sees their own.
    pub hands: Vec<Uuid>,
    /// What those hands show, where it isn't only a hand.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub signs: BTreeMap<Uuid, Sign>,
    /// Those who run the game, in order of their names.
    pub storytellers: Vec<Teller>,
    pub timer: Timer,
    /// Once the final reveal has begun.
    pub reveal: Option<PublicReveal>,
    /// Those watching now, in order of their names.
    pub spectators: Vec<Onlooker>,
    /// When the session will be deleted, while no storyteller is connected.
    pub ends_at: Option<i64>,
    /// Who talks where, and what of that is this person's own.
    pub talking: Option<Talking>,
    /// Only for those taking part, or for everyone if every player does. Others
    /// don't receive the field at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointing: Option<PointingVote>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSeat {
    pub id: Uuid,
    pub name: String,
    /// Of the person in it, if they gave any.
    pub pronouns: Option<String>,
    pub traveller: bool,
    /// Only a traveller's, or one shown in the final reveal.
    pub character: Option<String>,
    /// Only one shown in the final reveal.
    pub alignment: Option<Side>,
    /// Once the final reveal has shown that they really were another character:
    /// the one they played as.
    pub played_as: Option<String>,
    pub dead: bool,
    pub final_vote_spent: bool,
    pub sitter: Sitter,
    /// The tokens of characters whose tokens everyone sees, as they lie. Nothing
    /// says when they were placed, nor of any other token.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminders: Vec<Reminder>,
}

/// Whether everyone sees this token: its character's are public, and it doesn't
/// tell why someone died before that is announced.
pub(super) fn public_token(content: &Content, reminder: &Reminder) -> bool {
    let Says::Character { character, .. } = &reminder.says else {
        return false;
    };
    let character = content.character(character);
    !reminder.cause && character.is_some_and(Character::public_reminders)
}

/// Someone watching.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Onlooker {
    pub id: Uuid,
    pub name: String,
}

/// Someone who runs the game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Teller {
    pub id: Uuid,
    pub name: String,
    /// If they gave any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pronouns: Option<String>,
    /// Whether they aren't connected.
    pub away: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Sitter {
    Nobody,
    Here,
    Away { since: i64 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicReveal {
    /// Once it is shown.
    pub winner: Option<Side>,
    pub seats: Vec<Uuid>,
}

/// In a secret vote, nobody's hand or what it counted for. Who sees the board
/// sees them there. What tokens would multiply is the board's too.
fn hide_hands(mut vote: Nomination) -> Nomination {
    if vote.secret {
        vote.voters.clear();
        vote.weights.clear();
    }
    // Others' hands and free votes would tell of their notes and the tokens.
    vote.hands.clear();
    vote.free.clear();
    if let Some(pointer) = &mut vote.pointer {
        pointer.counts = Default::default();
    }
    vote
}

impl Session {
    pub(super) fn public(&self, content: &Content, around: &Around) -> Public {
        let game = &self.game;
        let sitters = self.sitters();
        let players = game.players();
        let size = content.size(players);
        let shown = |seat: &Uuid| {
            let reveal = game.reveal.as_ref();
            reveal.is_some_and(|reveal| reveal.seats.contains(seat))
        };
        let seats = game.seats.iter().map(|seat| {
            let shown = shown(&seat.id);
            let open = seat.traveller || shown;
            let (seat, played_as) = if shown {
                seat.truth(content)
            } else {
                (seat.clone(), None)
            };
            PublicSeat {
                id: seat.id,
                name: seat.name.clone(),
                pronouns: pronouns_of(sitters.get(&seat.id), around),
                traveller: seat.traveller,
                character: seat.character.clone().filter(|_| open),
                alignment: seat.alignment.filter(|_| shown),
                played_as,
                dead: seat.dead,
                final_vote_spent: seat.final_vote_spent && !seat.spent_in_secret,
                sitter: sitter_of(sitters.get(&seat.id), around),
                reminders: seat
                    .reminders
                    .iter()
                    .filter(|one| public_token(content, one))
                    .map(|one| Reminder {
                        placed: 0,
                        ..one.clone()
                    })
                    .collect(),
            }
        });
        Public {
            number: self.number,
            phase: game.phase,
            before: game.before,
            since: game.since,
            seats: seats.collect(),
            gone: game.gone.clone(),
            mutators: game.mutators.clone(),
            players,
            size: size.map(|size| size.name.clone()),
            usual: content.setup.get(&players).cloned(),
            bluffs_wanted: game.bluffs_wanted(content),
            votes: self.newest_vote().map(hide_hands).into_iter().collect(),
            marked: game.marked,
            hands: if game.is_night() {
                Vec::new()
            } else {
                game.hands.clone()
            },
            signs: if game.is_night() {
                BTreeMap::new()
            } else {
                game.signs_up()
            },
            storytellers: self.storytellers(around),
            timer: game.timer,
            reveal: game.reveal.as_ref().map(|reveal| PublicReveal {
                winner: reveal.winner_shown.then_some(reveal.winner),
                seats: reveal.seats.clone(),
            }),
            spectators: self.spectators(around),
            ends_at: around.ends_at,
            talking: None,
            pointing: game.pointing.clone().filter(|one| one.seen_from(None)),
        }
    }

    /// `public` with this player's own hand, which nobody else sees at night or
    /// in a secret vote, and their own final vote.
    pub(super) fn public_for(&self, seat: Uuid, mut public: Public) -> Public {
        let pointing = self.game.pointing.as_ref();
        public.pointing = pointing.filter(|one| one.seen_from(Some(seat))).cloned();
        if self.game.hands.contains(&seat) && !public.hands.contains(&seat) {
            public.hands.push(seat);
        }
        if let Some(sign) = self.game.signs_up().get(&seat) {
            public.signs.insert(seat, *sign);
        }
        let truth = self.newest_vote();
        for (vote, truth) in public.votes.iter_mut().zip(truth) {
            if truth.voters.contains(&seat) && !vote.voters.contains(&seat) {
                vote.voters.push(seat);
            }
            if let Some(hands) = truth.hands.get(&seat) {
                vote.hands.insert(seat, *hands);
            }
        }
        let own = public.seats.iter_mut().find(|one| one.id == seat);
        if let (Some(own), Some(truth)) = (own, self.game.seat(seat)) {
            own.final_vote_spent = truth.final_vote_spent;
        }
        public
    }

    fn newest_vote(&self) -> Option<Nomination> {
        let Phase::Day { number } = self.game.phase else {
            return None;
        };
        let mut votes = self.game.nominations.iter().rev();
        let newest = votes.find(|vote| vote.state != VoteState::Cancelled)?;
        (newest.day == number).then(|| newest.clone())
    }

    pub(super) fn storytellers(&self, around: &Around) -> Vec<Teller> {
        let people = self.people.iter();
        let tellers = people.filter(|(_, person)| person.part == Part::Storyteller);
        let mut tellers: Vec<_> = tellers
            .filter_map(|(id, _)| {
                Some(Teller {
                    id: *id,
                    name: around.names.get(id)?.clone(),
                    pronouns: around.pronouns.get(id).cloned(),
                    away: around.away.contains_key(id),
                })
            })
            .collect();
        tellers.sort_by_key(|teller| teller.name.to_lowercase());
        tellers
    }

    /// Who sits in each seat, looked up once for all of them.
    pub(super) fn sitters(&self) -> BTreeMap<Uuid, Uuid> {
        let people = self.people.iter();
        let sitting = people.filter_map(|(id, person)| match person.part {
            Part::Player { seat } => Some((seat, *id)),
            _ => None,
        });
        sitting.collect()
    }

    /// Who is watching now.
    pub(super) fn spectators(&self, around: &Around) -> Vec<Onlooker> {
        let watching = self
            .people
            .iter()
            .filter(|(id, person)| person.part == Part::Spectator && !around.away.contains_key(id));
        let mut watching: Vec<_> = watching
            .filter_map(|(id, _)| {
                Some(Onlooker {
                    id: *id,
                    name: around.names.get(id)?.clone(),
                })
            })
            .collect();
        watching.sort_by_key(|one| one.name.to_lowercase());
        watching
    }
}

pub(super) fn sitter_of(sitter: Option<&Uuid>, around: &Around) -> Sitter {
    match sitter {
        None => Sitter::Nobody,
        Some(person) => match around.away.get(person) {
            None => Sitter::Here,
            Some(since) => Sitter::Away { since: *since },
        },
    }
}

pub(super) fn pronouns_of(sitter: Option<&Uuid>, around: &Around) -> Option<String> {
    around.pronouns.get(sitter?).cloned()
}
