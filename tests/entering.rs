//! Getting into a session, and being kept out (User Story 1, FR-001 to FR-006).

mod support;

use chrono::Duration;
use lots_types::ErrorCode;
use lots_types::sessions::command::Command;
use lots_types::sessions::part::Part;
use lots_types::sessions::view::{Sitter, View};
use lots_types::sessions::{SessionSummary, closed};
use serde_json::json;
use support::{Browser, TestApp, error, refused};

async fn sessions(browser: &Browser) -> Vec<SessionSummary> {
    browser.get("/api/sessions").await.json().await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn people_enter_by_code_and_sit_down() {
    let app = TestApp::start().await;
    let (ada, bo, cy) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
    );
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(5).await;

    let mut bo_there = bo.open(&format!(" {} ", code.to_uppercase())).await;
    let mut cy_there = cy.open(&code).await;
    assert_eq!(bo_there.spectator().public.seats.len(), 5);
    bo_there.sit("P1").await;
    assert_eq!(bo_there.player().public.seats[0].name, "Bo");
    cy_there
        .sees(|view| matches!(view, View::Spectator(view) if view.public.seats[0].sitter == Sitter::Here))
        .await;
    let seat = cy_there.public().seats[0].id;
    let reason = cy_there.rejected(Command::Sit { seat }).await;
    assert_eq!(reason, "Someone else sits there.");
    assert!(cy_there.rejected(Command::Advance).await.contains("can't"));

    // The storyteller sees who they are by name.
    board
        .sees(|view| {
            let View::Storyteller(board) = view else {
                return false;
            };
            let people = &board.managing.as_ref().unwrap().people;
            let names: Vec<_> = people.iter().map(|one| one.name.as_str()).collect();
            names == ["Ada", "Bo", "Cy"] && matches!(people[1].part, Part::Player { .. })
        })
        .await;

    // Everyone finds it among their own sessions.
    let listed = sessions(&bo).await;
    assert_eq!((listed.len(), &listed[0].code), (1, &code));
    assert!(matches!(listed[0].part, Part::Player { .. }) && !listed[0].owner);
    assert!(sessions(&ada).await[0].owner);
    // Only its owner can delete it, and only a storyteller change it.
    let session = bo.session(&code).await;
    let files = bo.import().await;
    let other = json!({ "code": "mine-now" });
    for response in [
        bo.delete(&session).await,
        bo.patch(&session, &other).await,
        bo.put(&format!("{session}/content"), &files).await,
    ] {
        refused(404, ErrorCode::NotFound, error(response).await);
    }
    assert_eq!(bo.get(&format!("{session}/content")).await.status(), 200);
    assert_eq!(ada.delete(&session).await.status(), 204);
    assert_eq!(bo_there.closes().await, closed::GONE);
    assert!(sessions(&bo).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_people_never_share_a_seat() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(1).await;
    let seat = board.board.seats[0].id;
    let mut there = Vec::new();
    for number in 0..6 {
        let one = app.signed_in(&format!("Guest {number}")).await;
        there.push(one.open(&code).await);
    }
    let tries = there.iter_mut().map(|one| async move {
        let asked = support::live::asking(Command::Sit { seat });
        let answer = one.ask(&asked).await;
        matches!(answer, lots_types::sessions::Told::Accepted { .. })
    });
    let answers = futures_util::future::join_all(tries).await;
    assert_eq!(answers.iter().filter(|sat| **sat).count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_session_lets_only_its_own_people_back() {
    let app = TestApp::start().await;
    let (ada, bo, cy) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
    );
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    let there = bo.open(&code).await;
    board.tell(Command::Lock { locked: true }).await;
    refused(
        403,
        ErrorCode::SessionLocked,
        error(cy.enter(&code).await).await,
    );
    assert!(sessions(&cy).await.is_empty());
    there.leave().await;
    bo.open(&code).await;
    board.tell(Command::Lock { locked: false }).await;
    cy.open(&code).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_removed_is_told_and_stays_out() {
    let app = TestApp::start().await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    let (bo, bo_id) = app.member("Bo", "bo@example.com").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    let mut there = bo.open(&code).await;
    let session = bo.session(&code).await;
    board.tell(Command::RemovePerson { person: bo_id }).await;
    assert_eq!(there.closes().await, closed::REMOVED);
    let refusal = error(bo.enter(&code).await).await;
    refused(403, ErrorCode::RemovedFromSession, refusal);
    assert_eq!(bo.cannot_open(&session).await, 404);
    assert!(sessions(&bo).await.is_empty());
    board.tell(Command::LetBackIn { person: bo_id }).await;
    bo.open(&code).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn another_code_ends_the_old_one() {
    let app = TestApp::start().await;
    let (ada, bo, cy) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
    );
    let code = ada.start_session().await;
    cy.create("cys-session").await;
    let mut board = ada.open(&code).await;
    let mut there = bo.open(&code).await;
    let session = ada.session(&code).await;
    let change = async |code: &str| ada.patch(&session, &json!({ "code": code })).await;
    refused(
        409,
        ErrorCode::CodeTaken,
        error(change("cys-session").await).await,
    );
    refused(
        422,
        ErrorCode::InvalidRequest,
        error(change("no").await).await,
    );
    assert_eq!(change("Our Table").await.status(), 204);
    // Everyone there learns it and stays.
    for one in [&mut board, &mut there] {
        while one.code != "our-table" {
            one.next().await.unwrap();
        }
    }
    refused(404, ErrorCode::NotFound, error(cy.enter(&code).await).await);
    cy.open("our-table").await;
    board.seat_players(1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn codes_cannot_be_guessed_for_long() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let code = ada.start_session().await;
    bo.open(&code).await.leave().await;
    for number in 0..29 {
        assert_eq!(bo.enter(&format!("guess-{number}")).await.status(), 404);
    }
    refused(
        429,
        ErrorCode::TooManyRequests,
        error(bo.enter("guess-30").await).await,
    );
    // It doesn't keep anyone from their own session.
    bo.open(&code).await;
    app.advance(Duration::hours(1));
    assert_eq!(bo.enter("guess-31").await.status(), 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_session_makes_place_for_those_who_are_there() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let _board = ada.open(&code).await;
    let mut there = Vec::new();
    for number in 0..50 {
        let one = app.signed_in(&format!("Guest {number}")).await;
        there.push((one.open(&code).await, one));
    }
    let late = app.signed_in("Late").await;
    refused(
        409,
        ErrorCode::SessionFull,
        error(late.enter(&code).await).await,
    );
    let (gone, _) = there.remove(7);
    gone.leave().await;
    // The server needs a moment to notice.
    for _ in 0..100 {
        if late.enter(&code).await.status() == 200 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    late.open(&code).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_person_has_a_few_windows_at_most() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut windows = Vec::new();
    for _ in 0..6 {
        windows.push(ada.open(&code).await);
    }
    assert_eq!(windows[0].closes().await, closed::TOO_MANY);
    windows[1].seat_players(1).await;
}
