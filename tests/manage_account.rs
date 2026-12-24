//! Changing how an account is signed in to, and where.

mod support;

use jiff::SignedDuration;
use lots_types::{Device, ErrorCode, Me, MethodKind};
use serde_json::json;
use support::discord::FakeDiscord;
use support::{Browser, TestApp, error, refused, sent_to};

const ADA: &str = "100000000000000001";

async fn add_email(browser: &Browser, address: &str) -> reqwest::Response {
    browser
        .post("/api/me/methods/email", &json!({ "address": address }))
        .await
}

async fn devices(browser: &Browser) -> Vec<Device> {
    let response = browser.get("/api/me/devices").await;
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn email_added_to_a_discord_account_opens_the_same_account() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let browser = app.browser();
    discord.visit(&browser, "/auth/discord", ADA).await;
    browser
        .patch("/api/me", &json!({ "displayName": "Ada" }))
        .await;
    assert_eq!(add_email(&browser, "Ada@example.com").await.status(), 202);
    assert_eq!(browser.me().await.methods.len(), 1, "not until confirmed");

    let code = app.code_sent_to("ada@example.com");
    let me: Me = browser.confirm(&code).await.json().await.unwrap();
    assert_eq!(me.methods.len(), 2);
    let by_email = app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert_eq!(by_email.id, me.id);
}

#[tokio::test(flavor = "multi_thread")]
async fn discord_added_to_an_email_account_opens_the_same_account() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let (browser, id) = app.member("Ada", "ada@example.com").await;
    let back = discord.visit(&browser, "/auth/discord/link", ADA).await;
    assert_eq!(sent_to(&back), "/account#sign-in");
    let kinds: Vec<_> = browser.me().await.methods.iter().map(|m| m.kind).collect();
    assert_eq!(kinds, [MethodKind::Email, MethodKind::Discord]);

    let phone = app.browser();
    discord.visit(&phone, "/auth/discord", ADA).await;
    assert_eq!(phone.me().await.id, id);
    // Adding it again changes nothing.
    let back = discord.visit(&browser, "/auth/discord/link", ADA).await;
    assert_eq!(sent_to(&back), "/account#sign-in");
    assert_eq!(browser.me().await.methods.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_method_of_another_account_is_refused_and_nothing_changes() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let (ada, ada_id) = app.member("Ada", "ada@example.com").await;
    discord.visit(&ada, "/auth/discord/link", ADA).await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;

    // Asking says nothing about whether the address is taken.
    assert_eq!(add_email(&bo, "ada@example.com").await.status(), 202);
    let code = app.code_sent_to("ada@example.com");
    refused(
        409,
        ErrorCode::MethodInUse,
        error(bo.confirm(&code).await).await,
    );
    let back = discord.visit(&bo, "/auth/discord/link", ADA).await;
    assert_eq!(sent_to(&back), "/account?problem=method_in_use#sign-in");

    assert_eq!(bo.me().await.methods.len(), 1);
    assert_eq!(ada.me().await.methods.len(), 2);
    let again = app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert_eq!(again.id, ada_id);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_that_adds_an_address_works_only_for_the_account_that_asked() {
    let app = TestApp::start().await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    // Bo asks to add an address whose owner then opens the link.
    add_email(&bo, "cy@example.com").await;
    let code = app.code_sent_to("cy@example.com");
    refused(
        401,
        ErrorCode::SignedOut,
        error(app.browser().confirm(&code).await).await,
    );
    refused(
        422,
        ErrorCode::InvalidRequest,
        error(ada.confirm(&code).await).await,
    );
    assert_eq!(ada.me().await.methods.len(), 1);
    // Those attempts didn't use it up.
    assert_eq!(bo.confirm(&code).await.status(), 200);
    refused(
        410,
        ErrorCode::LinkExpired,
        error(bo.confirm(&code).await).await,
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_method_stops_working_and_the_last_one_stays() {
    let app = TestApp::start().await;
    let (ada, id) = app.member("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let first = ada.me().await.methods[0].id;
    let path = format!("/api/me/methods/{first}");
    refused(
        409,
        ErrorCode::LastMethod,
        error(ada.delete(&path).await).await,
    );

    add_email(&ada, "ada@work.example").await;
    ada.confirm(&app.code_sent_to("ada@work.example")).await;
    // Nobody else can remove it, or learn that it exists.
    refused(
        404,
        ErrorCode::NotFound,
        error(bo.delete(&path).await).await,
    );
    refused(
        404,
        ErrorCode::NotFound,
        error(ada.delete("/api/me/methods/nonsense").await).await,
    );
    let left: Me = ada.delete(&path).await.json().await.unwrap();
    assert_eq!(left.methods.len(), 1);

    let newcomer = app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert_ne!(newcomer.id, id, "the old address opens another account");
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_both_methods_at_once_leaves_one() {
    let app = TestApp::start().await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    add_email(&ada, "ada@work.example").await;
    ada.confirm(&app.code_sent_to("ada@work.example")).await;
    let methods = ada.me().await.methods;
    let [a, b] = [0, 1].map(|i| format!("/api/me/methods/{}", methods[i].id));
    let (a, b) = tokio::join!(ada.delete(&a), ada.delete(&b));
    let mut statuses = [a.status().as_u16(), b.status().as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 409]);
}

#[tokio::test(flavor = "multi_thread")]
async fn devices_are_listed_and_signed_out_one_at_a_time() {
    let app = TestApp::start().await;
    let (laptop, _) = app.member("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    app.advance(SignedDuration::from_hours(2));
    let phone = app.browser();
    app.email_sign_in(&phone, "ada@example.com").await;

    let list = devices(&phone).await;
    assert_eq!(
        list.iter().map(|s| s.current).collect::<Vec<_>>(),
        [true, false],
        "the latest used first"
    );
    let other = format!("/api/me/devices/{}", list[1].id);
    refused(
        404,
        ErrorCode::NotFound,
        error(bo.delete(&other).await).await,
    );
    assert_eq!(phone.delete(&other).await.status(), 204);
    assert_eq!(laptop.get("/api/me").await.status(), 401);
    assert_eq!(devices(&phone).await.len(), 1);
    assert_eq!(bo.get("/api/me").await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_everywhere_covers_every_device_of_this_account_only() {
    let app = TestApp::start().await;
    let (laptop, _) = app.member("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let phone = app.browser();
    app.email_sign_in(&phone, "ada@example.com").await;
    assert_eq!(phone.delete("/api/me/devices").await.status(), 204);
    for browser in [&phone, &laptop] {
        refused(
            401,
            ErrorCode::SignedOut,
            error(browser.get("/api/me").await).await,
        );
    }
    assert_eq!(bo.get("/api/me").await.status(), 200);
}

/// Who has someone's cookie, but didn't sign in lately, can't change how the
/// account is signed in to.
#[tokio::test(flavor = "multi_thread")]
async fn changing_how_to_sign_in_needs_a_recent_sign_in() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    add_email(&ada, "ada@work.example").await;
    ada.confirm(&app.code_sent_to("ada@work.example")).await;
    app.advance(SignedDuration::from_mins(11));

    let stale = |got| refused(401, ErrorCode::FreshSignInNeeded, got);
    stale(error(add_email(&ada, "someone@example.com").await).await);
    let first = ada.me().await.methods[0].id;
    stale(error(ada.delete(&format!("/api/me/methods/{first}")).await).await);
    // It doesn't go to Discord at all.
    let back = ada.get("/auth/discord/link").await;
    assert_eq!(
        sent_to(&back),
        "/account?problem=fresh_sign_in_needed#sign-in"
    );
    assert_eq!(ada.me().await.methods.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn every_address_hears_how_sign_in_changed() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    let told = |to: &str| -> Vec<String> {
        let mail = app.outbox.mail().into_iter();
        let changes =
            mail.filter(|one| one.to == to && one.subject == "How you sign in to LOTS changed");
        changes
            .map(|one| one.body.lines().next().unwrap().to_string())
            .collect()
    };

    add_email(&ada, "ada@work.example").await;
    ada.confirm(&app.code_sent_to("ada@work.example")).await;
    discord.visit(&ada, "/auth/discord/link", ADA).await;
    let old = ada.me().await.methods;
    let old = old
        .iter()
        .find(|one| one.address.as_deref() == Some("ada@example.com"));
    ada.delete(&format!("/api/me/methods/{}", old.unwrap().id))
        .await;

    assert_eq!(
        told("ada@example.com"),
        [
            "ada@work.example was added to your LOTS account.",
            "Discord was added to your LOTS account.",
            // Taken off, it still hears of it.
            "ada@example.com was removed from your LOTS account.",
        ]
    );
    assert_eq!(
        told("ada@work.example"),
        [
            "Discord was added to your LOTS account.",
            "ada@example.com was removed from your LOTS account.",
        ]
    );
}
