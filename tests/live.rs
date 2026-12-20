//! The live board: commands, views, and closing when someone loses access
//! (FR-020, FR-042, FR-043).

mod support;

use std::time::{Duration, Instant};

use lots_types::sessions::command::{Command, Warning};
use lots_types::sessions::{Told, closed};
use serde_json::json;
use support::TestApp;
use support::live::asking;
use uuid::Uuid;

fn add(name: &str) -> Command {
    Command::AddSeat {
        name: name.into(),
        to: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_are_confirmed_and_shown_on_every_board() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut laptop = ada.open(&session).await;
    let mut tablet = ada.open(&session).await;
    laptop.tell(add("Bo")).await;
    // After the first view, only what changed is sent.
    assert!(matches!(tablet.next().await, Ok(Told::Changes { .. })));
    assert_eq!(tablet.seat("Bo"), laptop.seat("Bo"));
    assert_eq!(tablet.view, laptop.view);

    // Rejected, or only warned about: nothing changes, so nothing is sent.
    let answer = laptop.ask(&asking(add(" "))).await;
    assert!(matches!(answer, Told::Rejected { reason, .. } if reason.contains("name")));
    let answer = laptop.ask(&asking(Command::ClearSeats)).await;
    assert!(matches!(answer, Told::Warning { warnings, .. } if warnings == [Warning::ClearsSeats]));
    assert!(tablet.hears_nothing().await);
    assert_eq!(laptop.board.seats.len(), 1);
    laptop
        .insist(Command::ClearSeats, vec![Warning::ClearsSeats])
        .await;
    assert!(matches!(tablet.next().await, Ok(Told::Changes { .. })));
    assert!(tablet.board.seats.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn views_are_counted_on_each_connection() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut first = ada.open(&session).await;
    first.seat_players(4).await;
    assert_eq!(first.number, 5);
    // `open` and `next` check that a connection counts 1, 2, 3 and so on.
    let mut second = ada.open(&session).await;
    assert_eq!(second.number, 1);
    second.tell(add("P5")).await;
    assert_eq!(second.number, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_command_counts_once() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    let asked = asking(add("Bo"));
    for _ in 0..3 {
        assert_eq!(
            board.ask(&asked).await,
            Told::Accepted {
                command_id: asked.command_id
            }
        );
    }
    assert_eq!(board.board.seats.len(), 1);
    // Also from another connection, after the game was put away and reopened.
    board.leave().await;
    let mut board = ada.open(&session).await;
    board.ask(&asked).await;
    assert_eq!(board.board.seats.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn nonsense_closes_nothing_but_its_own_connection() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    let mut other = ada.open(&session).await;
    other.send_text("{\"command\": \"explode\"}").await;
    other.closes().await;
    board.tell(add("Bo")).await;
    let mut other = ada.open(&session).await;
    other.send_text(&"x".repeat(200_000)).await;
    other.closes().await;
    board.tell(add("Cy")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_closes_boards_within_five_seconds() {
    let app = TestApp::start().await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    let elsewhere = app.browser();
    app.email_sign_in(&elsewhere, "ada@example.com").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    let mut stays = elsewhere.open(&session).await;
    let asked = Instant::now();
    assert_eq!(ada.post("/api/auth/sign-out", &()).await.status(), 204);
    assert_eq!(board.closes().await, closed::SIGNED_OUT);
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "{:?}",
        asked.elapsed()
    );
    // Another of their devices is still signed in.
    stays.tell(add("Bo")).await;
    // Signing that one out from here works the same way.
    assert_eq!(elsewhere.delete("/api/me/devices").await.status(), 204);
    assert_eq!(stays.closes().await, closed::SIGNED_OUT);
}

#[tokio::test(flavor = "multi_thread")]
async fn blocking_and_deleting_an_account_close_its_boards() {
    let app = TestApp::start().await;
    let (ada, ada_id) = app.member("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let (admin, _) = app.admin("Cy", "cy@example.com").await;
    let (hers, theirs) = (ada.start_session().await, bo.start_session().await);
    let (mut ada_board, mut bo_board) = (ada.open(&hers).await, bo.open(&theirs).await);

    let asked = Instant::now();
    let path = format!("/api/admin/accounts/{ada_id}");
    assert_eq!(
        admin
            .patch(&path, &json!({ "blocked": true }))
            .await
            .status(),
        200
    );
    assert_eq!(ada_board.closes().await, closed::SIGNED_OUT);
    assert!(asked.elapsed() < Duration::from_secs(5));
    bo_board.tell(add("Still here")).await;

    assert_eq!(bo.delete("/api/me").await.status(), 204);
    let code = bo_board.closes().await;
    assert!([closed::SIGNED_OUT, closed::GONE].contains(&code), "{code}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missed_notice_still_closes_the_board() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    // Signs the device out without anyone being told.
    use diesel_async::SimpleAsyncConnection;
    app.db()
        .await
        .batch_execute("ALTER TABLE devices DISABLE TRIGGER ALL; DELETE FROM devices")
        .await
        .unwrap();
    let asked = Instant::now();
    board.send(&asking(add("Too late"))).await;
    assert_eq!(board.closes().await, closed::SIGNED_OUT);
    assert!(board.board.seats.is_empty());
    assert!(asked.elapsed() < Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_idle_board_notices_a_missed_notice_too() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    use diesel_async::SimpleAsyncConnection;
    app.db()
        .await
        .batch_execute("ALTER TABLE devices DISABLE TRIGGER ALL; DELETE FROM devices")
        .await
        .unwrap();
    let asked = Instant::now();
    assert_eq!(board.closes().await, closed::SIGNED_OUT);
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "{:?}",
        asked.elapsed()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_writer_is_refused() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    board.tell(add("Bo")).await;
    // Another server saved this game in the meantime.
    use diesel_async::SimpleAsyncConnection;
    app.db()
        .await
        .batch_execute(
            "UPDATE sessions SET version = version + 1, state = replace(state, '\"Bo\"', '\"Dee\"')",
        )
        .await
        .unwrap();
    board.send(&asking(add("Cy"))).await;
    assert_eq!(board.closes().await, closed::RECONNECT);
    let board = ada.open(&session).await;
    let names: Vec<_> = board
        .board
        .seats
        .iter()
        .map(|seat| seat.name.as_str())
        .collect();
    assert_eq!(names, ["Dee"], "their change stays, and ours had no effect");
    let _ = Uuid::nil();
}
