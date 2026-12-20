//! Staying signed in, signing out, and requests from other sites.

mod support;

use jiff::SignedDuration;
use lots_types::{ErrorCode, Me};
use support::{TestApp, error, refused};

#[tokio::test(flavor = "multi_thread")]
async fn the_server_and_database_answer() {
    let app = TestApp::start().await;
    assert_eq!(app.browser().get("/healthz").await.status(), 200);
    assert_eq!(app.browser().get("/readyz").await.status(), 200);
    refused(
        404,
        ErrorCode::NotFound,
        error(app.browser().get("/api/nothing").await).await,
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_is_signed_in_to_one_account() {
    let app = TestApp::start().await;
    let (ada, _bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let me: Me = ada.get("/api/me").await.json().await.unwrap();
    assert_eq!(me.display_name.as_deref(), Some("Ada"));
    refused(
        401,
        ErrorCode::SignedOut,
        error(app.browser().get("/api/me").await).await,
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_is_signed_out_thirty_days_after_its_last_use() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    for _ in 0..3 {
        app.advance(SignedDuration::from_hours(24 * 29));
        assert_eq!(ada.get("/api/me").await.status(), 200);
    }
    app.advance(SignedDuration::from_hours(24 * 30));
    refused(
        401,
        ErrorCode::SignedOut,
        error(ada.get("/api/me").await).await,
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_out_device_cannot_use_its_cookie_again() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    assert_eq!(ada.post("/api/auth/sign-out", &()).await.status(), 204);
    // The browser still sends the old cookie, as a thief would.
    refused(
        401,
        ErrorCode::SignedOut,
        error(ada.get("/api/me").await).await,
    );
    // Doing it again does no harm.
    assert_eq!(ada.post("/api/auth/sign-out", &()).await.status(), 204);
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_are_accepted_only_from_lots_itself() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    for origin in [
        None,
        Some("https://elsewhere.example".into()),
        Some("null".into()),
    ] {
        let mut elsewhere = ada.clone();
        elsewhere.origin = origin;
        refused(
            403,
            ErrorCode::WrongOrigin,
            error(elsewhere.post("/api/auth/sign-out", &()).await).await,
        );
    }
    assert_eq!(ada.get("/api/me").await.status(), 200, "still signed in");
}
