//! A new person's first visit: an account, then a name.

mod support;

use lots_types::{ErrorCode, Me};
use serde_json::json;
use support::{TestApp, error, refused};

#[tokio::test(flavor = "multi_thread")]
async fn a_new_person_chooses_a_name_and_keeps_it() {
    let app = TestApp::start().await;
    let browser = app.browser();
    let new = app.email_sign_in(&browser, "ada@example.com").await;
    assert_eq!((new.display_name, new.admin), (None, false));

    let named = browser
        .patch("/api/me", &json!({ "displayName": "  Ada  " }))
        .await;
    assert_eq!(named.status(), 200);
    let named: Me = named.json().await.unwrap();
    assert_eq!(named.display_name.as_deref(), Some("Ada"));
    assert_eq!(named.pronouns, None);

    let later = app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert_eq!(later, named);
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_who_leaves_early_is_still_without_a_name() {
    let app = TestApp::start().await;
    let first = app.email_sign_in(&app.browser(), "ada@example.com").await;
    let back = app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert_eq!(back.id, first.id);
    assert_eq!(back.display_name, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_else_works_without_a_name() {
    let app = TestApp::start().await;
    let browser = app.browser();
    app.email_sign_in(&browser, "ada@example.com").await;
    refused(
        403,
        ErrorCode::NameNeeded,
        error(browser.get("/api/me/devices").await).await,
    );
    // Leaving is always possible.
    assert_eq!(browser.post("/api/auth/sign-out", &()).await.status(), 204);
}

#[tokio::test(flavor = "multi_thread")]
async fn unusable_names_are_refused_and_change_nothing() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    for name in ["", "   ", "a\u{0}b", &"x".repeat(41)] {
        refused(
            422,
            ErrorCode::InvalidRequest,
            error(ada.patch("/api/me", &json!({ "displayName": name })).await).await,
        );
    }
    let me: Me = ada.get("/api/me").await.json().await.unwrap();
    assert_eq!(me.display_name.as_deref(), Some("Ada"));
}

#[tokio::test(flavor = "multi_thread")]
async fn two_people_can_share_a_name() {
    let app = TestApp::start().await;
    let (a, b) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    assert_eq!(
        b.patch("/api/me", &json!({ "displayName": "Ada" }))
            .await
            .status(),
        200
    );
    let a: Me = a.get("/api/me").await.json().await.unwrap();
    let b: Me = b.get("/api/me").await.json().await.unwrap();
    assert_eq!(a.display_name, b.display_name);
    assert_ne!(a.id, b.id);
}
