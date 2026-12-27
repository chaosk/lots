//! More than one server with the same database (Principle V): what is written on
//! one reaches those on another, conversations have the same names on both, and
//! a session whose server stopped is still counted down.

mod support;

use diesel::QueryableByName;
use diesel::sql_types::Bool;
use diesel_async::RunQueryDsl;
use jiff::SignedDuration;
use lots::sessions::sweep;
use lots_types::sessions::{NewMessage, Said, SessionSummary, Talk, Told, closed};
use support::TestApp;
use support::live::Live;
use uuid::Uuid;

/// Well within the 3 seconds after which a session looks at the database
/// anyway, so a session that closes sooner heard of it from the other server.
const AT_ONCE: std::time::Duration = std::time::Duration::from_millis(1500);

async fn say(live: &mut Live, text: &str) {
    let said = Said::Chat(NewMessage {
        id: Uuid::now_v7(),
        to: Talk::Spectators,
        text: text.into(),
    });
    live.send_text(&serde_json::to_string(&said).unwrap()).await;
}

/// The next chat message someone is sent.
async fn hears(live: &mut Live) -> String {
    loop {
        if let Told::Chat { messages, .. } = live.next().await.unwrap()
            && let Some(message) = messages.last()
        {
            return message.text.clone();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_written_on_one_server_reaches_those_on_another() {
    let app = TestApp::start().await;
    let other = app.beside().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    let cy = app.signed_in("Cy").await;
    let mut spectator = cy.through(&other).open(&code).await;
    while !spectator.hears_nothing().await {}
    // Whoever writes sees it too.
    say(&mut board, "From the first").await;
    assert_eq!(hears(&mut board).await, "From the first");
    assert_eq!(hears(&mut spectator).await, "From the first");
    say(&mut spectator, "From the second").await;
    assert_eq!(hears(&mut spectator).await, "From the second");
    assert_eq!(hears(&mut board).await, "From the second");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conversation_has_the_same_name_on_every_server() {
    let app = TestApp::start_with_voice().await;
    let other = app.beside().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut first = ada.open(&code).await;
    let mut second = ada.through(&other).open(&code).await;
    let mut names = Vec::new();
    for live in [&mut first, &mut second] {
        live.send_text(r#"{"voice":"here"}"#).await;
        let name = loop {
            if let Some(Told::Voice {
                here: Some(here), ..
            }) = live.voices.pop_front()
            {
                break here.conversation;
            }
            live.next().await.unwrap();
        };
        names.push(name);
    }
    assert_eq!(names[0], names[1]);
    // And it says nothing about the session that could be known.
    let path = ada.session(&code).await;
    let id: Uuid = path.rsplit('/').next().unwrap().parse().unwrap();
    assert!(!names[0].contains(&id.simple().to_string()));
    assert_eq!(names[0].len(), 32);
}

#[derive(QueryableByName)]
struct Counting {
    #[diesel(sql_type = Bool)]
    counting: bool,
}

async fn counting(app: &TestApp) -> bool {
    let found: Counting =
        diesel::sql_query("SELECT storyteller_gone_since IS NOT NULL AS counting FROM sessions")
            .get_result(&mut app.db().await)
            .await
            .unwrap();
    found.counting
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_whose_server_stopped_is_counted_down_by_another() {
    let mut app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let board = ada.open(&code).await;
    // Its storyteller is there, so it isn't counted down.
    while counting(&app).await {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let other = app.beside().await;
    // Another server that starts leaves it to the one that runs it.
    sweep::start_countdowns(other.web()).await.unwrap();
    assert!(!counting(&app).await);

    app.crash();
    drop(board);
    other.advance(SignedDuration::from_mins(3));
    sweep::start_countdowns(other.web()).await.unwrap();
    assert!(counting(&app).await);
    other.advance(sweep::KEPT_FOR);
    sweep::remove_abandoned(other.web()).await.unwrap();
    let sessions: Vec<SessionSummary> = ada
        .through(&other)
        .get("/api/sessions")
        .await
        .json()
        .await
        .unwrap();
    assert!(sessions.iter().all(|one| one.code != code));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_name_on_one_server_shows_on_another_at_once() {
    let app = TestApp::start().await;
    let other = app.beside().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(5).await;
    // The session runs on the first server, and Bo changes their name on the other.
    let bo = app.signed_in("Bo").await;
    let mut player = bo.open(&code).await;
    let seat = player.sit("P1").await;
    let renamed = bo
        .through(&other)
        .patch("/api/me", &serde_json::json!({ "displayName": "Robin" }))
        .await;
    assert_eq!(renamed.status(), 200);
    // Long before the minute after which every session reads names anyway.
    let named = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let seats = &board.board.seats;
            if seats
                .iter()
                .any(|one| one.id == seat && one.name == "Robin")
            {
                return;
            }
            board.next().await.unwrap();
        }
    });
    named.await.expect("the new name on the first server");
}

#[tokio::test(flavor = "multi_thread")]
async fn other_files_chosen_on_one_server_reach_a_session_on_another_at_once() {
    let app = TestApp::start().await;
    let other = app.beside().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    // Another pack, so that the files have another name.
    let mut pack: serde_json::Value = serde_json::from_str(support::live::PACK).unwrap();
    pack["name"] = serde_json::json!("Second Lighthouse");
    let files = ada.import_with(&pack.to_string()).await;
    let path = ada.session(&code).await;
    let mut board = ada.open(&code).await;
    let there = ada.through(&other);
    let content = format!("{path}/content");
    assert_eq!(there.put(&content, &files).await.status(), 204);
    let seen = tokio::time::timeout(AT_ONCE, board.sees_other_files()).await;
    assert!(seen.is_ok(), "the new files at once");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_deleted_on_one_server_closes_on_another_at_once() {
    let app = TestApp::start().await;
    let other = app.beside().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let path = ada.session(&code).await;
    let mut board = ada.open(&code).await;
    assert_eq!(ada.through(&other).delete(&path).await.status(), 204);
    let ended = tokio::time::timeout(AT_ONCE, board.closes()).await;
    assert_eq!(ended, Ok(closed::GONE));
}
