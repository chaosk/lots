//! Removing what has expired.

mod support;

use diesel::QueryableByName;
use diesel::sql_types::BigInt;
use diesel_async::RunQueryDsl;
use jiff::SignedDuration;
use lots::accounts::cleanup::remove_expired;
use support::discord::FakeDiscord;
use support::{TestApp, sent_to};

#[derive(Debug, PartialEq, QueryableByName)]
struct Counts {
    #[diesel(sql_type = BigInt)]
    devices: i64,
    #[diesel(sql_type = BigInt)]
    links: i64,
    #[diesel(sql_type = BigInt)]
    attempts: i64,
    #[diesel(sql_type = BigInt)]
    requests: i64,
}

async fn clean(app: &TestApp) -> [i64; 4] {
    let mut conn = app.db().await;
    remove_expired(&mut conn, app.clock.now()).await.unwrap();
    let counts: Counts = diesel::sql_query(
        "SELECT (SELECT count(*) FROM devices) AS devices,
                (SELECT count(*) FROM email_links) AS links,
                (SELECT count(*) FROM discord_attempts) AS attempts,
                (SELECT count(*) FROM request_counts) AS requests",
    )
    .get_result(&mut conn)
    .await
    .unwrap();
    [
        counts.devices,
        counts.links,
        counts.attempts,
        counts.requests,
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn only_expired_items_are_removed() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let (ada, id) = app.member("Ada", "ada@example.com").await;
    app.browser().ask_for_link("bo@example.com").await;
    sent_to(&app.browser().get("/auth/discord").await);
    // Ada's used link goes; everything else still counts.
    let [devices, links, attempts, requests] = clean(&app).await;
    assert_eq!((devices, links, attempts), (1, 1, 1));
    assert!(requests > 0);

    app.advance(SignedDuration::from_hours(2));
    assert_eq!(clean(&app).await, [1, 0, 0, 0]);
    assert_eq!(ada.me().await.id, id);

    app.advance(SignedDuration::from_hours(24 * 30));
    assert_eq!(clean(&app).await, [0, 0, 0, 0]);
    let back = app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert_eq!(back.id, id, "the account itself stays");
}
