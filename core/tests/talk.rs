//! Who talks with whom, following `specs/005-voice-and-video/data-model.md` and
//! "Who can do what" in its spec.

mod support;

use std::collections::BTreeSet;

use lots_core::command::{Command, Refusal, Rejection, Warning};
use lots_core::session::Around;
use lots_core::talk::{
    ANSWER_WITHIN_MS, OUTCOME_SHOWN_MS, Outcome, PLACE_KEPT_MS, Room, Sends, Wants,
};
use lots_core::view::{Talking, View};
use proptest::prelude::*;
use support::{TELLER, Table};
use uuid::Uuid;

const ALL: Sends = Sends {
    microphone: true,
    camera: true,
    shown: true,
};
const SOUND: Sends = Sends {
    camera: false,
    ..ALL
};
const NOTHING: Sends = Sends {
    microphone: false,
    camera: false,
    shown: false,
};

/// Four players, a second storyteller and a spectator, in the first day.
struct Group {
    table: Table,
    ada: Uuid,
    ben: Uuid,
    cleo: Uuid,
    dov: Uuid,
    second: Uuid,
    wren: Uuid,
    mill: Uuid,
    orchard: Uuid,
}

fn group() -> Group {
    let mut table = Table::by_day(6);
    table.around.names.insert(TELLER, "Tess".into());
    let [ada, ben, cleo, dov] = [1, 2, 3, 4].map(|n| table.join_at(n, &format!("P{n}")));
    let second = table.join(5, "Theo");
    table.tell(Command::Invite { person: second });
    table.tell_as(second, Command::AnswerInvitation { accept: true });
    let wren = table.join(6, "Wren");
    let places = talking(&table, TELLER).places;
    let place = |name: &str| {
        let mut places = places.iter();
        let found = places.find(|one| one.name.as_deref() == Some(name));
        found.unwrap().id
    };
    let (mill, orchard) = (place("The mill"), place("The orchard"));
    Group {
        table,
        ada,
        ben,
        cleo,
        dov,
        second,
        wren,
        mill,
        orchard,
    }
}

impl Group {
    fn go(&mut self, who: Uuid, to: Option<Uuid>) {
        self.table.tell_as(who, Command::GoTo { to });
    }

    fn at(&self, who: Uuid) -> Option<Uuid> {
        talking(&self.table, who).you.at
    }

    fn night(&mut self) {
        self.table.tell(Command::Advance);
    }

    /// Answers the only request that someone has.
    #[track_caller]
    fn answer(&mut self, who: Uuid, yes: bool) {
        let asks = talking(&self.table, who).you.asks;
        assert_eq!(asks.len(), 1, "{asks:?}");
        let request = asks[0].id;
        self.table
            .tell_as(who, Command::AnswerRequest { request, yes });
    }

    /// Brings two people together by day.
    fn chat(&mut self, one: Uuid, other: Uuid) -> Uuid {
        self.table
            .tell_as(one, Command::InviteToChat { person: other });
        self.answer(other, true);
        let chat = self.at(one).expect("a chat");
        assert_eq!(self.at(other), Some(chat));
        chat
    }

    fn night_chat(&mut self, player: Uuid) -> Uuid {
        self.table.tell_as(player, Command::AskForStoryteller);
        self.answer(TELLER, true);
        talking(&self.table, player).you.nights[0].id
    }

    fn outcome(&self, who: Uuid) -> Option<Outcome> {
        talking(&self.table, who).you.asked?.outcome
    }

    fn wait(&mut self, ms: i64) {
        self.table.now += ms;
        if let Some(session) = self.table.session.catch_up(self.table.now) {
            self.table.session = session;
        }
    }
}

impl Group {
    /// Someone loses the connection, now.
    fn drop_out(&mut self, who: Uuid) -> i64 {
        self.table.around.away.insert(who, self.table.now);
        self.table.now
    }

    /// What happens by itself at this time, if anything.
    fn make_way(&mut self, at: i64) -> bool {
        self.table.now = at;
        let made = self.table.session.make_way(at, &self.table.around);
        made.map(|session| self.table.session = session).is_some()
    }

    fn shown_at(&self, who: Uuid, seen_by: Uuid) -> Option<Uuid> {
        let people = talking(&self.table, seen_by).people;
        people.iter().find(|one| one.id == who).unwrap().at
    }
}

#[track_caller]
fn talking(table: &Table, who: Uuid) -> Talking {
    let talking = match table.see(who) {
        Some(View::Storyteller(board)) => board.talking,
        Some(View::Player(view)) => view.public.talking,
        Some(View::Spectator(view)) => view.public.talking,
        None => None,
    };
    talking.expect("a server with voice")
}

#[test]
fn without_voice_there_is_nothing_to_see_or_do() {
    let mut group = group();
    group.table.around.voice = false;
    assert!(group.table.player(group.ada).public.talking.is_none());
    assert!(group.table.board().talking.is_none());
    let go = Command::GoTo {
        to: Some(group.mill),
    };
    assert_eq!(group.table.rejected_as(group.ada, go), Rejection::NoVoice);
}

#[test]
fn everyone_starts_in_the_main_circle() {
    let group = group();
    let talking = talking(&group.table, group.ada);
    let names: Vec<_> = talking.places.iter().map(|one| &one.name).collect();
    let expected = ["The mill", "The orchard", "The harbour"].map(|name| Some(name.into()));
    assert_eq!(names, expected.iter().collect::<Vec<_>>());
    assert!(talking.people.iter().all(|one| one.at.is_none()));
    let people: Vec<_> = talking.people.iter().map(|one| one.id).collect();
    assert_eq!(
        people,
        [
            TELLER,
            group.second,
            group.ada,
            group.ben,
            group.cleo,
            group.dov
        ]
    );
    assert_eq!(talking.you.id, group.ada);
}

#[test]
fn players_go_to_locations_and_back_without_asking() {
    let mut group = group();
    let (ada, mill, orchard) = (group.ada, group.mill, group.orchard);
    group.go(ada, Some(mill));
    let seen = talking(&group.table, group.wren);
    let ada_seen = seen.people.iter().find(|one| one.id == ada).unwrap();
    assert_eq!(ada_seen.at, Some(mill));
    group.go(ada, Some(orchard));
    assert_eq!(group.at(ada), Some(orchard));
    group.go(ada, None);
    assert_eq!(group.at(ada), None);
    let nowhere = Command::GoTo {
        to: Some(Uuid::from_u128(77)),
    };
    assert_eq!(
        group.table.rejected_as(ada, nowhere),
        Rejection::NoSuchConversation
    );
}

#[test]
fn an_invitation_moves_both_only_once_it_is_accepted() {
    let mut group = group();
    let (ada, ben) = (group.ada, group.ben);
    group.go(ben, Some(group.mill));
    group
        .table
        .tell_as(ada, Command::InviteToChat { person: ben });
    assert_eq!((group.at(ada), group.at(ben)), (None, Some(group.mill)));
    for other in [TELLER, group.cleo, group.wren] {
        assert!(talking(&group.table, other).you.asks.is_empty());
    }
    group.answer(ben, false);
    assert_eq!(group.at(ben), Some(group.mill));
    assert_eq!(group.outcome(ada), Some(Outcome::Declined));
    let chat = group.chat(ada, ben);
    let places = talking(&group.table, group.cleo).places;
    assert!(
        places
            .iter()
            .any(|one| one.id == chat && one.name.is_none())
    );
    // It goes once both have left.
    group.go(ada, None);
    assert!(group.table.session.talks.chats.contains(&chat));
    group.go(ben, Some(group.mill));
    assert!(group.table.session.talks.chats.is_empty());
}

#[test]
fn inviting_from_a_chat_adds_to_it() {
    let mut group = group();
    let (ada, ben, cleo) = (group.ada, group.ben, group.cleo);
    let chat = group.chat(ada, ben);
    group
        .table
        .tell_as(ben, Command::InviteToChat { person: cleo });
    group.answer(cleo, true);
    assert_eq!(group.at(cleo), Some(chat));
    assert_eq!(
        group
            .table
            .rejected_as(ada, Command::InviteToChat { person: cleo }),
        Rejection::AlreadyTogether
    );
}

#[test]
fn two_who_invite_each_other_meet_at_once() {
    let mut group = group();
    let (ada, ben) = (group.ada, group.ben);
    group
        .table
        .tell_as(ada, Command::InviteToChat { person: ben });
    group
        .table
        .tell_as(ben, Command::InviteToChat { person: ada });
    assert!(group.at(ada).is_some());
    assert_eq!(group.at(ada), group.at(ben));
    assert!(group.table.session.talks.requests.is_empty());
}

#[test]
fn anyone_in_a_chat_can_let_someone_in() {
    let mut group = group();
    let (ada, ben, cleo, dov) = (group.ada, group.ben, group.cleo, group.dov);
    let chat = group.chat(ada, ben);
    let walk_in = Command::GoTo { to: Some(chat) };
    assert_eq!(group.table.rejected_as(cleo, walk_in), Rejection::AskFirst);
    group.table.tell_as(cleo, Command::AskToJoin { chat });
    for other in [TELLER, dov, group.wren, cleo] {
        assert!(talking(&group.table, other).you.asks.is_empty());
    }
    assert_eq!(talking(&group.table, ada).you.asks.len(), 1);
    group.answer(ben, true);
    assert_eq!(group.at(cleo), Some(chat));
    // A spectator listens there, but can't let anyone in.
    group.go(group.wren, Some(chat));
    group.table.tell_as(dov, Command::AskToJoin { chat });
    let request = talking(&group.table, ada).you.asks[0].id;
    let let_in = Command::AnswerRequest { request, yes: true };
    assert_eq!(
        group.table.rejected_as(group.wren, let_in),
        Rejection::NotAllowed
    );
}

#[test]
fn a_request_runs_out_and_its_sender_is_told() {
    let mut group = group();
    let (ada, ben) = (group.ada, group.ben);
    group
        .table
        .tell_as(ada, Command::InviteToChat { person: ben });
    let request = talking(&group.table, ben).you.asks[0].id;
    assert_eq!(
        group.table.session.due(),
        Some(group.table.now + ANSWER_WITHIN_MS)
    );
    group.wait(ANSWER_WITHIN_MS - 1);
    assert_eq!(group.outcome(ada), None);
    group.wait(1);
    assert_eq!(group.outcome(ada), Some(Outcome::NoAnswer));
    assert!(talking(&group.table, ben).you.asks.is_empty());
    let late = Command::AnswerRequest { request, yes: true };
    assert_eq!(group.table.rejected_as(ben, late), Rejection::NoSuchRequest);
    group.wait(OUTCOME_SHOWN_MS);
    assert!(talking(&group.table, ada).you.asked.is_none());
    assert_eq!(group.table.session.due(), None);
}

#[test]
fn another_request_replaces_the_first_and_either_can_be_taken_back() {
    let mut group = group();
    let (ada, ben, cleo) = (group.ada, group.ben, group.cleo);
    for person in [ben, cleo] {
        group.table.tell_as(ada, Command::InviteToChat { person });
    }
    assert!(talking(&group.table, ben).you.asks.is_empty());
    let request = talking(&group.table, cleo).you.asks[0].id;
    let withdraw = Command::WithdrawRequest { request };
    assert_eq!(
        group.table.rejected_as(cleo, withdraw.clone()),
        Rejection::NoSuchRequest
    );
    group.table.tell_as(ada, withdraw);
    assert!(group.table.session.talks.requests.is_empty());
}

#[test]
fn an_invitation_to_a_chat_ends_with_it() {
    let mut group = group();
    let (ada, ben, cleo) = (group.ada, group.ben, group.cleo);
    group.chat(ada, ben);
    group
        .table
        .tell_as(ada, Command::InviteToChat { person: cleo });
    group.go(ada, None);
    group.go(ben, None);
    assert!(talking(&group.table, cleo).you.asks.is_empty());
    assert_eq!(group.outcome(ada), Some(Outcome::Ended));
}

#[test]
fn a_nomination_brings_everyone_back_but_lets_them_leave() {
    let mut group = group();
    let (ada, ben, cleo, dov) = (group.ada, group.ben, group.cleo, group.dov);
    group.chat(ada, ben);
    group.go(cleo, Some(group.mill));
    group.go(group.wren, Some(group.mill));
    group
        .table
        .tell_as(cleo, Command::InviteToChat { person: dov });
    let nomination = group.table.nominate("P1", "P2");
    for who in [ada, ben, cleo, group.wren] {
        assert_eq!(group.at(who), None);
    }
    assert!(talking(&group.table, dov).you.asks.is_empty());
    assert_eq!(group.outcome(cleo), Some(Outcome::Ended));
    // Once called, they may step out again while the vote goes on.
    group.go(cleo, Some(group.mill));
    group.chat(ada, ben);
    assert_eq!(group.at(cleo), Some(group.mill));
    assert!(group.at(ada).is_some());
    group.table.tell(Command::CloseVote { nomination });
    assert_eq!(
        group.at(cleo),
        Some(group.mill),
        "closing calls nobody back"
    );
}

#[test]
fn only_those_away_by_day_look_at_the_circle() {
    let mut group = group();
    let (ada, ben, cleo) = (group.ada, group.ben, group.cleo);
    assert!(group.table.session.watching().is_empty());
    group.chat(ada, ben);
    group.go(cleo, Some(group.mill));
    let watching = group.table.session.watching();
    assert_eq!(watching, BTreeSet::from([ada, ben, cleo]));
    // At night the circle shows nothing, so nobody looks at it from elsewhere.
    group.night();
    assert!(group.table.session.watching().is_empty());
}

#[test]
fn night_brings_everyone_back_without_cameras() {
    let mut group = group();
    let (ada, ben) = (group.ada, group.ben);
    group.chat(ada, ben);
    group.go(group.wren, Some(group.mill));
    group.night();
    let rooms = group.table.session.rooms();
    assert_eq!(rooms.len(), 1);
    let circle = &rooms[&Room::Circle];
    for who in [TELLER, group.second, ada, ben] {
        assert_eq!(circle[&who], SOUND);
    }
    assert_eq!(circle[&group.wren], NOTHING);
    let away = [
        Command::GoTo {
            to: Some(group.mill),
        },
        Command::InviteToChat { person: ben },
        Command::CallBack,
    ];
    for command in away {
        let who = if command == Command::CallBack {
            TELLER
        } else {
            ada
        };
        let answer = group.table.rejected_as(who, command);
        assert_eq!(answer, Rejection::OnlyByDay);
    }
    group.table.tell(Command::Advance);
    assert_eq!(group.table.session.rooms()[&Room::Circle][&ada], ALL);
}

#[test]
fn a_night_chat_shows_only_to_those_in_it_and_storytellers() {
    let mut group = group();
    let (ada, ben) = (group.ada, group.ben);
    group.night();
    let others = [ben, group.cleo, group.wren];
    let before = others.map(|who| group.table.see(who));
    let circle = group.table.session.rooms()[&Room::Circle].clone();
    let same = |group: &Group| {
        assert_eq!(others.map(|who| group.table.see(who)), before);
        assert_eq!(group.table.session.rooms()[&Room::Circle], circle);
    };

    group.table.tell_as(ada, Command::AskForStoryteller);
    same(&group);
    for teller in [TELLER, group.second] {
        let asks = talking(&group.table, teller).you.asks;
        assert_eq!((asks[0].from, asks[0].wants), (ada, Wants::Storyteller));
    }
    group.answer(TELLER, true);
    same(&group);
    let chat = talking(&group.table, ada).you.nights[0].clone();
    assert_eq!(chat.tellers, BTreeSet::from([TELLER]));
    assert_eq!(talking(&group.table, ada).you.at, None);
    assert_eq!(
        talking(&group.table, group.second).you.nights,
        std::slice::from_ref(&chat)
    );
    let room = &group.table.session.rooms()[&Room::Night(chat.id)];
    assert_eq!((room[&ada], room[&TELLER], room.len()), (ALL, ALL, 2));

    // The other storyteller comes along, and is seen there.
    let join = Command::JoinNightChat { chat: chat.id };
    group.table.tell_as(group.second, join.clone());
    assert_eq!(talking(&group.table, ada).you.nights[0].tellers.len(), 2);
    assert_eq!(group.table.rejected_as(ben, join), Rejection::NotAllowed);
    group.table.tell(Command::LeaveNightChat);
    assert_eq!(talking(&group.table, ada).you.nights[0].tellers.len(), 1);
    group.table.tell_as(ada, Command::LeaveNightChat);
    assert!(group.table.session.talks.nights.is_empty());
    same(&group);
}

#[test]
fn a_storyteller_asks_a_player_at_night() {
    let mut group = group();
    let (ada, ben) = (group.ada, group.ben);
    let ask = |person| Command::AskToChat { person };
    assert_eq!(group.table.rejected(ask(ada)), Rejection::OnlyAtNight);
    group.night();
    group.table.tell(ask(ada));
    group.answer(ada, false);
    assert_eq!(group.outcome(TELLER), Some(Outcome::Declined));
    group.table.tell(ask(ada));
    // Asking back is agreeing.
    group.table.tell_as(ada, Command::AskForStoryteller);
    assert_eq!(talking(&group.table, ada).you.nights.len(), 1);
    assert_eq!(
        group.table.rejected_as(group.second, ask(ada)),
        Rejection::AlreadyTogether
    );
    // Going to the next one ends the first.
    group.table.tell_as(ben, Command::AskForStoryteller);
    group.answer(TELLER, true);
    assert!(talking(&group.table, ada).you.nights.is_empty());
    assert_eq!(talking(&group.table, ben).you.nights.len(), 1);
    assert_eq!(group.table.rejected(ask(group.wren)), Rejection::NotHere);
}

#[test]
fn storytellers_talk_with_each_other_at_night_unseen() {
    let mut group = group();
    let second = group.second;
    let others = [group.ada, group.ben, group.wren];
    group.night();
    let before = others.map(|who| group.table.see(who));
    let circle = group.table.session.rooms()[&Room::Circle].clone();
    assert_eq!(
        group.table.rejected(Command::AskToChat { person: TELLER }),
        Rejection::NotHere
    );
    group.table.tell(Command::AskToChat { person: second });
    group.answer(second, true);
    let chat = talking(&group.table, second).you.nights[0].clone();
    assert!(chat.has(TELLER) && chat.has(second));
    let room = &group.table.session.rooms()[&Room::Night(chat.id)];
    assert_eq!((room[&TELLER], room[&second], room.len()), (ALL, ALL, 2));
    assert_eq!(others.map(|who| group.table.see(who)), before);
    assert_eq!(group.table.session.rooms()[&Room::Circle], circle);
}

#[test]
fn ending_the_night_warns_about_a_chat_and_ends_it() {
    let mut group = group();
    group.night();
    group.night_chat(group.ada);
    let seats = vec![group.table.id("P1")];
    let warnings = group.table.insist(Command::Advance);
    assert_eq!(warnings, [Warning::NightChats { seats }]);
    assert!(group.table.session.talks.nights.is_empty());
    // Going back into the day before counts too.
    group.night();
    group.night_chat(group.ben);
    assert!(matches!(
        group.table.ask(TELLER, &Command::GoBack, &[]),
        Err(Refusal::Warned(_))
    ));
}

#[test]
fn several_requests_at_night_stay_apart() {
    let mut group = group();
    group.night();
    let (ada, ben) = (group.ada, group.ben);
    for who in [ada, ben] {
        group.table.tell_as(who, Command::AskForStoryteller);
    }
    assert_eq!(talking(&group.table, TELLER).you.asks.len(), 2);
    for who in [ada, ben] {
        let yours = talking(&group.table, who).you;
        assert_eq!(yours.asked.unwrap().from, who);
        assert!(yours.asks.is_empty());
    }
}

#[test]
fn storytellers_and_spectators_walk_into_any_chat() {
    let mut group = group();
    let chat = group.chat(group.ada, group.ben);
    group.go(TELLER, Some(chat));
    group.go(group.wren, Some(chat));
    let seen = talking(&group.table, group.ada);
    let teller = seen.people.iter().find(|one| one.id == TELLER).unwrap();
    assert_eq!(teller.at, Some(chat));
    assert!(
        seen.places
            .iter()
            .find(|one| one.id == chat)
            .unwrap()
            .watched
    );
    assert!(seen.people.iter().all(|one| one.id != group.wren));
    let room = &group.table.session.rooms()[&Room::Place(chat)];
    assert_eq!(room[&group.wren], NOTHING);
    assert_eq!(room[&TELLER], ALL);
    // It ends with the last who can speak, and then nobody listens either.
    for who in [group.ada, group.ben, TELLER] {
        group.go(who, None);
    }
    assert_eq!(group.at(group.wren), None);
}

#[test]
fn how_many_spectators_listen_is_not_told() {
    let mut group = group();
    group.go(group.wren, Some(group.mill));
    let one = group.table.see(group.ada);
    let another = group.table.join(7, "Wyn");
    let empty = group.table.see(group.ada);
    group.go(another, Some(group.mill));
    assert_eq!(group.table.see(group.ada), empty);
    // Only the number of spectators in the session is known.
    assert_ne!(one, empty);
}

#[test]
fn calling_back_moves_nobody() {
    let mut group = group();
    group.go(group.ada, Some(group.mill));
    group.table.now += 500;
    group.table.tell(Command::CallBack);
    assert_eq!(group.at(group.ada), Some(group.mill));
    let called = talking(&group.table, group.wren).called_at;
    assert_eq!(called, Some(group.table.now));
}

#[test]
fn losing_a_seat_takes_away_the_microphone() {
    let mut group = group();
    group.chat(group.ada, group.ben);
    let seat = group.table.id("P1");
    group.table.tell_as(group.ada, Command::LeaveSeat);
    let place = group.at(group.ada).expect("still listening there");
    let rooms = group.table.session.rooms();
    assert_eq!(rooms[&Room::Place(place)][&group.ada], NOTHING);
    // Nobody asked them in, so sitting down takes them out.
    group.table.tell_as(group.ada, Command::Sit { seat });
    assert_eq!(group.at(group.ada), None);
    group
        .table
        .tell(Command::RemovePerson { person: group.ben });
    let rooms = group.table.session.rooms();
    assert!(rooms.values().all(|room| !room.contains_key(&group.ben)));
}

#[test]
fn followers_go_along_until_they_go_elsewhere() {
    let mut group = group();
    let (ada, wren) = (group.ada, group.wren);
    group.go(ada, Some(group.mill));
    for who in [wren, TELLER] {
        group.table.tell_as(who, Command::Follow { person: ada });
        assert_eq!(group.at(who), Some(group.mill));
    }
    let chat = group.chat(ada, group.ben);
    assert_eq!((group.at(wren), group.at(TELLER)), (Some(chat), Some(chat)));
    group.go(wren, Some(group.orchard));
    assert_eq!(talking(&group.table, wren).you.following, None);
    group.go(ada, None);
    assert_eq!(group.at(wren), Some(group.orchard));
    assert_eq!(group.at(TELLER), None);
    let follow = Command::Follow { person: ada };
    assert_eq!(
        group.table.rejected_as(group.ben, follow),
        Rejection::NotAllowed
    );
    let spectator = Command::Follow { person: wren };
    assert_eq!(group.table.rejected(spectator), Rejection::NotHere);
    group.table.tell_as(ada, Command::LeaveSeat);
    assert_eq!(talking(&group.table, TELLER).you.following, None);
}

#[test]
fn at_night_only_storytellers_go_along() {
    let mut group = group();
    let (ada, wren, second) = (group.ada, group.wren, group.second);
    for who in [wren, second] {
        group.table.tell_as(who, Command::Follow { person: ada });
    }
    group.night();
    let before = group.table.see(wren);
    group.night_chat(ada);
    assert_eq!(group.table.see(wren), before);
    let chat = talking(&group.table, ada).you.nights[0].clone();
    assert_eq!(chat.tellers, BTreeSet::from([TELLER, second]));
    group.table.tell_as(second, Command::LeaveNightChat);
    assert_eq!(talking(&group.table, second).you.following, None);
    group.table.insist(Command::Advance);
    group.go(ada, Some(group.mill));
    assert_eq!(group.at(wren), Some(group.mill));
}

#[test]
fn a_spectator_with_the_board_learns_nothing_about_the_night() {
    let mut group = group();
    group.table.tell_as(group.wren, Command::AskForBoard);
    group.table.tell(Command::AnswerBoardRequest {
        person: group.wren,
        agree: true,
    });
    group.night();
    let before = talking(&group.table, group.wren);
    group.night_chat(group.ada);
    group.table.tell_as(group.ben, Command::AskForStoryteller);
    assert_eq!(talking(&group.table, group.wren), before);
}

#[test]
fn sessions_from_before_voice_still_open() {
    let table = Table::by_day(5);
    let mut saved = serde_json::to_value(&table.session).unwrap();
    saved.as_object_mut().unwrap().remove("talks");
    let session: lots_core::session::Session = serde_json::from_value(saved).unwrap();
    // Locations come from the rules pack, which brings them when the session is made.
    let mut without = table.session.clone();
    without.use_locations(&[]);
    assert_eq!(session, without);
}

type Move = (u8, u8, u8);

fn command(table: &Table, (what, a, b): Move) -> (Uuid, Command) {
    use Command::*;
    let talks = &table.session.talks;
    let person = |n: u8| match n % 7 {
        0 => TELLER,
        n => Uuid::from_u128(100 + u128::from(n)),
    };
    let seat = |n: u8| table.session.game.seats[n as usize % 6].id;
    let chats: Vec<Uuid> = talks.chats.iter().copied().collect();
    let chat = chats.get(b as usize % chats.len().max(1));
    let chat = chat.copied().unwrap_or_default();
    let request = talks.requests.get(b as usize % talks.requests.len().max(1));
    let request = request.map_or(Uuid::nil(), |one| one.id);
    let location = talks.locations.get(b as usize % 4).map(|one| one.id);
    let vote = table.session.game.open_vote().map(|vote| vote.id);
    let (who, other) = (person(a), person(b));
    match what % 24 {
        0 | 1 => (who, GoTo { to: location }),
        2 => (who, GoTo { to: Some(chat) }),
        3..=5 => (who, InviteToChat { person: other }),
        6 => (who, AskToJoin { chat }),
        7 | 8 => (who, AskForStoryteller),
        9 => (who, AskToChat { person: other }),
        10..=13 => (
            who,
            AnswerRequest {
                request,
                yes: a < 200,
            },
        ),
        14 => (who, LeaveNightChat),
        15 => {
            let chat = talks.nights.first().map_or(Uuid::nil(), |one| one.id);
            (who, JoinNightChat { chat })
        }
        16 => (who, Follow { person: other }),
        17 => (who, StopFollowing),
        18 => (who, LeaveSeat),
        19 => (who, Sit { seat: seat(b) }),
        20 | 21 => (TELLER, Advance),
        22 => match vote {
            Some(nomination) => (TELLER, CloseVote { nomination }),
            None => (
                TELLER,
                Nominate {
                    nominator: seat(a),
                    nominee: seat(b),
                },
            ),
        },
        _ => match b % 3 {
            0 => (TELLER, Invite { person: other }),
            1 => (who, AnswerInvitation { accept: true }),
            _ => (who, StepDown),
        },
    }
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, cases: 200, ..ProptestConfig::default() })]

    #[test]
    fn everyone_is_in_one_place_and_sends_only_what_they_may(
        moves in proptest::collection::vec(any::<Move>(), 1..120),
    ) {
        let mut group = group();
        for one in moves {
            group.wait(i64::from(one.2) * 40);
            let table = &mut group.table;
            let (who, command) = command(table, one);
            match table.ask(who, &command, &[]) {
                Ok(session) => table.session = session,
                Err(Refusal::Warned(warnings)) => {
                    table.session = table.ask(who, &command, &warnings).unwrap();
                }
                Err(Refusal::Rejected(_)) => {}
            }
            let session = &table.session;
            let rooms = session.rooms();
            let night = session.game.is_night();
            for who in session.people.keys() {
                let (mut by_day, mut at_night) = (0, 0);
                for (room, people) in &rooms {
                    let Some(sends) = people.get(who) else { continue };
                    match room {
                        Room::Night(_) => at_night += 1,
                        _ => by_day += 1,
                    }
                    let speaks = session.part_of(*who) != Some(lots_core::part::Part::Spectator);
                    assert_eq!(sends.shown, speaks);
                    assert!(speaks || *sends == NOTHING);
                    assert!(!(night && *room == Room::Circle && sends.camera));
                    assert_eq!(sends.microphone, speaks);
                }
                assert_eq!(by_day, 1);
                assert!(at_night <= usize::from(night));
            }
            // A nomination calls everyone back when it opens, but people may leave again.
            if night {
                assert!(rooms.keys().all(|room| !matches!(room, Room::Place(_))));
            }
            for chat in &session.talks.chats {
                assert!(rooms[&Room::Place(*chat)].values().any(|sends| sends.shown));
            }
            let senders: BTreeSet<_> = session.talks.requests.iter().map(|one| one.from).collect();
            assert_eq!(senders.len(), session.talks.requests.len());
            let saved = serde_json::to_string(session).unwrap();
            assert_eq!(&serde_json::from_str::<lots_core::session::Session>(&saved).unwrap(), session);
            assert_eq!(Around { voice: true, ..table.around.clone() }, table.around);
        }
    }
}

#[test]
fn other_files_bring_their_own_locations() {
    let mut group = group();
    group.table.tell_as(
        group.ada,
        Command::GoTo {
            to: Some(group.mill),
        },
    );
    group
        .table
        .session
        .use_locations(&["The well".into(), "The barn".into()]);
    let talking = talking(&group.table, group.ada);
    let names: Vec<_> = talking
        .places
        .iter()
        .filter_map(|one| one.name.clone())
        .collect();
    assert_eq!(names, ["The well", "The barn"]);
    assert!(
        talking.you.at.is_none(),
        "whoever was in one is back in the circle"
    );
}

#[test]
fn whoever_loses_the_connection_in_a_chat_is_shown_in_the_circle_and_can_come_back() {
    let mut group = group();
    let (ada, ben, cleo) = (group.ada, group.ben, group.cleo);
    let chat = group.chat(ada, ben);
    let left = group.drop_out(ada);
    assert_eq!(group.shown_at(ada, ben), None);
    assert_eq!(group.shown_at(ada, TELLER), None);
    assert_eq!(group.shown_at(ben, cleo), Some(chat));
    assert_eq!(group.at(ben), Some(chat));
    // Their own place waits for them.
    assert_eq!(group.at(ada), Some(chat));
    assert_eq!(
        group.table.session.makes_way_at(&group.table.around),
        Some(left + PLACE_KEPT_MS)
    );
    assert!(!group.make_way(left + PLACE_KEPT_MS - 1));

    group.table.around.away.remove(&ada);
    assert_eq!(group.shown_at(ada, ben), Some(chat));
    assert_eq!(group.table.session.makes_way_at(&group.table.around), None);
    assert!(!group.make_way(left + PLACE_KEPT_MS));
}

#[test]
fn whoever_stays_away_from_a_chat_goes_back_to_the_circle() {
    let mut group = group();
    let (ada, ben, cleo) = (group.ada, group.ben, group.cleo);
    let chat = group.chat(ada, ben);
    let left = group.drop_out(ada);
    assert!(group.make_way(left + PLACE_KEPT_MS));
    group.table.around.away.remove(&ada);
    assert_eq!(group.at(ada), None);
    assert_eq!(group.at(ben), Some(chat));
    // Seats are kept for longer.
    assert!(matches!(
        group.table.session.part_of(ada),
        Some(lots_core::part::Part::Player { .. })
    ));

    // A chat whose people have all gone is gone too, and was hidden meanwhile.
    let left = group.drop_out(ben);
    assert!(
        talking(&group.table, cleo)
            .places
            .iter()
            .all(|one| one.id != chat)
    );
    assert!(group.make_way(left + PLACE_KEPT_MS));
    assert!(group.table.session.talks.chats.is_empty());
}

#[test]
fn a_location_is_kept_the_same_way() {
    let mut group = group();
    let (ada, ben) = (group.ada, group.ben);
    let mill = group.mill;
    group.go(ada, Some(mill));
    let left = group.drop_out(ada);
    assert_eq!(group.shown_at(ada, ben), None);
    assert!(
        talking(&group.table, ben)
            .places
            .iter()
            .any(|one| one.id == mill)
    );
    assert!(group.make_way(left + PLACE_KEPT_MS));
    assert_eq!(group.table.session.talks.places.get(&ada), None);
}

#[test]
fn a_night_chat_is_hidden_while_its_player_is_away_and_ends_after() {
    let mut group = group();
    let ada = group.ada;
    group.night();
    group.night_chat(ada);
    let left = group.drop_out(ada);
    assert!(talking(&group.table, TELLER).you.nights.is_empty());
    assert!(talking(&group.table, group.second).you.nights.is_empty());
    assert_eq!(talking(&group.table, ada).you.nights.len(), 1);
    assert!(group.make_way(left + PLACE_KEPT_MS));
    assert!(group.table.session.talks.nights.is_empty());
}

#[test]
fn a_storyteller_who_is_away_is_hidden_from_a_night_chat() {
    let mut group = group();
    let ada = group.ada;
    group.night();
    group.night_chat(ada);
    let left = group.drop_out(TELLER);
    let nights = talking(&group.table, ada).you.nights;
    assert!(nights[0].tellers.is_empty());
    assert!(talking(&group.table, group.second).you.nights.is_empty());
    assert!(group.make_way(left + PLACE_KEPT_MS));
    assert!(group.table.session.talks.nights.is_empty());
    // The storyteller keeps the game for longer.
    assert_eq!(
        group.table.session.part_of(TELLER),
        Some(lots_core::part::Part::Storyteller)
    );
}
