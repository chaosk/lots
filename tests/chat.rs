//! What spectators write, and who receives it (User Story 8, FR-036, FR-037),
//! and how storytellers like their votes (FR-017).

mod support;

use chrono::Duration;
use lots_types::ErrorCode;
use lots_types::sessions::command::{Command, Warning};
use lots_types::sessions::view::View;
use lots_types::sessions::{NewMessage, Said, Told, VoteSettings};
use serde_json::json;
use support::live::Live;
use support::{TestApp, error, refused};
use uuid::Uuid;

async fn say(live: &mut Live, text: &str) -> Told {
    let id = Uuid::now_v7();
    say_again(live, id, text).await
}

async fn say_again(live: &mut Live, id: Uuid, text: &str) -> Told {
    let said = Said::Chat(NewMessage {
        id,
        chat: text.into(),
    });
    live.send_text(&serde_json::to_string(&said).unwrap()).await;
    loop {
        match live.next().await.unwrap() {
            Told::View { .. } | Told::Chat { .. } => {}
            answer => return answer,
        }
    }
}

fn texts(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| one.to_string()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn spectators_and_storytellers_talk_and_players_hear_nothing() {
    let app = TestApp::start().await;
    let (ada, bo, cy, dee) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
        app.signed_in("Dee").await,
    );
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(2).await;
    let mut player = bo.open(&code).await;
    let mut spectator = cy.open(&code).await;
    player.sit("P1").await;
    while !player.hears_nothing().await {}
    let silent = player.heard.len();

    assert!(matches!(
        say(&mut spectator, " Who is it? ").await,
        Told::Accepted { .. }
    ));
    assert_eq!(board.hears().await, (false, texts(&["Who is it?"])));
    assert!(matches!(
        say(&mut board, "Not telling").await,
        Told::Accepted { .. }
    ));
    assert_eq!(spectator.hears().await.1, ["Who is it?"]);
    assert_eq!(spectator.hears().await.1, ["Not telling"]);
    let answer = say(&mut player, "Hello?").await;
    assert!(matches!(answer, Told::Rejected { .. }));
    assert!(spectator.hears_nothing().await);
    assert!(player.hears_nothing().await);
    assert_eq!(player.heard.len(), silent + 1, "only the refusal");

    // Whoever comes later reads the last five minutes, storytellers everything.
    app.advance(Duration::minutes(4));
    say(&mut spectator, "Still here").await;
    app.advance(Duration::minutes(2));
    let mut late = dee.open(&code).await;
    assert_eq!(late.hears().await, (true, texts(&["Still here"])));
    let mut tablet = ada.open(&code).await;
    assert_eq!(
        tablet.hears().await.1,
        ["Who is it?", "Not telling", "Still here"]
    );
    // Leaving a seat opens it, and sitting down closes it.
    player.tell(Command::LeaveSeat).await;
    assert_eq!(player.hears().await.1, ["Still here"]);
    late.sit("P2").await;
    say(&mut spectator, "Good luck").await;
    assert!(late.heard.iter().all(|text| !text.contains("Good luck")));
    while !late.hears_nothing().await {}
    assert!(late.heard.iter().all(|text| !text.contains("Good luck")));
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_are_limited_and_end_with_the_game() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.play_to_day().await;
    let mut there = bo.open(&code).await;
    for bad in ["", "   ", "a\u{7}b", &"x".repeat(501)] {
        assert!(matches!(say(&mut there, bad).await, Told::Rejected { .. }));
    }
    // One sent twice counts once.
    let id = Uuid::now_v7();
    for _ in 0..2 {
        let answer = say_again(&mut there, id, &"\u{e9}".repeat(500)).await;
        assert!(matches!(answer, Told::Accepted { .. }));
    }
    assert_eq!(board.hears().await.1.len(), 1);
    for _ in 0..7 {
        assert!(matches!(say(&mut there, "Hm").await, Told::Accepted { .. }));
    }
    let answer = say(&mut there, "Hm").await;
    assert!(matches!(answer, Told::Rejected { reason, .. } if reason.contains("Wait")));
    app.advance(Duration::seconds(16));
    assert!(matches!(say(&mut there, "Hm").await, Told::Accepted { .. }));

    board
        .insist(Command::StartAnotherGame, vec![Warning::ClearsGame])
        .await;
    there
        .sees(|view| matches!(view, View::Spectator(view) if view.public.number == 2))
        .await;
    while there.hears().await != (true, Vec::new()) {}
    let mut again = ada.open(&code).await;
    assert!(again.hears_nothing().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn vote_settings_stay_with_the_account() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let path = "/api/me/vote-settings";
    let show = async |one: &support::Browser| -> VoteSettings {
        one.get(path).await.json().await.unwrap()
    };
    assert_eq!(show(&ada).await, VoteSettings::default());
    let slower = VoteSettings {
        per_seat_ms: 1_500,
        countdown: false,
    };
    assert_eq!(ada.patch(path, &slower).await.status(), 200);
    assert_eq!(show(&ada).await, slower);
    assert_eq!(show(&bo).await, VoteSettings::default());
    for bad in [json!({ "perSeatMs": 100, "countdown": true }), json!({})] {
        refused(
            422,
            ErrorCode::InvalidRequest,
            error(ada.patch(path, &bad).await).await,
        );
    }
    assert_eq!(show(&ada).await, slower);
}
