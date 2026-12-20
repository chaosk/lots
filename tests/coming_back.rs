//! Losing the connection, and sessions that end (User Story 4, FR-022 to FR-027,
//! FR-038 to FR-042).

mod support;

use jiff::SignedDuration;
use lots::sessions::sweep;
use lots_types::sessions::closed;
use lots_types::sessions::command::Command;
use lots_types::sessions::game::{Run, VoteState};
use lots_types::sessions::view::{Sitter, View};
use serde_json::json;
use support::TestApp;
use support::live::Live;

fn first_sitter(view: &View) -> Option<Sitter> {
    let public = match view {
        View::Player(view) => &view.public,
        View::Spectator(view) => &view.public,
        View::Storyteller(_) => return None,
    };
    Some(public.seats[0].sitter)
}

fn ends_at(live: &Live) -> Option<i64> {
    live.public().ends_at
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_comes_back_to_their_seat_and_screen() {
    let app = TestApp::start().await;
    let (ada, bo, cy) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
    );
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(8).await;
    let mut there = bo.open(&code).await;
    let seat = there.sit("P1").await;
    board.deal_to_day().await;
    there
        .sees(|view| matches!(view, View::Player(view) if view.own.character.is_some()))
        .await;
    let own = there.player().own.clone();
    let mut watching = cy.open(&code).await;

    let left = app.clock.now().as_millisecond();
    there.leave().await;
    watching
        .sees(|view| matches!(first_sitter(view), Some(Sitter::Away { .. })))
        .await;
    let Some(Sitter::Away { since }) = watching.view.as_ref().and_then(first_sitter) else {
        unreachable!()
    };
    assert!((left..left + 5_000).contains(&since));
    let there = bo.open(&code).await;
    assert_eq!(there.player().own, own);
    watching
        .sees(|view| first_sitter(view) == Some(Sitter::Here))
        .await;

    // On two devices, they are here until both are gone.
    let second = bo.open(&code).await;
    there.leave().await;
    assert!(watching.hears_nothing().await);
    second.leave().await;
    watching
        .sees(|view| matches!(first_sitter(view), Some(Sitter::Away { .. })))
        .await;
    let reason = watching.rejected(Command::Sit { seat }).await;
    assert_eq!(reason, "Someone else sits there.");
    app.advance(SignedDuration::from_mins(3));
    watching.tell(Command::Sit { seat }).await;
    assert_eq!(watching.player().own.character, None);
    assert!(bo.open(&code).await.spectator().public.seats[0].sitter == Sitter::Here);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_others_see_how_long_the_session_is_kept() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let code = ada.start_session().await;
    let board = ada.open(&code).await;
    let mut there = bo.open(&code).await;
    assert_eq!(ends_at(&there), None);
    let left = app.clock.now().as_millisecond();
    board.leave().await;
    there
        .sees(|view| matches!(view, View::Spectator(view) if view.public.ends_at.is_some()))
        .await;
    let ends = ends_at(&there).unwrap() - left - 15 * 60_000;
    assert!((0..5_000).contains(&ends), "{ends}");
    // Coming back stops it.
    let board = ada.open(&code).await;
    there
        .sees(|view| matches!(view, View::Spectator(view) if view.public.ends_at.is_none()))
        .await;
    board.leave().await;
    there
        .sees(|view| matches!(view, View::Spectator(view) if view.public.ends_at.is_some()))
        .await;
    // Whoever else is there doesn't keep it.
    app.advance(SignedDuration::from_mins(16));
    sweep::remove_abandoned(app.web()).await.unwrap();
    assert_eq!(there.closes().await, closed::STORYTELLER_GONE);
    assert_eq!(bo.enter(&code).await.status(), 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vote_runs_by_itself_and_waits_for_storytellers() {
    let mut app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.play_to_day().await;
    let mut there = bo.open(&code).await;
    there.sit("P1").await;
    let start = |nomination| Command::StartPointer {
        nomination,
        per_seat_ms: 500,
        countdown: false,
    };
    let [one, two] = [0, 1].map(|at| board.board.seats[at].id);
    let nominate = Command::Nominate {
        nominator: one,
        nominee: two,
    };
    board.tell(nominate.clone()).await;
    let nomination = board.board.votes[0].id;
    board.tell(start(nomination)).await;
    there
        .tell(Command::RaiseHand {
            raised: true,
            hands: None,
            sign: Default::default(),
        })
        .await;
    // Everyone is asked, and then it waits for the storyteller.
    board
        .sees(|view| matches!(view, View::Storyteller(board) if board.votes[0].pointer.as_ref().is_some_and(|pointer| pointer.is_done())))
        .await;
    assert_eq!(board.board.votes[0].state, VoteState::Open);
    assert_eq!(board.board.votes[0].voters, [one]);
    board.tell(Command::CloseVote { nomination }).await;
    there
        .sees(|view| matches!(view, View::Player(view) if view.public.votes[0].state == VoteState::Closed))
        .await;

    // It holds while no storyteller is there, and after a restart.
    board
        .insist(
            nominate,
            vec![
                lots_types::sessions::command::Warning::HasNominated { seat: one },
                lots_types::sessions::command::Warning::WasNominated { seat: two },
            ],
        )
        .await;
    let nomination = board.board.votes[1].id;
    board.tell(start(nomination)).await;
    board.leave().await;
    let run = |view: &View| match view {
        View::Player(view) => view
            .public
            .votes
            .last()?
            .pointer
            .as_ref()
            .map(|one| one.run),
        View::Storyteller(board) => board.votes.last()?.pointer.as_ref().map(|one| one.run),
        View::Spectator(_) => None,
    };
    there
        .sees(|view| matches!(run(view), Some(Run::Paused { .. })))
        .await;
    let mut board = ada.open(&code).await;
    assert!(matches!(
        run(board.view.as_ref().unwrap()),
        Some(Run::Paused { .. })
    ));
    board.tell(Command::ResumePointer { nomination }).await;
    there
        .tell(Command::RaiseHand {
            raised: true,
            hands: None,
            sign: Default::default(),
        })
        .await;
    app.crash();
    app.start_again().await;
    let board = ada.open(&code).await;
    assert!(matches!(
        run(board.view.as_ref().unwrap()),
        Some(Run::Paused { .. })
    ));
    assert_eq!(board.board.votes[1].voters, [one]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_passes_on_when_its_owner_is_gone() {
    let app = TestApp::start().await;
    let (ada, ada_id) = app.member("Ada", "ada@example.com").await;
    let (bo, bo_id) = app.member("Bo", "bo@example.com").await;
    let (cy, cy_id) = app.member("Cy", "cy@example.com").await;
    let (admin, _) = app.admin("Dee", "dee@example.com").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(1).await;
    for (one, id) in [(&bo, bo_id), (&cy, cy_id)] {
        let mut there = one.open(&code).await;
        board.tell(Command::Invite { person: id }).await;
        there
            .sees(|view| matches!(view, View::Spectator(view) if view.invited))
            .await;
        there.tell(Command::AnswerInvitation { accept: true }).await;
        assert_eq!(there.board.seats.len(), 1);
        app.advance(SignedDuration::from_secs(1));
    }
    let mut there = cy.open(&code).await;
    let path = format!("/api/admin/accounts/{ada_id}");
    let blocked = admin.patch(&path, &json!({ "blocked": true })).await;
    assert_eq!(blocked.status(), 200);
    assert_eq!(board.closes().await, closed::SIGNED_OUT);
    assert_eq!(there.closes().await, closed::RECONNECT);
    let owns = async |one: &support::Browser| one.open(&code).await.board.managing.unwrap().owner;
    assert!(owns(&bo).await && !owns(&cy).await);
    assert_eq!(bo.delete("/api/me").await.status(), 204);
    assert!(owns(&cy).await);
    // With nobody left to run it, the session goes with the account.
    let mut watching = admin.open(&code).await;
    assert_eq!(cy.delete("/api/me").await.status(), 204);
    assert_eq!(watching.closes().await, closed::GONE);
    assert_eq!(admin.enter(&code).await.status(), 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn everyone_sees_the_pronouns_of_who_sits_in_a_seat() {
    let app = TestApp::start().await;
    let (ada, bo, cy) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
    );
    let body = json!({ "displayName": "Bo", "pronouns": "they/them" });
    assert_eq!(bo.patch("/api/me", &body).await.status(), 200);
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(2).await;
    let (mut bo, mut cy) = (bo.open(&code).await, cy.open(&code).await);
    let seat = bo.sit("P1").await;
    cy.sees(|view| match view {
        View::Spectator(view) => view.public.seats[0].pronouns.as_deref() == Some("they/them"),
        _ => false,
    })
    .await;
    board
        .sees(|view| match view {
            View::Storyteller(board) => {
                board.pronouns.len() == 1 && board.pronouns[&seat] == "they/them"
            }
            _ => false,
        })
        .await;
    // They belong to the person, not to the seat.
    bo.tell(Command::LeaveSeat).await;
    cy.sees(|view| match view {
        View::Spectator(view) => view.public.seats[0].pronouns.is_none(),
        _ => false,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_name_is_there_at_once_unless_a_storyteller_chose_another() {
    let app = TestApp::start().await;
    let (ada, bo, cy) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
    );
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(2).await;
    let (mut there, mut also) = (bo.open(&code).await, cy.open(&code).await);
    let (first, second) = (there.sit("P1").await, also.sit("P2").await);
    let name = "Cyrus the Younger".to_string();
    board.tell(Command::RenameSeat { seat: second, name }).await;

    for (one, name) in [(&bo, "Bob"), (&cy, "Cyd")] {
        let body = json!({ "displayName": name, "pronouns": "she/her" });
        assert_eq!(one.patch("/api/me", &body).await.status(), 200);
    }
    board
        .sees(|view| match view {
            View::Storyteller(board) => {
                board.seats[0].name == "Bob"
                    && board.seats[1].name == "Cyrus the Younger"
                    && [first, second]
                        .iter()
                        .all(|seat| board.pronouns.contains_key(seat))
            }
            _ => false,
        })
        .await;
    also.sees(|view| match view {
        View::Player(view) => view.public.seats[0].name == "Bob",
        _ => false,
    })
    .await;
}
