//! What the voice server is told, and which page is connected where, with a
//! recorder in place of LiveKit (FR-004, FR-006, FR-012 to FR-015, FR-019 to
//! FR-021 and FR-024 of specs/005-voice-and-video).

mod support;

use std::time::Duration;

use lots::voice::{Order, Removal};
use lots_types::sessions::command::{Command, Warning};
use lots_types::sessions::talk::Sends;
use lots_types::sessions::view::{Talking, View};
use lots_types::sessions::{Entry, Told, VoiceState};
use support::TestApp;
use support::live::{Live, asking};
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
const SILENT: Sends = Sends {
    microphone: false,
    ..SOUND
};

struct Group {
    app: TestApp,
    code: String,
    board: Live,
    bo: Live,
    cy: Live,
    dee: Live,
}

fn talking(live: &Live) -> Talking {
    let talking = match live.view.clone() {
        Some(View::Storyteller(board)) => board.talking,
        Some(View::Player(view)) => view.public.talking,
        Some(View::Spectator(view)) => view.public.talking,
        None => None,
    };
    talking.expect("a server with voice")
}

fn who(live: &Live) -> Uuid {
    talking(live).you.id
}

/// Where a page is told to be next.
async fn placed(live: &mut Live) -> (VoiceState, Option<Entry>, Option<Entry>) {
    loop {
        if let Some(Told::Voice {
            state, here, aside, ..
        }) = live.voices.pop_front()
        {
            return (state, here, aside);
        }
        live.next().await.unwrap();
    }
}

/// Goes where it is told to, and gives the name of that conversation.
async fn connect(live: &mut Live) -> String {
    let (state, here, aside) = placed(live).await;
    assert_eq!(state, VoiceState::Working);
    for entry in [&here, &aside].into_iter().flatten() {
        arrive(live, &entry.conversation).await;
    }
    aside.or(here).expect("somewhere to be").conversation
}

async fn arrive(live: &mut Live, conversation: &str) {
    let said = format!(r#"{{"voice":"arrived","conversation":"{conversation}"}}"#);
    live.send_text(&said).await;
}

async fn want_sound(live: &mut Live) -> String {
    live.send_text(r#"{"voice":"here"}"#).await;
    connect(live).await
}

/// A storyteller, two players and a spectator by day, all in the main circle.
async fn group() -> (Group, String) {
    let app = TestApp::start_with_voice().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(5).await;
    let mut others = Vec::new();
    for name in ["Bo", "Cy", "Dee"] {
        others.push(app.signed_in(name).await.open(&code).await);
    }
    let [mut bo, mut cy, dee] = others.try_into().ok().unwrap();
    bo.sit("P1").await;
    cy.sit("P2").await;
    let mut group = Group {
        app,
        code,
        board,
        bo,
        cy,
        dee,
    };
    let circle = want_sound(&mut group.board).await;
    for live in [&mut group.bo, &mut group.cy, &mut group.dee] {
        assert_eq!(want_sound(live).await, circle);
    }
    let people = [&group.board, &group.bo, &group.cy].map(who);
    for person in people {
        group.told(&Order::Allow(circle.clone(), person, ALL)).await;
    }
    (group, circle)
}

impl Group {
    fn orders(&self) -> Vec<Order> {
        self.app.voice.as_ref().unwrap().orders()
    }

    /// Waits until the voice server was told this.
    #[track_caller]
    fn told(&self, order: &Order) -> impl Future<Output = ()> {
        let caller = std::panic::Location::caller();
        let order = order.clone();
        async move {
            for _ in 0..250 {
                if self.orders().contains(&order) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            panic!("{caller}: never {order:?} in {:#?}", self.orders());
        }
    }

    async fn night(&mut self) {
        let characters = ["lampkeeper", "cook", "mapmaker", "bellringer", "saboteur"];
        let characters = characters.map(str::to_string).to_vec();
        self.insist(Command::ChooseCharacters { characters }).await;
        self.insist(Command::Deal).await;
        self.insist(Command::Advance).await;
    }

    async fn insist(&mut self, command: Command) -> Vec<Warning> {
        match self.board.ask(&asking(command.clone())).await {
            Told::Accepted { .. } => Vec::new(),
            Told::Warning { warnings, .. } => {
                self.board.insist(command, warnings.clone()).await;
                warnings
            }
            other => panic!("{command:?} led to {other:?}"),
        }
    }

    /// Brings Bo and the storyteller together at night, in a conversation that it
    /// gives the name of.
    async fn night_chat(&mut self) -> String {
        self.bo.tell(Command::AskForStoryteller).await;
        self.board
            .sees(|view| {
                matches!(view, View::Storyteller(board)
                if board.talking.as_ref().is_some_and(|one| !one.you.asks.is_empty()))
            })
            .await;
        let request = talking(&self.board).you.asks[0].id;
        let yes = Command::AnswerRequest { request, yes: true };
        self.board.tell(yes).await;
        let chat = connect(&mut self.bo).await;
        assert_eq!(connect(&mut self.board).await, chat);
        chat
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_voice_server_nobody_hears_of_one() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.send_text(r#"{"voice":"here"}"#).await;
    assert!(board.hears_nothing().await);
    assert!(board.board.talking.is_none());
    let reason = board.rejected(Command::CallBack).await;
    assert!(reason.contains("no voice"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn people_can_send_only_after_they_arrive() {
    let app = TestApp::start_with_voice().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.send_text(r#"{"voice":"here"}"#).await;
    let (_, here, aside) = placed(&mut board).await;
    let here = here.unwrap();
    assert!(aside.is_none() && here.shown);
    let recorder = app.voice.clone().unwrap();
    assert_eq!(recorder.orders(), [Order::Open(here.conversation.clone())]);
    // Somewhere else doesn't count.
    arrive(&mut board, "elsewhere").await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(recorder.orders().len(), 1);
    arrive(&mut board, &here.conversation).await;
    // Saying it again changes nothing.
    arrive(&mut board, &here.conversation).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let allowed = Order::Allow(here.conversation.clone(), who(&board), ALL);
    let opened = Order::Open(here.conversation.clone());
    assert_eq!(recorder.orders(), [opened, allowed]);
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_takes_people_out_of_where_they_were() {
    let (mut group, circle) = group().await;
    let spectator = who(&group.dee);
    let mill = talking(&group.bo).places[0].id;
    group.bo.tell(Command::GoTo { to: Some(mill) }).await;
    let (_, here, _) = placed(&mut group.bo).await;
    let there = here.unwrap().conversation;
    assert_ne!(there, circle);
    let left = Order::Remove(circle.clone(), who(&group.bo), Removal::Moved);
    // First they have to be there, or have had the time for it.
    assert!(!group.orders().contains(&left));
    arrive(&mut group.bo, &there).await;
    group.told(&left).await;
    group
        .told(&Order::Allow(there.clone(), who(&group.bo), ALL))
        .await;
    // A spectator listens unseen, and is never let speak.
    group.dee.tell(Command::GoTo { to: Some(mill) }).await;
    let (_, here, _) = placed(&mut group.dee).await;
    assert!(!here.unwrap().shown);
    group
        .told(&Order::Remove(circle, spectator, Removal::Moved))
        .await;
    // The last one out closes it.
    group.bo.tell(Command::GoTo { to: None }).await;
    group.dee.tell(Command::GoTo { to: None }).await;
    group.told(&Order::Close(there)).await;
    let speaks = |one: &Order| matches!(one, Order::Allow(_, who, _) if *who == spectator);
    assert!(!group.orders().iter().any(speaks));
}

#[tokio::test(flavor = "multi_thread")]
async fn night_stops_cameras_and_a_night_chat_gives_the_circle_nothing_away() {
    let (mut group, circle) = group().await;
    let mill = talking(&group.bo).places[0].id;
    group.cy.tell(Command::GoTo { to: Some(mill) }).await;
    let away = connect(&mut group.cy).await;
    group.night().await;
    assert_eq!(connect(&mut group.cy).await, circle);
    group.told(&Order::Close(away)).await;
    for person in [&group.board, &group.bo].map(who) {
        group
            .told(&Order::Allow(circle.clone(), person, SOUND))
            .await;
    }
    group
        .told(&Order::Allow(circle.clone(), who(&group.cy), SOUND))
        .await;

    for live in [&mut group.cy, &mut group.dee] {
        while !live.hears_nothing().await {}
    }
    let before = group.orders().len();
    let heard = (group.cy.heard.len(), group.dee.heard.len());
    let chat = group.night_chat().await;
    assert_ne!(chat, circle);
    for person in [&group.board, &group.bo].map(who) {
        group.told(&Order::Allow(chat.clone(), person, ALL)).await;
    }
    group.bo.tell(Command::LeaveNightChat).await;
    group.told(&Order::Close(chat)).await;
    let about_the_circle = |one: &Order| match one {
        Order::Open(name) | Order::Close(name) => *name == circle,
        Order::Allow(name, ..) | Order::Remove(name, ..) => *name == circle,
    };
    let orders = group.orders();
    assert!(!orders[before..].iter().any(about_the_circle));
    assert!(group.cy.hears_nothing().await && group.dee.hears_nothing().await);
    assert_eq!(heard, (group.cy.heard.len(), group.dee.heard.len()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_night_chat_is_closed_before_the_day_is_announced() {
    let (mut group, circle) = group().await;
    group.night().await;
    let chat = group.night_chat().await;
    let warnings = group.insist(Command::Advance).await;
    assert!(matches!(warnings[..], [Warning::NightChats { .. }]));
    // The answer comes after the view, so by now it is closed.
    assert!(group.orders().contains(&Order::Close(chat)));
    let (_, here, aside) = placed(&mut group.bo).await;
    assert_eq!(here.unwrap().conversation, circle);
    assert!(aside.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_day_comes_even_if_the_voice_server_doesnt_answer() {
    let (mut group, _) = group().await;
    group.night().await;
    group.night_chat().await;
    group.app.voice.as_ref().unwrap().set_down(true);
    group.insist(Command::Advance).await;
    // It is closed as soon as that is possible.
    let before = group.orders().len();
    group.app.voice.as_ref().unwrap().set_down(false);
    for _ in 0..250 {
        let closed = |one: &Order| matches!(one, Order::Close(_));
        if group.orders()[before..].iter().any(closed) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the chat is still open");
}

#[tokio::test(flavor = "multi_thread")]
async fn losing_a_seat_stops_someone_at_once() {
    let (mut group, circle) = group().await;
    let cy = who(&group.cy);
    let seat = group.cy.seat_of_mine();
    group.board.tell(Command::FreeSeat { seat }).await;
    group
        .told(&Order::Allow(
            circle.clone(),
            cy,
            Sends {
                camera: false,
                ..SILENT
            },
        ))
        .await;
    // From now on, nobody sees that they are there.
    let (_, here, _) = placed(&mut group.cy).await;
    let here = here.unwrap();
    assert!(!here.shown);
    assert_eq!(here.conversation, circle);
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_is_removed_or_signed_out_is_taken_out() {
    let (mut group, circle) = group().await;
    let (bo, cy) = (who(&group.bo), who(&group.cy));
    group.board.tell(Command::RemovePerson { person: bo }).await;
    group
        .told(&Order::Remove(circle.clone(), bo, Removal::ForGood))
        .await;
    drop(group.cy);
    let left = Order::Remove(circle, cy, Removal::Moved);
    let recorder = group.app.voice.clone().unwrap();
    for _ in 0..250 {
        if recorder.orders().contains(&left) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("still there");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_that_wanted_it_last_has_the_sound() {
    let (mut group, circle) = group().await;
    let phone = group.app.signed_in("Eve").await;
    let mut first = phone.open(&group.code).await;
    assert_eq!(want_sound(&mut first).await, circle);
    let mut second = phone.open(&group.code).await;
    assert_eq!(want_sound(&mut second).await, circle);
    let (state, here, _) = placed(&mut first).await;
    assert_eq!((state, here), (VoiceState::Elsewhere, None));
    assert_eq!(want_sound(&mut first).await, circle);
    assert_eq!(placed(&mut second).await.0, VoiceState::Elsewhere);
    // Closing one gives it back to the other.
    first.leave().await;
    assert_eq!(connect(&mut second).await, circle);
    group.board.tell(Command::AddEmptySeat).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_connection_gets_another_pass() {
    let (mut group, circle) = group().await;
    let lost = format!(r#"{{"voice":"lost","conversation":"{circle}"}}"#);
    let opened = |group: &Group| {
        let orders = group.orders();
        let opened = Order::Open(circle.clone());
        orders.iter().filter(|one| **one == opened).count()
    };
    let before = opened(&group);
    group.bo.send_text(&lost).await;
    assert_eq!(connect(&mut group.bo).await, circle);
    assert!(opened(&group) > before);
    // Nobody else has to do anything.
    assert!(group.cy.hears_nothing().await);

    // While the voice server is away, the game goes on.
    let recorder = group.app.voice.clone().unwrap();
    recorder.set_down(true);
    group.bo.send_text(&lost).await;
    let (state, here, _) = placed(&mut group.bo).await;
    assert_eq!((state, here), (VoiceState::Missing, None));
    group.board.tell(Command::AddEmptySeat).await;
    recorder.set_down(false);
    assert_eq!(connect(&mut group.bo).await, circle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pass_is_taken_back_even_if_the_voice_server_was_too_slow_to_see_it_used() {
    let (mut group, circle) = group().await;
    let mill = talking(&group.bo).places[0].id;
    group.cy.tell(Command::GoTo { to: Some(mill) }).await;
    let there = connect(&mut group.cy).await;
    assert_ne!(there, circle);
    group
        .told(&Order::Allow(there.clone(), who(&group.cy), ALL))
        .await;
    // While the voice server is slow to answer for someone else, one more comes
    // and goes again before it heard of them.
    group
        .app
        .voice
        .as_ref()
        .unwrap()
        .set_slow(Some(Duration::from_millis(700)));
    group.dee.tell(Command::GoTo { to: Some(mill) }).await;
    connect(&mut group.dee).await;
    let bo = who(&group.bo);
    group.bo.tell(Command::GoTo { to: Some(mill) }).await;
    let (_, here, _) = placed(&mut group.bo).await;
    assert_eq!(here.unwrap().conversation, there);
    group.bo.tell(Command::GoTo { to: None }).await;
    let taken_back =
        |one: &Order| matches!(one, Order::Remove(name, who, _) if *name == there && *who == bo);
    for _ in 0..200 {
        if group.orders().iter().any(taken_back) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("their pass still works: {:#?}", group.orders());
}
