//! Playing without signing in, and servers without email.

mod support;

use jiff::SignedDuration;
use lots::accounts::{cleanup, guests};
use lots_types::sessions::command::Command;
use lots_types::{ErrorCode, Me, MemberDetails, Members};
use reqwest::Response;
use serde_json::json;
use support::discord::FakeDiscord;
use support::{Browser, TestApp, error, refused, sent_to};

const GUESTS: (&str, &str) = ("LOTS_GUESTS", "true");
const NO_EMAIL: [(&str, &str); 2] = [("LOTS_SMTP_URL", ""), ("LOTS_MAIL_FROM", "")];
const ADA: &str = "100000000000000001";

async fn play(browser: &Browser, name: &str) -> Response {
    let guest = json!({ "displayName": name, "pronouns": " they/them " });
    browser.post("/api/auth/guest", &guest).await
}

/// A guest of this name, in a browser of their own.
async fn guest(app: &TestApp, name: &str) -> (Browser, Me) {
    let browser = app.browser();
    let response = play(&browser, name).await;
    assert_eq!(response.status(), 200);
    (browser, response.json().await.unwrap())
}

/// Whether an admin can still find them.
async fn is_there(admin: &Browser, id: uuid::Uuid) -> bool {
    let found = admin.get(&format!("/api/admin/accounts?search={id}")).await;
    found.json::<Members>().await.unwrap().total == 1
}

#[tokio::test(flavor = "multi_thread")]
async fn guests_are_refused_unless_the_server_allows_them() {
    let app = TestApp::start().await;
    let refusal = error(play(&app.browser(), "Ada").await).await;
    refused(404, ErrorCode::NotFound, refusal);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_is_enough_to_play() {
    let app = TestApp::start_with(&[GUESTS]).await;
    let (ada, me) = guest(&app, "  Ada ").await;
    assert_eq!(me.display_name.as_deref(), Some("Ada"));
    assert_eq!(me.pronouns.as_deref(), Some("they/them"));
    assert!(me.guest && !me.admin && me.methods.is_empty());
    assert_eq!(ada.me().await, me);
    // They can run a game, or nobody could where there are only guests.
    ada.start_session().await;

    let nameless = error(play(&app.browser(), "  ").await).await;
    refused(422, ErrorCode::InvalidRequest, nameless);
    let (_, other) = guest(&app, "Ada").await;
    assert_ne!(other.id, me.id);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_is_gone_after_signing_out() {
    let app = TestApp::start_with(&[GUESTS]).await;
    let (admin, _) = app.admin("Bo", "bo@example.com").await;
    let (ada, me) = guest(&app, "Ada").await;
    // Long after a member would have to sign in again.
    app.advance(SignedDuration::from_hours(1));
    assert!(is_there(&admin, me.id).await);
    assert_eq!(ada.post("/api/auth/sign-out", &()).await.status(), 204);
    assert_eq!(ada.get("/api/me").await.status(), 401);
    assert!(!is_there(&admin, me.id).await);

    // Members are kept.
    let (cy, id) = app.member("Cy", "cy@example.com").await;
    assert_eq!(cy.post("/api/auth/sign-out", &()).await.status(), 204);
    assert!(is_there(&admin, id).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn guests_who_stay_away_are_deleted_and_nobody_else() {
    let app = TestApp::start_with(&[GUESTS]).await;
    let (bo, member) = app.member("Bo", "bo@example.com").await;
    let (gone, away) = guest(&app, "Ada").await;
    let clean = async || {
        let mut conn = app.db().await;
        cleanup::remove_expired(&mut conn, app.clock.now())
            .await
            .unwrap();
        guests::remove_gone(app.web()).await.unwrap();
    };
    app.advance(SignedDuration::from_hours(20));
    let (here, _) = guest(&app, "Cy").await;
    // Someone else in the same browser leaves the first guest without a device.
    let shared = app.browser();
    let replaced: Me = play(&shared, "Di").await.json().await.unwrap();
    play(&shared, "Ed").await;
    app.advance(SignedDuration::from_hours(5));
    assert_eq!(gone.get("/api/me").await.status(), 401);
    clean().await;

    let (admin, _) = app.admin("Flo", "flo@example.com").await;
    assert!(!is_there(&admin, away.id).await);
    assert!(!is_there(&admin, replaced.id).await);
    assert!(is_there(&admin, member).await);
    assert_eq!(bo.get("/api/me").await.status(), 200, "members stay longer");
    assert_eq!(here.get("/api/me").await.status(), 200);
    assert_eq!(shared.me().await.display_name.as_deref(), Some("Ed"));
}

/// The game can go on past a day without them loading a page.
#[tokio::test(flavor = "multi_thread")]
async fn a_guest_with_a_session_open_stays() {
    let app = TestApp::start_with(&[GUESTS]).await;
    let (ada, _) = guest(&app, "Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    for name in ["Bo", "Cy", "Di"] {
        app.advance(SignedDuration::from_hours(20));
        let seat = Command::AddSeat {
            name: name.into(),
            to: None,
        };
        board.tell(seat).await;
    }
    // Doing nothing is enough too, once their open board was looked at.
    app.advance(SignedDuration::from_hours(20));
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    app.advance(SignedDuration::from_hours(20));
    assert_eq!(ada.get("/api/me").await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_never_looks_after_the_server() {
    let app = TestApp::start_new(&[GUESTS]).await;
    let (_, first) = guest(&app, "Ada").await;
    assert!(!first.admin);
    // Whoever signs in first still does.
    let (admin, id) = app.member("Bo", "bo@example.com").await;
    assert!(admin.me().await.admin);
    assert_ne!(id, first.id);

    let path = format!("/api/admin/accounts/{}", first.id);
    let refusal = admin.patch(&path, &json!({ "admin": true })).await;
    refused(422, ErrorCode::InvalidRequest, error(refusal).await);
    let details: MemberDetails = admin.get(&path).await.json().await.unwrap();
    assert!(details.member.guest && !details.member.admin);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_admin_can_block_a_guest_and_pause_new_ones() {
    let app = TestApp::start_with(&[GUESTS]).await;
    let (admin, _) = app.admin("Bo", "bo@example.com").await;
    let (ada, me) = guest(&app, "Ada").await;
    let (cy, _) = guest(&app, "Cy").await;
    let path = format!("/api/admin/accounts/{}", me.id);
    let blocked = admin.patch(&path, &json!({ "blocked": true })).await;
    assert_eq!(blocked.status(), 200);
    assert_eq!(ada.get("/api/me").await.status(), 401);

    let pause = json!({ "signUpsOpen": false });
    admin.patch("/api/admin/settings", &pause).await;
    let refusal = error(play(&app.browser(), "Di").await).await;
    refused(403, ErrorCode::SignUpsPaused, refusal);
    assert_eq!(cy.get("/api/me").await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_stays_a_guest() {
    let discord = FakeDiscord::start().await;
    let settings = [discord.settings().as_slice(), &[GUESTS]].concat();
    let app = TestApp::start_with(&settings).await;
    let (ada, _) = guest(&app, "Ada").await;
    let address = json!({ "address": "ada@example.com" });
    let refusal = ada.post("/api/me/methods/email", &address).await;
    refused(422, ErrorCode::InvalidRequest, error(refusal).await);
    let back = ada.get("/auth/discord/link").await;
    assert_eq!(sent_to(&back), "/account?problem=invalid_request#sign-in");
    assert!(app.outbox.mail().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn one_place_can_make_only_so_many_guests() {
    let app = TestApp::start_with(&[GUESTS]).await;
    for _ in 0..60 {
        assert_eq!(play(&app.browser(), "Ada").await.status(), 200);
    }
    let refusal = error(play(&app.browser(), "Ada").await).await;
    let refusal = refused(429, ErrorCode::TooManyRequests, refusal);
    assert!(refusal.retry_after_seconds.is_some());
    let mut elsewhere = app.browser();
    elsewhere.address = Some("198.51.100.7".into());
    assert_eq!(play(&elsewhere, "Bo").await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_can_do_without_email() {
    let discord = FakeDiscord::start().await;
    let settings = [discord.settings().as_slice(), &NO_EMAIL].concat();
    let app = TestApp::start_with(&settings).await;
    let ada = app.browser();
    discord.visit(&ada, "/auth/discord", ADA).await;
    let name = json!({ "displayName": "Ada" });
    assert_eq!(ada.patch("/api/me", &name).await.status(), 200);

    let address = json!({ "address": "ada@example.com" });
    let code = json!({ "code": "anything" });
    for (path, body) in [
        ("/api/auth/email", &address),
        ("/api/me/methods/email", &address),
        ("/api/auth/email/look", &code),
        ("/api/auth/email/confirm", &code),
    ] {
        let refusal = error(ada.post(path, body).await).await;
        refused(404, ErrorCode::NotFound, refusal);
    }
}

/// An address from when the server still had email doesn't count as a way in.
#[tokio::test(flavor = "multi_thread")]
async fn the_last_way_in_that_works_is_kept() {
    use diesel_async::SimpleAsyncConnection;
    let discord = FakeDiscord::start().await;
    let settings = [discord.settings().as_slice(), &NO_EMAIL].concat();
    let app = TestApp::start_with(&settings).await;
    let ada = app.browser();
    discord.visit(&ada, "/auth/discord", ADA).await;
    ada.patch("/api/me", &json!({ "displayName": "Ada" })).await;
    let me = ada.me().await;
    app.db()
        .await
        .batch_execute(&format!(
            "INSERT INTO sign_in_methods VALUES
               ('{}', '{}', 'email', 'ada@example.com', now())",
            uuid::Uuid::now_v7(),
            me.id
        ))
        .await
        .unwrap();
    let methods = ada.me().await.methods;
    let remove = async |kind| {
        let method = methods.iter().find(|method| method.kind == kind).unwrap();
        ada.delete(&format!("/api/me/methods/{}", method.id)).await
    };
    let refusal = remove(lots_types::MethodKind::Discord).await;
    refused(409, ErrorCode::LastMethod, error(refusal).await);
    let removed = remove(lots_types::MethodKind::Email).await;
    assert_eq!(removed.status(), 200);
}
