//! Signing in with Discord, against a stand-in for it.

mod support;

use jiff::SignedDuration;
use lots_types::MethodKind;
use support::discord::FakeDiscord;
use support::{TestApp, sent_to};

const ADA: &str = "100000000000000001";

#[tokio::test(flavor = "multi_thread")]
async fn approving_signs_in_and_opens_the_same_account_later() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let browser = app.browser();
    let back = discord.visit(&browser, "/auth/discord", ADA).await;
    assert_eq!(sent_to(&back), "/");
    let me = browser.me().await;
    assert_eq!(me.methods[0].kind, MethodKind::Discord);
    assert_eq!(me.methods[0].address, None);

    let other = app.browser();
    let back = discord
        .visit(&other, "/auth/discord?return=/account", ADA)
        .await;
    assert_eq!(sent_to(&back), "/account", "the page first asked for");
    assert_eq!(other.me().await.id, me.id);

    let bo = app.browser();
    discord
        .visit(&bo, "/auth/discord", "100000000000000002")
        .await;
    assert_ne!(bo.me().await.id, me.id);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_signs_nobody_in_and_leaves_another_try() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let browser = app.browser();
    let page = sent_to(&browser.get("/auth/discord?return=/account").await);
    let back = browser.get(&discord.cancel(&page)).await;
    // Back where they were, where the sign-in page says what happened.
    assert_eq!(sent_to(&back), "/account?problem=discord_cancelled");
    assert_eq!(browser.get("/api/me").await.status(), 401);

    discord.visit(&browser, "/auth/discord", ADA).await;
    assert_eq!(browser.get("/api/me").await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_outage_is_explained() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let browser = app.browser();
    discord.set_down(true);
    let back = discord.visit(&browser, "/auth/discord", ADA).await;
    assert_eq!(sent_to(&back), "/?problem=discord_unavailable");
    assert_eq!(browser.get("/api/me").await.status(), 401);
    discord.set_down(false);
    discord.visit(&browser, "/auth/discord", ADA).await;
    assert_eq!(browser.get("/api/me").await.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_return_works_once_in_the_browser_that_started_it_and_in_time() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let expired = "/?problem=discord_expired";

    // Someone else's browser: otherwise a victim could be signed in to an
    // attacker's account.
    let (ada, victim) = (app.browser(), app.browser());
    let page = sent_to(&ada.get("/auth/discord").await);
    let back = discord.approve(&page, ADA);
    assert_eq!(sent_to(&victim.get(&back).await), expired);
    assert_eq!(victim.get("/api/me").await.status(), 401);

    assert_eq!(sent_to(&ada.get(&back).await), "/");
    let again = discord.approve(&page, ADA);
    assert_eq!(sent_to(&ada.get(&again).await), expired);

    let slow = app.browser();
    let page = sent_to(&slow.get("/auth/discord").await);
    app.advance(SignedDuration::from_mins(10));
    let back = discord.approve(&page, ADA);
    assert_eq!(sent_to(&slow.get(&back).await), expired);
    assert_eq!(slow.get("/api/me").await.status(), 401);

    for nonsense in ["", "?code=x", "?state=x", "?code=x&state=x"] {
        let back = slow.get(&format!("/auth/discord/callback{nonsense}")).await;
        assert_eq!(sent_to(&back), expired);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_return_page_is_always_within_lots() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    for page in [
        "https://elsewhere.example",
        "//elsewhere.example",
        "/%5Celsewhere.example",
        "/%09/elsewhere.example",
        "elsewhere",
        "/auth/discord",
        "/api/me",
        "",
    ] {
        let start = format!("/auth/discord?return={page}");
        let back = discord.visit(&app.browser(), &start, ADA).await;
        assert_eq!(sent_to(&back), "/", "for {page:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_place_cannot_start_endless_attempts() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let mut browser = app.browser();
    browser.address = Some("203.0.113.1".into());
    let mut last = String::new();
    for _ in 0..61 {
        last = sent_to(&browser.get("/auth/discord").await);
    }
    assert_eq!(last, "/?problem=too_many_requests");
}

#[tokio::test(flavor = "multi_thread")]
async fn without_discord_set_up_its_addresses_do_not_exist() {
    let app = TestApp::start().await;
    for path in [
        "/auth/discord",
        "/auth/discord/link",
        "/auth/discord/callback",
    ] {
        assert_eq!(app.browser().get(path).await.status(), 404);
    }
}
