//! Crashes, and how long games are kept (FR-020, FR-044, SC-003).

mod support;

use chrono::Duration;
use lots::rooms::sweep;
use lots_types::rooms::command::Command;
use lots_types::rooms::{RoomSummary, Told};
use support::live::asking;
use support::{Browser, TestApp};

async fn kept(app: &TestApp, browser: &Browser, room: &str) -> bool {
    sweep::remove_abandoned(app.web()).await.unwrap();
    let rooms: Vec<RoomSummary> = browser.get("/api/rooms").await.json().await.unwrap();
    rooms.iter().any(|one| one.code == room)
}

/// Waits until the server has noticed that a board was closed.
async fn gone(app: &TestApp, browser: &Browser) {
    for _ in 0..200 {
        let rooms: Vec<RoomSummary> = browser.get("/api/rooms").await.json().await.unwrap();
        if rooms.iter().all(|room| room.deleted_at.is_some()) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let _ = app;
    panic!("the board still counts as open");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_confirmed_is_lost_in_twenty_crashes() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    let mut board = ada.open(&room).await;
    board.play_to_day().await;
    let (one, two) = (board.seat("P1").id, board.seat("P2").id);
    board
        .tell(Command::Nominate {
            nominator: one,
            nominee: two,
        })
        .await;
    let nomination = board.board.votes[0].id;
    for round in 0..20 {
        let seat = board.board.seats[round % 8].id;
        let voted = round < 8;
        let asked = asking(Command::SetVoter {
            nomination,
            seat,
            voted,
        });
        assert!(matches!(board.ask(&asked).await, Told::Accepted { .. }));
        let confirmed = board.board.clone();
        app.crash();
        app.start_again().await;
        board = ada.open(&room).await;
        assert_eq!(board.board, confirmed, "round {round}");
        // Sent again because the answer might have been lost: still once.
        board.ask(&asked).await;
        assert_eq!(board.board, confirmed);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_goes_fifteen_minutes_after_its_storyteller() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    let board = ada.open(&room).await;
    app.advance(Duration::hours(5));
    assert!(kept(&app, &ada, &room).await, "someone is there");
    board.leave().await;
    gone(&app, &ada).await;
    app.advance(Duration::minutes(14));
    assert!(kept(&app, &ada, &room).await);
    // Coming back in time keeps it, and leaving again starts afresh.
    ada.open(&room).await.leave().await;
    gone(&app, &ada).await;
    app.advance(Duration::minutes(14));
    assert!(kept(&app, &ada, &room).await);
    app.advance(Duration::minutes(2));
    assert!(!kept(&app, &ada, &room).await);
    assert_eq!(ada.cannot_open(&room).await, 404);
    // The library stays.
    let packs: Vec<serde_json::Value> = ada.get("/api/packs").await.json().await.unwrap();
    assert_eq!(packs.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_open_board_is_enough() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    let (first, mut second) = (ada.open(&room).await, ada.open(&room).await);
    first.leave().await;
    second.seat_players(1).await;
    app.advance(Duration::minutes(20));
    assert!(kept(&app, &ada, &room).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_never_opened_goes_too() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    app.advance(Duration::minutes(16));
    assert!(!kept(&app, &ada, &room).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_keeps_a_countdown_that_is_running() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    ada.open(&room).await.leave().await;
    gone(&app, &ada).await;
    app.advance(Duration::minutes(10));
    app.crash();
    app.start_again().await;
    app.advance(Duration::minutes(4));
    assert!(kept(&app, &ada, &room).await);
    app.advance(Duration::minutes(2));
    assert!(!kept(&app, &ada, &room).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_starts_the_countdown_for_open_boards() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    let _board = ada.open(&room).await;
    app.advance(Duration::hours(2));
    app.crash();
    app.start_again().await;
    app.advance(Duration::minutes(14));
    assert!(kept(&app, &ada, &room).await);
    app.advance(Duration::minutes(2));
    assert!(!kept(&app, &ada, &room).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_goes_in_the_first_minute_after_a_restart() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    app.crash();
    app.advance(Duration::hours(3));
    app.start_again().await;
    app.advance(Duration::seconds(50));
    assert!(kept(&app, &ada, &room).await);
    app.advance(Duration::seconds(20));
    assert!(!kept(&app, &ada, &room).await);
}
