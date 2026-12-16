//! Creating, listing and deleting rooms, and choosing their files, over HTTP
//! (User Story 8, FR-038 to FR-049).

mod support;

use chrono::Duration;
use lots_types::ErrorCode;
use lots_types::rooms::command::Command;
use lots_types::rooms::content::{Content, Side};
use lots_types::rooms::game::Phase;
use lots_types::rooms::{Files, Imported, RoomSummary, closed};
use serde_json::{Value, json};
use support::live::PACK;
use support::{Browser, TestApp, error, refused};

async fn rooms(browser: &Browser) -> Vec<RoomSummary> {
    browser.get("/api/rooms").await.json().await.unwrap()
}

async fn content(browser: &Browser, code: &str) -> Content {
    let path = format!("/api/rooms/{code}/content");
    browser.get(&path).await.json().await.unwrap()
}

async fn choose(browser: &Browser, code: &str, files: Files) -> reqwest::Response {
    let path = format!("/api/rooms/{code}/content");
    browser.put(&path, &files).await
}

/// The example pack after a change.
async fn other_pack(browser: &Browser, change: impl Fn(&mut Value)) -> Imported {
    let mut pack: Value = serde_json::from_str(PACK).unwrap();
    change(&mut pack);
    let body = json!({ "text": pack.to_string() });
    let response = browser.post("/api/packs", &body).await;
    response.json().await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_room_is_empty_until_its_files_are_chosen() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room: RoomSummary = ada.create("k7mr-2xpd").await.json().await.unwrap();
    assert_eq!((room.code.as_str(), room.script), ("k7mr-2xpd", None));
    assert!(content(&ada, "k7mr-2xpd").await.is_none());

    let mut board = ada.open("k7mr-2xpd").await;
    board.seat_players(8).await;
    let without = board.content.clone();

    // Nothing is lost, so there is nothing to confirm.
    let files = ada.import().await;
    assert_eq!(choose(&ada, "k7mr-2xpd", files).await.status(), 204);
    assert_eq!(board.closes().await, closed::RECONNECT);
    let board = ada.open("k7mr-2xpd").await;
    assert_eq!(board.board.seats.len(), 8);
    assert_eq!(board.board.size.as_deref(), Some("Full crew"));
    assert_ne!(board.content, without);
    let content = content(&ada, "k7mr-2xpd").await;
    assert_eq!(content.script.name, "Night at Gull Rock");
}

#[tokio::test(flavor = "multi_thread")]
async fn rooms_are_listed_and_deleted() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let first = ada.start_room().await;
    let mut board = ada.open(&first).await;
    board.seat_players(3).await;
    app.advance(Duration::seconds(1));
    ada.create("second").await;
    let listed = rooms(&ada).await;
    let codes: Vec<_> = listed.iter().map(|room| room.code.as_str()).collect();
    assert_eq!(codes, ["second", &first]);
    assert!(listed[0].deleted_at.is_some() && listed[0].players.is_empty());
    assert_eq!(listed[1].script.as_deref(), Some("Night at Gull Rock"));
    assert_eq!(listed[1].players, ["P1", "P2", "P3"]);
    assert_eq!(
        (listed[1].phase, &listed[1].deleted_at),
        (Phase::Setup, &None)
    );

    let path = format!("/api/rooms/{first}");
    assert_eq!(ada.delete(&path).await.status(), 204);
    assert_eq!(board.closes().await, closed::GONE);
    assert_eq!(rooms(&ada).await.len(), 1);
    assert_eq!(ada.cannot_open(&first).await, 404);
    // Its code is free again.
    let bo = app.signed_in("Bo").await;
    assert_eq!(bo.create(&first).await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_result_is_listed_once_the_game_has_ended() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    let mut board = ada.open(&room).await;
    board.seat_players(5).await;
    board
        .tell(Command::StartReveal { winner: Side::Evil })
        .await;
    assert_eq!(rooms(&ada).await[0].winner, None);
    board.tell(Command::FinishReveal).await;
    let listed = rooms(&ada).await;
    assert_eq!(
        (listed[0].phase, listed[0].winner),
        (Phase::Ended, Some(Side::Evil))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn codes_are_tidied_wherever_they_are_typed() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room: RoomSummary = ada.create(" Friday  Night ").await.json().await.unwrap();
    assert_eq!(room.code, "friday-night");
    ada.open("Friday-NIGHT").await.leave().await;
    let refusal = error(ada.create("no").await).await;
    let refusal = refused(422, ErrorCode::InvalidRequest, refusal);
    assert!(refusal.message.contains("4"), "{}", refusal.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_belongs_to_one_room() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    ada.create("friday").await;
    for (who, code) in [(&bo, "friday"), (&bo, "FRIDAY"), (&ada, "friday")] {
        refused(
            409,
            ErrorCode::CodeTaken,
            error(who.create(code).await).await,
        );
    }
    assert!(rooms(&bo).await.is_empty());

    // At the same moment, one of them gets it.
    let (one, two) = tokio::join!(ada.create("sunday"), bo.create("sunday"));
    let mut statuses = [one.status().as_u16(), two.status().as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 409]);
}

#[tokio::test(flavor = "multi_thread")]
async fn three_rooms_are_the_most() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    // Also when they are all asked for at once.
    let codes: Vec<String> = (1..=10).map(|number| format!("room-{number}")).collect();
    let answers = futures_util::future::join_all(codes.iter().map(|code| ada.create(code))).await;
    let created = answers.iter().filter(|answer| answer.status() == 200);
    assert_eq!(created.count(), 3);
    let refusal = error(ada.create("one-more").await).await;
    refused(409, ErrorCode::TooManyRooms, refusal);
    assert_eq!(rooms(&ada).await.len(), 3);
    // Being full doesn't tell whether a code is in use either.
    let bo = app.signed_in("Bo").await;
    bo.create("theirs").await;
    let refusal = error(ada.create("theirs").await).await;
    refused(409, ErrorCode::TooManyRooms, refusal);
}

#[tokio::test(flavor = "multi_thread")]
async fn codes_cannot_be_tried_out_freely() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    ada.create("friday").await;
    for _ in 0..20 {
        assert_eq!(bo.create("friday").await.status(), 409);
    }
    let refusal = error(bo.create("free-one").await).await;
    let refusal = refused(429, ErrorCode::TooManyRequests, refusal);
    assert!(refusal.retry_after_seconds.is_some());
    // The limit is each person's own, and ends.
    assert_eq!(ada.create("sunday").await.status(), 200);
    app.advance(Duration::hours(1));
    assert_eq!(bo.create("free-one").await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_room_keeps_its_files_when_the_library_changes() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    let files = ada.import().await;
    ada.delete(&format!("/api/packs/{}", files.pack)).await;
    ada.delete(&format!("/api/scripts/{}", files.script)).await;
    assert_eq!(content(&ada, &room).await.pack.name, "Lighthouse");
    ada.open(&room).await.seat_players(1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn other_files_clear_the_game_after_confirmation() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    let files = ada.import().await;
    let mut board = ada.open(&room).await;
    board.play_to_day().await;
    let before = board.content.clone();
    let names = |seats: &[lots_types::rooms::game::Seat]| -> Vec<_> {
        seats
            .iter()
            .map(|seat| (seat.id, seat.name.clone()))
            .collect()
    };
    let sitting = names(&board.board.seats);

    let second = other_pack(&ada, |pack| pack["name"] = json!("Second Lighthouse")).await;
    let path = format!("/api/rooms/{room}/content");
    let mut body = json!({ "pack": second.entry.id, "script": files.script });
    let refusal = error(ada.put(&path, &body).await).await;
    refused(409, ErrorCode::ConfirmFirst, refusal);
    assert!(board.hears_nothing().await);
    body["confirmed"] = json!(true);
    assert_eq!(ada.put(&path, &body).await.status(), 204);

    // The same people sit at the same address, with other content.
    assert_eq!(board.closes().await, closed::RECONNECT);
    let board = ada.open(&room).await;
    assert_eq!(names(&board.board.seats), sitting);
    assert!(
        board
            .board
            .seats
            .iter()
            .all(|seat| seat.character.is_none())
    );
    assert_eq!(board.board.phase, Phase::Setup);
    assert_ne!(board.content, before);
    assert_eq!(content(&ada, &room).await.pack.name, "Second Lighthouse");
}

#[tokio::test(flavor = "multi_thread")]
async fn files_that_do_not_fit_together_change_nothing() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let room = ada.start_room().await;
    let files = ada.import().await;
    let smaller = other_pack(&ada, |pack| {
        let characters = pack["characters"].as_array_mut().unwrap();
        characters.retain(|character| character["id"] != "cook");
    })
    .await;
    let unfit = Files {
        pack: smaller.entry.id,
        script: files.script,
    };
    let refusal = error(choose(&ada, &room, unfit).await).await;
    let refusal = refused(422, ErrorCode::FileRefused, refusal);
    assert!(refusal.errors[0].message.contains("cook"));
    // Nor can the two be mixed up.
    let mixed_up = Files {
        pack: files.script,
        script: files.pack,
    };
    let refusal = error(choose(&ada, &room, mixed_up).await).await;
    refused(404, ErrorCode::NotFound, refusal);
    assert_eq!(content(&ada, &room).await.pack.name, "Lighthouse");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_example_is_one_request_away() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    ada.create("friday").await;
    let files: Files = ada.example().await;
    assert_eq!(choose(&ada, "friday", files).await.status(), 204);
    assert_eq!(content(&ada, "friday").await.pack.name, "Lighthouse");
    // It is in the library, once.
    let again = ada.example().await;
    assert_eq!((again.pack, again.script), (files.pack, files.script));
    let packs: Vec<Value> = ada.get("/api/packs").await.json().await.unwrap();
    assert_eq!(packs.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_room_starts_with_the_files_last_chosen() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let first = ada.start_room().await;
    ada.open(&first).await.play_to_day().await;
    let files = ada.import().await;
    let second = other_pack(&ada, |pack| pack["name"] = json!("Second Lighthouse")).await;
    ada.create("second").await;
    assert_eq!(content(&ada, "second").await.pack.name, "Lighthouse");
    let chosen = Files {
        pack: second.entry.id,
        script: files.script,
    };
    assert_eq!(choose(&ada, "second", chosen).await.status(), 204);

    // The choice outlasts the rooms, and nothing else does.
    for code in [first.as_str(), "second"] {
        ada.delete(&format!("/api/rooms/{code}")).await;
    }
    let third: RoomSummary = ada.create("third").await.json().await.unwrap();
    assert_eq!(third.script.as_deref(), Some("Night at Gull Rock"));
    assert!(third.players.is_empty());
    assert_eq!(content(&ada, "third").await.pack.name, "Second Lighthouse");
    let board = ada.open("third").await;
    assert_eq!(board.board.phase, Phase::Setup);
    assert!(board.board.seats.is_empty() && board.board.chosen.is_empty());

    // It is nobody else's.
    bo.create("theirs").await;
    assert!(content(&bo, "theirs").await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_file_is_not_chosen_again() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    for (number, kind) in ["packs", "scripts"].into_iter().enumerate() {
        let room = ada.start_room().await;
        let files = ada.import().await;
        let id = [files.pack, files.script][number];
        ada.delete(&format!("/api/rooms/{room}")).await;
        ada.delete(&format!("/api/{kind}/{id}")).await;
        let code = format!("after-{kind}");
        ada.create(&code).await;
        assert!(content(&ada, &code).await.is_none(), "{kind}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_else_can_tell_that_a_room_exists() {
    let app = TestApp::start().await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let (admin, _) = app.admin("Cy", "cy@example.com").await;
    let room = ada.start_room().await;
    for other in [&bo, &admin] {
        let own = other.import().await;
        let new = json!({ "pack": own.pack, "script": own.script, "confirmed": true });
        assert!(rooms(other).await.is_empty());
        let mut answers = Vec::new();
        for code in [room.as_str(), "nobody-has-this", "x", "%2F"] {
            let path = format!("/api/rooms/{code}");
            answers.push([
                error(other.get(&format!("{path}/content")).await).await,
                error(other.put(&format!("{path}/content"), &new).await).await,
                error(other.delete(&path).await).await,
            ]);
            assert_eq!(other.cannot_open(code).await, 404);
        }
        let first = &answers[0][0];
        assert!(answers.iter().flatten().all(|answer| answer == first));
        refused(404, ErrorCode::NotFound, first.clone());
        // The page is the same too, apart from what differs on every load.
        let page = async |code: &str| {
            let response = other.get(&format!("/rooms/{code}")).await;
            let status = response.status();
            let text = response.text().await.unwrap();
            (status, text.replace(code, "").len())
        };
        assert_eq!(page(&room).await, page("nobody-has-this").await);
    }
    assert_eq!(app.browser().cannot_open(&room).await, 401);
    let mut elsewhere = ada.clone();
    elsewhere.origin = Some("https://elsewhere.example".into());
    assert_eq!(elsewhere.cannot_open(&room).await, 403);
    elsewhere.origin = None;
    assert_eq!(elsewhere.cannot_open(&room).await, 403);
    assert_eq!(rooms(&ada).await.len(), 1);
    assert_eq!(content(&ada, &room).await.script.name, "Night at Gull Rock");
}
