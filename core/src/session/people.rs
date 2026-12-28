//! Who is in the session, and where they sit.

use std::collections::BTreeMap;

use uuid::Uuid;

use super::{Access, Around, BRIEFLY_MS, Fellow, Outcome, Person, SEAT_KEPT_MS, Session};
use crate::command::{Command, Rejection};
use crate::game::{Game, Given};
use crate::part::Part;
use crate::talk::PLACE_KEPT_MS;

impl Session {
    /// Who isn't connected, since when, and until when they keep their place:
    /// players and storytellers for a while, and spectators only for a reload. The
    /// session's owner stays, to find it again.
    fn missing<'a>(&'a self, around: &'a Around) -> impl Iterator<Item = (Uuid, i64)> + 'a {
        self.people.iter().filter_map(|(id, person)| {
            let since = *around.away.get(id)?;
            match person.part {
                Part::Player { .. } | Part::Storyteller => Some((*id, since + SEAT_KEPT_MS)),
                Part::Spectator if *id != self.owner => Some((*id, since + BRIEFLY_MS)),
                Part::Spectator => None,
            }
        })
    }

    /// Who isn't connected and was away from the main circle, and until when
    /// they keep that place.
    fn strayed<'a>(&'a self, around: &'a Around) -> impl Iterator<Item = (Uuid, i64)> + 'a {
        around.away.iter().filter_map(|(id, since)| {
            let there = self.people.contains_key(id) && self.talks.elsewhere(*id);
            there.then_some((*id, since + PLACE_KEPT_MS))
        })
    }

    /// When the next one who isn't connected has been away too long to keep their
    /// place, in a conversation or in the session.
    pub fn makes_way_at(&self, around: &Around) -> Option<i64> {
        let kept = self.missing(around).chain(self.strayed(around));
        kept.map(|(_, until)| until).min()
    }

    /// Whoever has been away too long gives up their place: someone in a
    /// conversation goes back to the main circle, a player gives up their seat and
    /// a storyteller the game, to watch, and a spectator the session. Coming back,
    /// a spectator is new. `None` if nobody has.
    pub fn make_way(&self, now: i64, around: &Around) -> Option<Self> {
        let due = |kept: (Uuid, i64)| (now >= kept.1).then_some(kept.0);
        let strayed: Vec<Uuid> = self.strayed(around).filter_map(due).collect();
        let gone: Vec<Uuid> = self.missing(around).filter_map(due).collect();
        if gone.is_empty() && strayed.is_empty() {
            return None;
        }
        let mut session = self.clone();
        for who in strayed {
            session.talks.back(who);
        }
        for who in gone {
            if session.part_of(who) == Some(Part::Spectator) {
                session = session.forget(who, now);
            } else {
                session.get_up(who, &around.names);
                session.put(who, Part::Spectator, now);
            }
        }
        session.keep_company(self, now);
        Some(session)
    }

    /// Lets someone in as a spectator, if they aren't in yet. `None` if a
    /// storyteller keeps them out.
    pub fn enter(&self, who: Uuid, now: i64) -> Option<Self> {
        let mut session = self.clone();
        if !self.people.contains_key(&who) {
            if self.removed.contains(&who) {
                return None;
            }
            session.put(who, Part::Spectator, now);
            session.keep_company(self, now);
        }
        Some(session)
    }

    /// The session once someone has left it for good. Coming back, they are new.
    pub fn forget(&self, who: Uuid, now: i64) -> Self {
        let mut session = self.clone();
        session.take_out(who, now);
        session.keep_company(self, now);
        session
    }

    /// The session without any trace of someone whose account is gone. `None` if
    /// there would be nobody left to run it.
    pub fn without(&self, who: Uuid, now: i64) -> Option<Self> {
        let mut session = self.forget(who, now);
        session.screens.retain(|screen| screen.person != who);
        session.forget_messages(who);
        session.removed.remove(&who);
        // A session without storytellers goes with the one it belongs to.
        let mut tellers = session.people.iter();
        let tells = tellers.any(|(_, person)| person.part == Part::Storyteller);
        (tells || session.owner != who).then_some(session)
    }

    /// Everyone else who plays, in the order they sit. A player can ask any of them
    /// to talk, and text those beside.
    pub fn fellows(&self, who: Uuid) -> Vec<Fellow> {
        if !matches!(self.part_of(who), Some(Part::Player { .. })) {
            return Vec::new();
        }
        let beside = self.neighbours(who);
        let seats = self.game.seats.iter().map(|seat| seat.id);
        seats
            .filter_map(|seat| {
                let person = self.sitter(seat).filter(|person| *person != who)?;
                let beside = beside.contains(&person);
                Some(Fellow {
                    seat,
                    person,
                    beside,
                })
            })
            .collect()
    }

    /// The players beside this one: the nearest seat with someone in it on each
    /// side, dead or alive. The circle has no ends. Each is there once.
    pub fn neighbours(&self, who: Uuid) -> Vec<Uuid> {
        let Some(Part::Player { seat }) = self.part_of(who) else {
            return Vec::new();
        };
        let seats = &self.game.seats;
        let Some(at) = seats.iter().position(|one| one.id == seat) else {
            return Vec::new();
        };
        let count = seats.len();
        let nearest = |step: usize| {
            (1..count)
                .map(|by| seats[(at + by * step) % count].id)
                .find_map(|seat| self.sitter(seat).filter(|person| *person != who))
        };
        // Going back is going forward almost all the way round.
        let mut neighbours = Vec::new();
        for person in [nearest(count - 1), nearest(1)].into_iter().flatten() {
            if !neighbours.contains(&person) {
                neighbours.push(person);
            }
        }
        neighbours
    }

    /// Storytellers, the longest-serving first.
    pub(super) fn tellers(&self) -> Vec<Uuid> {
        let mut tellers: Vec<_> = self
            .people
            .iter()
            .filter(|(_, person)| person.part == Part::Storyteller)
            .map(|(id, person)| (person.since, *id))
            .collect();
        tellers.sort();
        tellers.into_iter().map(|(_, id)| id).collect()
    }

    fn put(&mut self, who: Uuid, part: Part, now: i64) {
        self.leave_the_vote(who, now);
        // A storyteller's hand goes down when they are one no longer.
        self.game.hands.retain(|hand| *hand != who);
        self.people.insert(who, Person { part, since: now });
        if self.owner == who && part != Part::Storyteller {
            self.pass_on();
        }
        // Without storytellers it stays with the last one, until there is another.
        let owner_tells = self.part_of(self.owner) == Some(Part::Storyteller);
        if part == Part::Storyteller && !owner_tells {
            self.owner = who;
        }
    }

    fn take_out(&mut self, who: Uuid, now: i64) {
        self.leave_the_vote(who, now);
        self.game.hands.retain(|hand| *hand != who);
        self.people.remove(&who);
        self.invited.remove(&who);
        self.board_access.remove(&who);
        if self.owner == who {
            self.pass_on();
        }
    }

    /// The session belongs to whoever has been a storyteller for longest.
    fn pass_on(&mut self) {
        if let Some(next) = self.tellers().first() {
            self.owner = *next;
        }
    }

    /// Someone gets up: the seat they leave loses their name, unless a
    /// storyteller gave it another one.
    fn get_up(&mut self, who: Uuid, names: &BTreeMap<Uuid, String>) {
        if let Some(Part::Player { seat }) = self.part_of(who)
            && let Some(name) = names.get(&who)
            && self.game.seat(seat).is_some_and(|seat| seat.name == *name)
        {
            self.game.number_seat(seat);
        }
    }

    /// Lowers the hand of someone who is leaving a seat, unless it is locked.
    fn leave_the_vote(&mut self, who: Uuid, now: i64) {
        if let Some(Part::Player { seat }) = self.part_of(who) {
            self.game.lower_hand(seat, now);
        }
    }

    /// What storytellers do about people.
    pub(super) fn run(&mut self, who: Uuid, command: &Command, given: &Given) -> Outcome {
        use Command::*;
        let now = given.now;
        let part =
            |session: &Self, person: &Uuid| session.part_of(*person).ok_or(Rejection::NotHere);
        match command {
            FreeSeat { seat } => {
                let sitter = self.sitter(*seat).ok_or(Rejection::NotHere)?;
                self.get_up(sitter, &given.around.names);
                self.put(sitter, Part::Spectator, now);
            }
            RemovePerson { person } => {
                part(self, person)?;
                if *person == who {
                    return Err(Rejection::NotYou);
                }
                self.get_up(*person, &given.around.names);
                self.take_out(*person, now);
                self.removed.insert(*person);
            }
            LetBackIn { person } => drop(self.removed.remove(person)),
            Invite { person } => {
                if part(self, person)? == Part::Storyteller {
                    return Err(Rejection::AlreadyStoryteller);
                }
                self.invited.insert(*person);
            }
            TakeBackInvitation { person } => drop(self.invited.remove(person)),
            StepDown => {
                self.put(who, Part::Spectator, now);
                // What they saw as a storyteller stays in front of them.
                self.board_access.insert(who, Access::Granted);
            }
            AnswerBoardRequest { person, agree } => {
                if self.board_access.get(person) != Some(&Access::Asked) {
                    return Err(Rejection::NotAsked);
                }
                if *agree {
                    self.board_access.insert(*person, Access::Granted);
                } else {
                    self.board_access.remove(person);
                }
            }
            WithdrawBoard { person } => {
                if self.board_access.get(person) != Some(&Access::Granted) {
                    return Err(Rejection::NotAsked);
                }
                self.board_access.remove(person);
            }
            _ => return Err(Rejection::NotAllowed),
        }
        Ok(())
    }

    /// What people do about their own part.
    pub(super) fn move_about(&mut self, who: Uuid, command: &Command, given: &Given) -> Outcome {
        let now = given.now;
        match command {
            Command::Sit { seat } => {
                if self.game.seat(*seat).is_none() {
                    return Err(Rejection::NoSuchSeat);
                }
                if let Some(sitter) = self.sitter(*seat) {
                    let away = given.around.away.get(&sitter);
                    if away.is_none_or(|since| now - since < SEAT_KEPT_MS) {
                        return Err(Rejection::SeatTaken);
                    }
                    self.get_up(sitter, &given.around.names);
                    self.put(sitter, Part::Spectator, now);
                }
                self.get_up(who, &given.around.names);
                self.board_access.remove(&who);
                self.put(who, Part::Player { seat: *seat }, now);
                if let Some(name) = given.around.names.get(&who) {
                    self.game.name_seat(*seat, name);
                }
                self.take_screen(who, *seat);
            }
            Command::LeaveSeat => {
                self.get_up(who, &given.around.names);
                self.put(who, Part::Spectator, now);
            }
            Command::AskForBoard => {
                if !self.game.phase.under_way() {
                    return Err(Rejection::NoGameUnderWay);
                }
                self.board_access.entry(who).or_insert(Access::Asked);
            }
            Command::StopAskingForBoard => {
                if self.board_access.get(&who) == Some(&Access::Asked) {
                    self.board_access.remove(&who);
                }
            }
            Command::BecomeStoryteller => {
                // One who is only disconnected for now doesn't count.
                let away = &given.around.away;
                if self.tellers().iter().any(|one| !away.contains_key(one)) {
                    return Err(Rejection::HasAStoryteller);
                }
                self.get_up(who, &given.around.names);
                self.invited.remove(&who);
                self.board_access.remove(&who);
                self.put(who, Part::Storyteller, now);
            }
            Command::AnswerInvitation { accept } => {
                if !self.invited.remove(&who) {
                    return Err(Rejection::NotInvited);
                }
                if *accept {
                    self.board_access.remove(&who);
                    self.put(who, Part::Storyteller, now);
                }
            }
            _ => return Err(Rejection::NotAllowed),
        }
        Ok(())
    }

    /// After the game changed: people whose seats are gone stand, and screens
    /// follow the seats.
    pub(super) fn follow_the_seats(&mut self, before: &Game, now: i64) {
        let standing: Vec<Uuid> = self
            .people
            .iter()
            .filter(|(_, person)| match person.part {
                Part::Player { seat } => self.game.seat(seat).is_none(),
                _ => false,
            })
            .map(|(id, _)| *id)
            .collect();
        for person in standing {
            self.put(person, Part::Spectator, now);
        }
        // Spectators ask to see a game under way, so the asking ends with it.
        if !self.game.phase.under_way() {
            self.board_access
                .retain(|_, access| *access != Access::Asked);
        }
        self.tidy_screens(before);
    }
}
