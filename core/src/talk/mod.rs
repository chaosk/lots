//! Who talks with whom: the main circle, locations, private chats, and what
//! storytellers and players say to each other at night. See
//! `specs/005-voice-and-video/data-model.md`.

mod rooms;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Command, Rejection, Warning};
use crate::game::{Given, clean_name};
use crate::part::Part;
use crate::session::Session;

pub use rooms::{Room, Sends};

/// How long a request waits for an answer, and how long its sender is told what
/// became of it.
pub const ANSWER_WITHIN_MS: i64 = 30_000;
pub const OUTCOME_SHOWN_MS: i64 = 8_000;
pub const MOST_LOCATIONS: usize = 12;
pub const LOCATION_LONGEST: usize = 40;

/// Where everyone is. Whoever isn't named here is in the main circle. The
/// locations come from the rules pack: see [`Session::use_locations`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Talks {
    pub locations: Vec<Location>,
    /// Private chats by day.
    pub chats: BTreeSet<Uuid>,
    /// Who is at which location or in which chat by day, spectators included.
    pub places: BTreeMap<Uuid, Uuid>,
    /// Besides the main circle, where both stay for everyone else.
    pub nights: Vec<NightChat>,
    pub requests: Vec<Request>,
    /// Who goes along with whom.
    pub following: BTreeMap<Uuid, Uuid>,
    /// Muted by a storyteller, until they turn their microphone on again.
    pub muted: BTreeSet<Uuid>,
    /// When everyone was last called back.
    pub called_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    pub id: Uuid,
    pub name: String,
}

/// A player and the storytellers they talk to at night.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightChat {
    pub id: Uuid,
    pub player: Uuid,
    pub tellers: BTreeSet<Uuid>,
}

impl NightChat {
    pub fn has(&self, who: Uuid) -> bool {
        self.player == who || self.tellers.contains(&who)
    }
}

/// Someone asking for a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: Uuid,
    pub from: Uuid,
    pub wants: Wants,
    /// When it goes by itself.
    pub until: i64,
    /// What became of it, which only its sender still sees.
    pub outcome: Option<Outcome>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Wants {
    /// To talk with someone by day, in the chat they are in already if they are.
    Company { to: Uuid, chat: Option<Uuid> },
    /// To be let into a chat.
    In { chat: Uuid },
    /// Any storyteller, at night.
    Storyteller,
    /// This player, at night.
    Player { to: Uuid },
}

impl Wants {
    fn at_night(self) -> bool {
        matches!(self, Self::Storyteller | Self::Player { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    NoAnswer,
    Declined,
    /// Something else happened first.
    Ended,
}

impl Talks {
    /// Goes somewhere else, or with `None` to the main circle. Whoever does that
    /// themselves no longer follows anyone.
    fn go(&mut self, who: Uuid, to: Option<Uuid>) {
        self.following.remove(&who);
        match to {
            Some(to) => self.places.insert(who, to),
            None => self.places.remove(&who),
        };
    }

    fn chat_of(&self, who: Uuid) -> Option<Uuid> {
        let place = self.places.get(&who).copied();
        place.filter(|place| self.chats.contains(place))
    }

    pub(crate) fn night_chat_of(&self, who: Uuid) -> Option<&NightChat> {
        self.nights.iter().find(|chat| chat.has(who))
    }

    fn leave_night_chat(&mut self, who: Uuid) {
        self.nights.retain(|chat| chat.player != who);
        for chat in &mut self.nights {
            chat.tellers.remove(&who);
        }
        self.nights.retain(|chat| !chat.tellers.is_empty());
    }

    /// Takes a storyteller to a player's night chat, or begins one.
    fn meet_at_night(&mut self, teller: Uuid, player: Uuid, given: &mut Given) {
        self.join_at_night(teller, player);
        if self.night_chat_of(player).is_none() {
            self.nights.push(NightChat {
                id: given.new_id(),
                player,
                tellers: BTreeSet::from([teller]),
            });
        }
    }

    fn join_at_night(&mut self, teller: Uuid, player: Uuid) {
        if self.following.get(&teller) != Some(&player) {
            self.following.remove(&teller);
        }
        let there = |chat: &NightChat| chat.player == player && chat.tellers.contains(&teller);
        if self.nights.iter().any(there) {
            return;
        }
        self.leave_night_chat(teller);
        let chat = self.nights.iter_mut().find(|chat| chat.player == player);
        if let Some(chat) = chat {
            chat.tellers.insert(teller);
        }
    }

    /// When the next request goes.
    pub(crate) fn due(&self) -> Option<i64> {
        self.requests.iter().map(|request| request.until).min()
    }

    /// Lets requests go whose time is up. Whether there were any.
    pub(crate) fn catch_up(&mut self, now: i64) -> bool {
        let before = self.requests.clone();
        let late = |request: &Request| request.until <= now;
        self.requests
            .retain(|request| !late(request) || request.outcome.is_none());
        for request in self.requests.iter_mut().filter(|one| late(one)) {
            request.end(Outcome::NoAnswer, now);
        }
        self.requests != before
    }
}

impl Request {
    fn end(&mut self, outcome: Outcome, now: i64) {
        self.outcome = Some(outcome);
        self.until = now + OUTCOME_SHOWN_MS;
    }
}

impl Command {
    /// Whether it is about who talks where.
    pub(crate) fn is_about_talking(&self) -> bool {
        use Command::*;
        matches!(
            self,
            GoTo { .. }
                | InviteToChat { .. }
                | AskToJoin { .. }
                | AskForStoryteller
                | AskToChat { .. }
                | AnswerRequest { .. }
                | WithdrawRequest { .. }
                | LeaveNightChat
                | JoinNightChat { .. }
                | CallBack
                | AddLocation { .. }
                | RenameLocation { .. }
                | RemoveLocation { .. }
                | MuteVoice { .. }
                | SpeakAgain
                | Follow { .. }
                | StopFollowing
        )
    }
}

type Done = Result<(), Rejection>;

impl Session {
    /// Puts a rules pack's locations in place of the ones there were. Whoever was
    /// in one of those goes back to the main circle.
    pub fn use_locations(&mut self, names: &[String]) {
        let talks = &mut self.talks;
        let gone: BTreeSet<Uuid> = talks.locations.iter().map(|one| one.id).collect();
        talks.places.retain(|_, place| !gone.contains(place));
        let names = names.iter().filter_map(|name| clean_name(name).ok());
        let names = names.take(MOST_LOCATIONS);
        // Numbered, as nothing else in a session has such small ids.
        let locations = (1..).zip(names).map(|(number, name)| Location {
            id: Uuid::from_u128(number),
            name,
        });
        talks.locations = locations.collect();
    }

    fn is_teller(&self, who: Uuid) -> bool {
        self.part_of(who) == Some(Part::Storyteller)
    }

    fn is_player(&self, who: Uuid) -> bool {
        matches!(self.part_of(who), Some(Part::Player { .. }))
    }

    /// Spectators only listen.
    fn speaks(&self, who: Uuid) -> bool {
        self.is_teller(who) || self.is_player(who)
    }

    /// Whether people can go anywhere but the main circle.
    fn can_split_up(&self) -> Done {
        if self.game.is_night() {
            Err(Rejection::OnlyByDay)
        } else {
            Ok(())
        }
    }

    fn only_at_night(&self) -> Done {
        if self.game.is_night() {
            Ok(())
        } else {
            Err(Rejection::OnlyAtNight)
        }
    }

    /// Whether someone decides about this request.
    pub(crate) fn may_answer(&self, request: &Request, who: Uuid) -> bool {
        request.outcome.is_none()
            && match request.wants {
                Wants::Company { to, .. } | Wants::Player { to } => to == who,
                Wants::In { chat } => {
                    self.speaks(who) && self.talks.places.get(&who) == Some(&chat)
                }
                Wants::Storyteller => self.is_teller(who),
            }
    }

    pub(crate) fn talk(&mut self, who: Uuid, command: &Command, given: &mut Given) -> Done {
        use Command::*;
        if !given.around.voice {
            return Err(Rejection::NoVoice);
        }
        match command {
            GoTo { to: None } => self.talks.go(who, None),
            GoTo { to: Some(to) } => {
                self.can_split_up()?;
                let is_chat = self.talks.chats.contains(to);
                if !is_chat && !self.talks.locations.iter().any(|one| one.id == *to) {
                    return Err(Rejection::NoSuchConversation);
                }
                let there = self.talks.places.get(&who) == Some(to);
                if is_chat && !there && self.is_player(who) {
                    return Err(Rejection::AskFirst);
                }
                self.talks.go(who, Some(*to));
            }
            InviteToChat { person } => self.invite_to_chat(who, *person, given)?,
            AskToJoin { chat } => {
                self.can_split_up()?;
                if !self.talks.chats.contains(chat) {
                    return Err(Rejection::NoSuchConversation);
                }
                if self.talks.chat_of(who) == Some(*chat) {
                    return Err(Rejection::AlreadyTogether);
                }
                self.request(who, Wants::In { chat: *chat }, given);
            }
            AskForStoryteller => {
                self.only_at_night()?;
                if self.talks.night_chat_of(who).is_some() {
                    return Err(Rejection::AlreadyTogether);
                }
                let mut requests = self.talks.requests.iter();
                let to_them = requests
                    .find(|one| one.outcome.is_none() && one.wants == Wants::Player { to: who });
                match to_them.copied() {
                    Some(request) => self.accept(&request, who, given),
                    None => self.request(who, Wants::Storyteller, given),
                }
            }
            AskToChat { person } => {
                self.only_at_night()?;
                // A player, or another storyteller: nobody else learns of either.
                let other_teller = self.is_teller(*person) && *person != who;
                if !self.is_player(*person) && !other_teller {
                    return Err(Rejection::NotHere);
                }
                if self.talks.night_chat_of(*person).is_some() {
                    return Err(Rejection::AlreadyTogether);
                }
                match self.open_request(*person, Wants::Storyteller) {
                    Some(request) => self.accept(&request, who, given),
                    None => self.request(who, Wants::Player { to: *person }, given),
                }
            }
            AnswerRequest { request, yes } => {
                let mut requests = self.talks.requests.iter();
                let found = requests.find(|one| one.id == *request);
                let found = found.filter(|one| self.may_answer(one, who)).copied();
                let found = found.ok_or(Rejection::NoSuchRequest)?;
                if *yes {
                    self.accept(&found, who, given);
                } else {
                    let mut requests = self.talks.requests.iter_mut();
                    if let Some(one) = requests.find(|one| one.id == found.id) {
                        one.end(Outcome::Declined, given.now);
                    }
                }
            }
            WithdrawRequest { request } => {
                let theirs = |one: &Request| one.id == *request && one.from == who;
                if !self.talks.requests.iter().any(theirs) {
                    return Err(Rejection::NoSuchRequest);
                }
                self.talks.requests.retain(|one| !theirs(one));
            }
            LeaveNightChat => {
                if self.talks.night_chat_of(who).is_none() {
                    return Err(Rejection::NoSuchConversation);
                }
                // Following would take them back at once.
                self.talks.following.remove(&who);
                self.talks.leave_night_chat(who);
            }
            JoinNightChat { chat } => {
                let chat = self.talks.nights.iter().find(|one| one.id == *chat);
                let player = chat.ok_or(Rejection::NoSuchConversation)?.player;
                self.talks.join_at_night(who, player);
            }
            CallBack => {
                if self.game.is_night() {
                    return Err(Rejection::OnlyByDay);
                }
                self.talks.called_at = Some(given.now);
            }
            AddLocation { name } => {
                let name = clean_name(name)?;
                if self.talks.locations.len() >= MOST_LOCATIONS {
                    return Err(Rejection::TooManyLocations);
                }
                let id = given.new_id();
                self.talks.locations.push(Location { id, name });
            }
            RenameLocation { location, name } => {
                let name = clean_name(name)?;
                let mut locations = self.talks.locations.iter_mut();
                let found = locations.find(|one| one.id == *location);
                found.ok_or(Rejection::NoSuchConversation)?.name = name;
            }
            RemoveLocation { location } => {
                if !self.talks.locations.iter().any(|one| one.id == *location) {
                    return Err(Rejection::NoSuchConversation);
                }
                self.talks.locations.retain(|one| one.id != *location);
            }
            MuteVoice { person } => {
                if !self.speaks(*person) {
                    return Err(Rejection::NotHere);
                }
                self.talks.muted.insert(*person);
            }
            SpeakAgain => drop(self.talks.muted.remove(&who)),
            Follow { person } => {
                if *person == who || !self.is_player(*person) {
                    return Err(Rejection::NotHere);
                }
                self.talks.following.insert(who, *person);
            }
            StopFollowing => drop(self.talks.following.remove(&who)),
            _ => return Err(Rejection::NotAllowed),
        }
        Ok(())
    }

    /// Someone's request that still waits for an answer.
    fn open_request(&self, from: Uuid, wants: Wants) -> Option<Request> {
        let mut requests = self.talks.requests.iter();
        requests
            .find(|one| one.outcome.is_none() && one.from == from && one.wants == wants)
            .copied()
    }

    /// One at a time: another replaces it.
    fn request(&mut self, from: Uuid, wants: Wants, given: &mut Given) {
        self.talks.requests.retain(|one| one.from != from);
        self.talks.requests.push(Request {
            id: given.new_id(),
            from,
            wants,
            until: given.now + ANSWER_WITHIN_MS,
            outcome: None,
        });
    }

    fn invite_to_chat(&mut self, who: Uuid, person: Uuid, given: &mut Given) -> Done {
        self.can_split_up()?;
        if person == who || self.part_of(person).is_none() {
            return Err(Rejection::NotHere);
        }
        if !self.speaks(person) {
            return Err(Rejection::OnlyListens);
        }
        let chat = self.talks.chat_of(who);
        if chat.is_some() && chat == self.talks.chat_of(person) {
            return Err(Rejection::AlreadyTogether);
        }
        let mut requests = self.talks.requests.iter();
        let to_them = requests.find(|one| {
            let to_them = matches!(one.wants, Wants::Company { to, .. } if to == who);
            one.from == person && one.outcome.is_none() && to_them
        });
        match to_them.copied() {
            // They invited each other.
            Some(request) => self.accept(&request, who, given),
            None => self.request(who, Wants::Company { to: person, chat }, given),
        }
        Ok(())
    }

    /// Brings together whoever asked and whoever said yes.
    fn accept(&mut self, request: &Request, who: Uuid, given: &mut Given) {
        let from = request.from;
        self.talks.requests.retain(|one| one.id != request.id);
        match request.wants {
            Wants::Company { chat, .. } => {
                let chat = chat.or_else(|| self.talks.chat_of(from));
                let chat = chat.unwrap_or_else(|| {
                    let chat = given.new_id();
                    self.talks.chats.insert(chat);
                    self.talks.go(from, Some(chat));
                    chat
                });
                self.talks.go(who, Some(chat));
            }
            Wants::In { chat } => self.talks.go(from, Some(chat)),
            Wants::Storyteller => self.talks.meet_at_night(who, from, given),
            Wants::Player { .. } => self.talks.meet_at_night(from, who, given),
        }
    }

    /// After any change: nights and new nominations bring everyone back, followers
    /// go along, and what nobody needs any more goes. During a nomination people
    /// may leave again, to talk with a storyteller say.
    pub(crate) fn keep_company(&mut self, before: &Self, now: i64) {
        let mut talks = std::mem::take(&mut self.talks);
        let night = self.game.is_night();
        let opened = |game: &crate::game::Game| game.open_vote().map(|vote| vote.id);
        let called = opened(&self.game).is_some_and(|vote| opened(&before.game) != Some(vote));
        let together = night || called;
        if together {
            talks.places.clear();
            talks.chats.clear();
        }
        if !night {
            talks.nights.clear();
        }

        // Spectators listen to any chat. Sitting down doesn't let them into it.
        let was_listening = |who: &Uuid| before.part_of(*who) == Some(Part::Spectator);
        let chats = &talks.chats;
        talks.places.retain(|who, place| {
            self.part_of(*who).is_some()
                && !(chats.contains(place) && was_listening(who) && self.is_player(*who))
        });
        for chat in &mut talks.nights {
            chat.tellers.retain(|who| self.is_teller(*who));
        }
        // The one asked is a player, or another storyteller.
        let player = |chat: &NightChat| self.is_player(chat.player) || self.is_teller(chat.player);
        talks
            .nights
            .retain(|chat| player(chat) && !chat.tellers.is_empty());

        talks.following.retain(|who, followed| {
            self.part_of(*who).is_some() && !self.is_player(*who) && self.is_player(*followed)
        });
        for (who, followed) in talks.following.clone() {
            if night {
                if self.is_teller(who) && talks.night_chat_of(followed).is_some() {
                    talks.join_at_night(who, followed);
                }
            } else {
                match talks.places.get(&followed).copied() {
                    Some(place) => talks.places.insert(who, place),
                    None => talks.places.remove(&who),
                };
            }
        }

        let mut lasting = BTreeSet::new();
        for (who, place) in &talks.places {
            if self.speaks(*who) && talks.chats.contains(place) {
                lasting.insert(*place);
            }
        }
        talks.chats = lasting;
        let locations: BTreeSet<Uuid> = talks.locations.iter().map(|one| one.id).collect();
        let chats = &talks.chats;
        talks
            .places
            .retain(|_, place| locations.contains(place) || chats.contains(place));
        talks.muted.retain(|who| self.speaks(*who));

        self.talks = talks;
        self.end_requests(together, night, now);
    }

    /// Ends requests that nobody can agree to any more.
    fn end_requests(&mut self, together: bool, night: bool, now: i64) {
        let mut requests = std::mem::take(&mut self.talks.requests);
        requests.retain(|one| self.part_of(one.from).is_some());
        let talks = &self.talks;
        for one in requests.iter_mut().filter(|one| one.outcome.is_none()) {
            let in_time = if one.wants.at_night() {
                night
            } else {
                !together
            };
            let possible = match one.wants {
                Wants::Company { to, chat } => {
                    self.speaks(one.from)
                        && self.speaks(to)
                        && chat.is_none_or(|chat| talks.chats.contains(&chat))
                }
                Wants::In { chat } => {
                    self.is_player(one.from)
                        && talks.chats.contains(&chat)
                        && talks.places.get(&one.from) != Some(&chat)
                }
                Wants::Storyteller => {
                    self.is_player(one.from) && talks.night_chat_of(one.from).is_none()
                }
                Wants::Player { to } => {
                    self.is_teller(one.from)
                        && (self.is_player(to) || (self.is_teller(to) && to != one.from))
                        && talks.night_chat_of(to).is_none()
                }
            };
            if !(in_time && possible) {
                one.end(Outcome::Ended, now);
            }
        }
        // Who got what they wanted some other way needs no word about it.
        requests.retain(|one| match one.wants {
            Wants::In { chat } => talks.places.get(&one.from) != Some(&chat),
            Wants::Company { to, .. } => {
                let chat = talks.chat_of(one.from);
                chat.is_none() || chat != talks.chat_of(to)
            }
            Wants::Storyteller => talks.night_chat_of(one.from).is_none(),
            Wants::Player { to } => talks
                .night_chat_of(one.from)
                .is_none_or(|chat| chat.player != to),
        });
        self.talks.requests = requests;
    }

    /// Players who are talking to a storyteller, around the circle, when the
    /// night is about to end.
    pub(crate) fn still_talking(&self) -> Option<Warning> {
        let seats = self.game.seats.iter().map(|seat| seat.id);
        let talking = |seat: &Uuid| {
            let sitter = self.sitter(*seat);
            sitter.is_some_and(|who| self.talks.night_chat_of(who).is_some())
        };
        let seats: Vec<Uuid> = seats.filter(talking).collect();
        (!seats.is_empty()).then_some(Warning::NightChats { seats })
    }
}
