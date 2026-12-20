//! Deleting an account for good.

mod support;

use diesel::QueryableByName;
use diesel::sql_types::Text;
use diesel_async::RunQueryDsl;
use jiff::SignedDuration;
use lots_types::ErrorCode;
use serde_json::json;
use support::discord::FakeDiscord;
use support::{TestApp, error, refused};

const ADA: &str = "100000000000000001";

#[derive(QueryableByName)]
struct Row {
    #[diesel(sql_type = Text)]
    text: String,
}

/// Everything in the database, as text.
async fn everything(app: &TestApp) -> String {
    let mut conn = app.db().await;
    let tables: Vec<Row> = diesel::sql_query(
        "SELECT table_name::text AS text FROM information_schema.tables
          WHERE table_schema = current_schema()",
    )
    .load(&mut conn)
    .await
    .unwrap();
    let mut all = String::new();
    for table in tables {
        let rows: Vec<Row> =
            diesel::sql_query(format!("SELECT t::text AS text FROM {} t", table.text))
                .load(&mut conn)
                .await
                .unwrap();
        for row in rows {
            all += &format!("{}: {}\n", table.text, row.text);
        }
    }
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_account_leaves_nothing_behind() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let (ada, id) = app.member("Ada Lovelace", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    discord.visit(&ada, "/auth/discord/link", ADA).await;
    // Unused links mention the address too.
    app.browser().ask_for_link("ada@example.com").await;
    ada.post(
        "/api/me/methods/email",
        &json!({ "address": "ada@work.example" }),
    )
    .await;
    let before = everything(&app).await;
    let traces = [
        "ada@example.com".to_string(),
        "ada@work.example".into(),
        "Ada Lovelace".into(),
        ADA.into(),
        id.to_string(),
    ];
    for trace in &traces {
        assert!(before.contains(trace), "{trace} was there");
    }

    assert_eq!(ada.delete("/api/me").await.status(), 204);
    assert_eq!(ada.get("/api/me").await.status(), 401);
    let after = everything(&app).await;
    for trace in &traces {
        assert!(!after.contains(trace), "{trace} in {after}");
    }
    assert_eq!(bo.get("/api/me").await.status(), 200);
    // Signing up afresh is possible, and is a different account.
    let fresh = app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert_ne!(fresh.id, id);
    assert_eq!(fresh.display_name, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_needs_a_sign_in_within_ten_minutes() {
    let app = TestApp::start().await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    app.advance(SignedDuration::from_mins(10));
    refused(
        401,
        ErrorCode::FreshSignInNeeded,
        error(ada.delete("/api/me").await).await,
    );
    assert_eq!(ada.get("/api/me").await.status(), 200, "still signed in");
    app.email_sign_in(&ada, "ada@example.com").await;
    assert_eq!(ada.delete("/api/me").await.status(), 204);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_only_admin_must_first_name_another() {
    let app = TestApp::start().await;
    let (ada, _) = app.admin("Ada", "ada@example.com").await;
    let (_, bo) = app.member("Bo", "bo@example.com").await;
    refused(
        409,
        ErrorCode::LastAdmin,
        error(ada.delete("/api/me").await).await,
    );
    ada.patch(
        &format!("/api/admin/accounts/{bo}"),
        &json!({ "admin": true }),
    )
    .await;
    assert_eq!(ada.delete("/api/me").await.status(), 204);
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_signed_out_deletes_nothing() {
    let app = TestApp::start().await;
    refused(
        401,
        ErrorCode::SignedOut,
        error(app.browser().delete("/api/me").await).await,
    );
}
