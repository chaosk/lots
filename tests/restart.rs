//! Crashes, and how long games are kept (FR-020, FR-044, SC-003).

mod support;

use jiff::SignedDuration;
use lots::sessions::sweep;
use lots_types::sessions::command::{Command, Says};
use lots_types::sessions::{SessionSummary, Told};
use support::live::asking;
use support::{Browser, TestApp};

async fn kept(app: &TestApp, browser: &Browser, session: &str) -> bool {
    sweep::remove_abandoned(app.web()).await.unwrap();
    let sessions: Vec<SessionSummary> = browser.get("/api/sessions").await.json().await.unwrap();
    sessions.iter().any(|one| one.code == session)
}

/// Waits until the server has noticed that a board was closed.
async fn gone(app: &TestApp, browser: &Browser) {
    for _ in 0..200 {
        let sessions: Vec<SessionSummary> =
            browser.get("/api/sessions").await.json().await.unwrap();
        if sessions.iter().all(|session| session.deleted_at.is_some()) {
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
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    board.play_to_day().await;
    let (one, two) = (board.seat("P1").id, board.seat("P2").id);
    board
        .tell(Command::Nominate {
            nominator: one,
            nominee: two,
        })
        .await;
    for round in 0..20 {
        let seat = board.board.seats[round % 8].id;
        let asked = asking(Command::AddReminder {
            seat,
            says: Says::Custom {
                text: format!("Round {round}"),
            },
            cause: false,
            duplicates: false,
        });
        assert!(matches!(board.ask(&asked).await, Told::Accepted { .. }));
        let confirmed = board.board.clone();
        app.crash();
        app.start_again().await;
        board = ada.open(&session).await;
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
    let session = ada.start_session().await;
    let board = ada.open(&session).await;
    app.advance(SignedDuration::from_hours(5));
    assert!(kept(&app, &ada, &session).await, "someone is there");
    board.leave().await;
    gone(&app, &ada).await;
    app.advance(SignedDuration::from_mins(14));
    assert!(kept(&app, &ada, &session).await);
    // Coming back in time keeps it, and leaving again starts afresh.
    ada.open(&session).await.leave().await;
    gone(&app, &ada).await;
    app.advance(SignedDuration::from_mins(14));
    assert!(kept(&app, &ada, &session).await);
    app.advance(SignedDuration::from_mins(2));
    assert!(!kept(&app, &ada, &session).await);
    assert_eq!(ada.enter(&session).await.status(), 404);
    // The library stays.
    let packs: Vec<serde_json::Value> = ada.get("/api/packs").await.json().await.unwrap();
    assert_eq!(packs.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_open_board_is_enough() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let (first, mut second) = (ada.open(&session).await, ada.open(&session).await);
    first.leave().await;
    second.seat_players(1).await;
    app.advance(SignedDuration::from_mins(20));
    assert!(kept(&app, &ada, &session).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_never_opened_goes_too() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    app.advance(SignedDuration::from_mins(16));
    assert!(!kept(&app, &ada, &session).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_keeps_a_countdown_that_is_running() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    ada.open(&session).await.leave().await;
    gone(&app, &ada).await;
    app.advance(SignedDuration::from_mins(10));
    app.crash();
    app.start_again().await;
    app.advance(SignedDuration::from_mins(4));
    assert!(kept(&app, &ada, &session).await);
    app.advance(SignedDuration::from_mins(2));
    assert!(!kept(&app, &ada, &session).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_starts_the_countdown_for_open_boards() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let _board = ada.open(&session).await;
    app.advance(SignedDuration::from_hours(2));
    app.crash();
    app.start_again().await;
    app.advance(SignedDuration::from_mins(14));
    assert!(kept(&app, &ada, &session).await);
    app.advance(SignedDuration::from_mins(2));
    assert!(!kept(&app, &ada, &session).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_goes_in_the_first_minute_after_a_restart() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    app.crash();
    app.advance(SignedDuration::from_hours(3));
    app.start_again().await;
    app.advance(SignedDuration::from_secs(50));
    assert!(kept(&app, &ada, &session).await);
    app.advance(SignedDuration::from_secs(20));
    assert!(!kept(&app, &ada, &session).await);
}
