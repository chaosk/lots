//! Sessions for a game at a table (specs/009-in-person-play).

mod support;

use jiff::SignedDuration;
use lots::sessions::sweep;
use lots_types::ErrorCode;
use lots_types::sessions::SessionSummary;
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use serde_json::json;
use support::{Browser, TestApp, error, refused};
use uuid::Uuid;

/// Creates a session in person with the example files, and gives its code.
async fn at_a_table(browser: &Browser) -> String {
    let files = browser.import().await;
    let code = format!("table-{}", Uuid::now_v7().simple());
    let body = json!({ "code": code, "inPerson": true });
    let created = browser.post("/api/sessions", &body).await;
    assert_eq!(created.status(), 200);
    let created: SessionSummary = created.json().await.unwrap();
    assert!(created.in_person);
    let path = format!("{}/content", browser.session(&code).await);
    assert_eq!(browser.put(&path, &files).await.status(), 204);
    code
}

async fn listed(app: &TestApp, browser: &Browser, code: &str) -> Option<SessionSummary> {
    sweep::remove_abandoned(app.web()).await.unwrap();
    let sessions: Vec<SessionSummary> = browser.get("/api/sessions").await.json().await.unwrap();
    sessions.into_iter().find(|one| one.code == code)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_at_a_table_is_kept_until_it_is_deleted() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = at_a_table(&ada).await;
    // FR-006: never opened, opened and left, and after a restart.
    app.advance(SignedDuration::from_hours(2));
    let summary = listed(&app, &ada, &code).await.unwrap();
    assert!(summary.in_person);
    assert_eq!(summary.deleted_at, None);
    ada.open(&code).await.leave().await;
    app.advance(SignedDuration::from_hours(30));
    assert!(listed(&app, &ada, &code).await.is_some());
    app.crash();
    app.start_again().await;
    app.advance(SignedDuration::from_hours(30));
    let summary = listed(&app, &ada, &code).await.unwrap();
    assert_eq!(summary.deleted_at, None);
    // A remote one still goes.
    let remote = ada.start_session().await;
    app.advance(SignedDuration::from_mins(16));
    assert!(listed(&app, &ada, &remote).await.is_none());
    assert!(listed(&app, &ada, &code).await.is_some());

    let id = ada.session(&code).await;
    assert_eq!(ada.delete(&id).await.status(), 204);
    assert!(listed(&app, &ada, &code).await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_else_comes_into_a_game_at_a_table() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let bo = app.signed_in("Bo").await;
    let code = at_a_table(&ada).await;
    // FR-002: the code answers as a wrong one does.
    let real = error(bo.enter(&code).await).await;
    let made_up = error(bo.enter("made-up-code").await).await;
    assert_eq!(real, made_up);
    refused(404, ErrorCode::NotFound, real);
    assert_eq!(ada.enter(&code).await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_at_a_table_runs_without_votes_or_talk() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = at_a_table(&ada).await;
    let mut board = ada.open(&code).await;
    assert!(board.board.in_person);
    // FR-005: names, characters, the night and the day as in 002.
    board.seat_players(8).await;
    board.deal_to_day().await;
    assert!(matches!(board.board.phase, Phase::Day { .. }));
    let [one, two] = [0, 1].map(|at| board.board.seats[at].id);
    // FR-004, and no talk.
    let nominate = Command::Nominate {
        nominator: one,
        nominee: two,
    };
    board.rejected(nominate).await;
    assert!(board.board.votes.is_empty());
    board.tell(Command::MarkDeath { seat: two }).await;
    assert!(board.board.seats[1].dead);
    board.tell(Command::Advance).await;
    assert!(matches!(board.board.phase, Phase::Night { .. }));

    // A remote one is as before.
    let remote = ada.start_session().await;
    let remote = ada.open(&remote).await;
    assert!(!remote.board.in_person);
}
