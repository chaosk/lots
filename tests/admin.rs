//! Looking after the server.

mod support;

use diesel_async::SimpleAsyncConnection;
use lots_types::{
    ErrorCode, Me, Member, MemberDetails, Members, MethodKind, Overview, ServerSettings,
};
use serde_json::{Value, json};
use support::discord::FakeDiscord;
use support::{Browser, TestApp, error, refused, sent_to};
use uuid::Uuid;

const ADA: &str = "100000000000000001";

async fn change(admin: &Browser, id: Uuid, what: Value) -> reqwest::Response {
    admin
        .patch(&format!("/api/admin/accounts/{id}"), &what)
        .await
}

async fn find(admin: &Browser, search: &str) -> Members {
    let response = admin
        .request(reqwest::Method::GET, "/api/admin/accounts")
        .query(&[("search", search)])
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

async fn pause(admin: &Browser, open: bool) {
    let response = admin
        .patch("/api/admin/settings", &json!({ "signUpsOpen": open }))
        .await;
    assert_eq!(response.status(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_person_to_sign_in_becomes_the_admin() {
    let app = TestApp::start_new(&[]).await;
    // Asking for a link isn't signing in.
    app.browser().ask_for_link("bo@example.com").await;
    let ada = app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert!(ada.admin);
    let bo = app.email_sign_in(&app.browser(), "bo@example.com").await;
    assert!(!bo.admin);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_admin_can_use_discord_or_have_joined_before() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_new(&discord.settings()).await;
    let browser = app.browser();
    discord.visit(&browser, "/auth/discord", ADA).await;
    assert!(browser.me().await.admin);

    // A server from before this rule can have members and no admin.
    let app = TestApp::start_with(&[]).await;
    let sign_in = async || app.email_sign_in(&app.browser(), "ada@example.com").await;
    assert!(!sign_in().await.admin, "the server has an admin");
    app.db()
        .await
        .batch_execute("UPDATE accounts SET admin = false")
        .await
        .unwrap();
    assert!(sign_in().await.admin);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_one_of_several_people_signing_in_at_once_becomes_the_admin() {
    let app = TestApp::start_new(&[]).await;
    let people: Vec<_> = (0..8).map(|n| format!("p{n}@example.com")).collect();
    let mut arrivals = tokio::task::JoinSet::new();
    for address in people {
        let browser = app.browser();
        assert_eq!(browser.ask_for_link(&address).await.status(), 202);
        let code = app.code_sent_to(&address);
        arrivals.spawn(async move {
            let me: Me = browser.confirm(&code).await.json().await.unwrap();
            me.admin
        });
    }
    let admins = arrivals.join_all().await.into_iter().filter(|a| *a).count();
    assert_eq!(admins, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn blocking_signs_out_everywhere_and_keeps_out_until_restored() {
    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let (admin, _) = app.admin("Ada", "ada@example.com").await;
    let (bo, bo_id) = app.member("Bo", "bo@example.com").await;
    discord.visit(&bo, "/auth/discord/link", ADA).await;

    let response = change(&admin, bo_id, json!({ "blocked": true })).await;
    let blocked: Member = response.json().await.unwrap();
    assert!(blocked.blocked);
    assert_eq!(bo.get("/api/me").await.status(), 401);
    let browser = app.browser();
    browser.ask_for_link("bo@example.com").await;
    refused(
        403,
        ErrorCode::Blocked,
        error(browser.confirm(&app.code_sent_to("bo@example.com")).await).await,
    );
    let back = discord.visit(&browser, "/auth/discord", ADA).await;
    assert_eq!(sent_to(&back), "/?problem=blocked");

    change(&admin, bo_id, json!({ "blocked": false })).await;
    assert_eq!(
        bo.get("/api/me").await.status(),
        401,
        "old devices stay signed out"
    );
    let back = app.email_sign_in(&browser, "bo@example.com").await;
    assert_eq!(back.id, bo_id);
}

#[tokio::test(flavor = "multi_thread")]
async fn there_is_always_an_active_admin() {
    let app = TestApp::start().await;
    let (ada, ada_id) = app.admin("Ada", "ada@example.com").await;
    for what in [json!({ "admin": false }), json!({ "blocked": true })] {
        refused(
            409,
            ErrorCode::LastAdmin,
            error(change(&ada, ada_id, what).await).await,
        );
    }
    let (bo, bo_id) = app.member("Bo", "bo@example.com").await;
    assert_eq!(
        change(&ada, bo_id, json!({ "admin": true })).await.status(),
        200
    );
    // Each takes the other's place at the same moment.
    let (a, b) = tokio::join!(
        change(&ada, bo_id, json!({ "admin": false })),
        change(&bo, ada_id, json!({ "admin": false })),
    );
    let worked = [&a, &b].iter().filter(|r| r.status() == 200).count();
    assert_eq!(worked, 1, "{} {}", a.status(), b.status());
}

#[tokio::test(flavor = "multi_thread")]
async fn paused_sign_ups_stop_new_people_only() {
    let discord = FakeDiscord::start().await;
    let [id, secret, url] = discord.settings();
    let app = TestApp::start_with(&[id, secret, url]).await;
    let (admin, _) = app.admin("Ada", "ada@example.com").await;
    let (_, bo) = app.member("Bo", "bo@example.com").await;
    pause(&admin, false).await;
    let settings: ServerSettings = admin.get("/api/admin/settings").await.json().await.unwrap();
    assert!(!settings.sign_ups_open);

    let new = app.browser();
    new.ask_for_link("new@example.com").await;
    refused(
        403,
        ErrorCode::SignUpsPaused,
        error(new.confirm(&app.code_sent_to("new@example.com")).await).await,
    );
    let back = discord.visit(&new, "/auth/discord", ADA).await;
    assert_eq!(sent_to(&back), "/?problem=sign_ups_paused");
    assert_eq!(find(&admin, "").await.members.len(), 2);

    let again: Me = app.email_sign_in(&app.browser(), "bo@example.com").await;
    assert_eq!(again.id, bo);
    pause(&admin, true).await;
    app.email_sign_in(&new, "new@example.com").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn members_are_found_by_name_or_id() {
    let app = TestApp::start().await;
    let (admin, _) = app.admin("Ada", "ada@example.com").await;
    let (_, bo) = app.member("Bo_100%", "bo@example.com").await;
    app.member("Boris", "boris@example.com").await;
    let names = |found: Members| -> Vec<String> {
        found
            .members
            .into_iter()
            .filter_map(|m| m.display_name)
            .collect()
    };
    assert_eq!(names(find(&admin, "").await), ["Boris", "Bo_100%", "Ada"]);
    assert_eq!(names(find(&admin, " bo ").await), ["Boris", "Bo_100%"]);
    assert_eq!(
        names(find(&admin, "_").await),
        ["Bo_100%"],
        "not a wildcard"
    );
    assert_eq!(names(find(&admin, &bo.to_string()).await), ["Bo_100%"]);
    assert!(find(&admin, "bo@example.com").await.members.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_admins_get_in() {
    let app = TestApp::start().await;
    let (ada, ada_id) = app.member("Ada", "ada@example.com").await;
    let account = format!("/api/admin/accounts/{ada_id}");
    for (browser, status, code) in [
        (&ada, 403, ErrorCode::NotAdmin),
        (&app.browser(), 401, ErrorCode::SignedOut),
    ] {
        for response in [
            browser.get("/api/admin/accounts").await,
            browser.get("/api/admin/settings").await,
            browser.get("/api/admin/overview").await,
            browser.get(&account).await,
            browser.delete(&format!("{account}/devices")).await,
            browser.patch(&account, &json!({ "admin": true })).await,
            browser
                .patch("/api/admin/settings", &json!({ "signUpsOpen": false }))
                .await,
        ] {
            refused(status, code, error(response).await);
        }
    }
    assert!(!ada.me().await.admin);
    // Losing the character takes effect on the next request.
    let (bo, bo_id) = app.admin("Bo", "bo@example.com").await;
    let (_cy, cy_id) = app.member("Cy", "cy@example.com").await;
    change(&bo, cy_id, json!({ "admin": true })).await;
    change(&bo, bo_id, json!({ "admin": false })).await;
    assert_eq!(bo.get("/api/admin/accounts").await.status(), 403);
    refused(
        404,
        ErrorCode::NotFound,
        error(
            change(
                &app.admin("Di", "di@example.com").await.0,
                Uuid::now_v7(),
                json!({ "blocked": true }),
            )
            .await,
        )
        .await,
    );
}

async fn page(admin: &Browser, query: &str) -> Members {
    let response = admin.get(&format!("/api/admin/accounts?{query}")).await;
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn members_come_in_pages() {
    let app = TestApp::start().await;
    let (admin, _) = app.admin("Ada", "ada@example.com").await;
    for i in 0..51 {
        app.signed_in(&format!("Crowd {i}")).await;
    }
    let mut seen = Vec::new();
    for (number, size) in [(1, 25), (2, 25), (3, 1), (4, 0)] {
        let found = page(&admin, &format!("search=crowd&page={number}")).await;
        assert_eq!((found.members.len(), found.total), (size, 51));
        seen.extend(found.members.into_iter().map(|member| member.id));
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 51, "everyone is on one page");
    assert_eq!(page(&admin, "").await.total, 52);
    for odd in [
        "page=0",
        "page=-1",
        "page=x",
        "page=99999999999999999999",
        "show=odd",
    ] {
        let response = admin.get(&format!("/api/admin/accounts?{odd}")).await;
        refused(422, ErrorCode::InvalidRequest, error(response).await);
    }
    assert!(
        page(&admin, &format!("page={}", u32::MAX))
            .await
            .members
            .is_empty()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn members_can_be_narrowed_to_admins_or_blocked_people() {
    let app = TestApp::start().await;
    let (admin, ada) = app.admin("Ada", "ada@example.com").await;
    let (_, bo) = app.member("Bo", "bo@example.com").await;
    app.member("Cy", "cy@example.com").await;
    change(&admin, bo, json!({ "blocked": true })).await;
    let ids = |found: Members| found.members.iter().map(|m| m.id).collect::<Vec<_>>();
    assert_eq!(ids(page(&admin, "show=admins").await), [ada]);
    assert_eq!(ids(page(&admin, "show=blocked").await), [bo]);
    assert_eq!(page(&admin, "show=blocked&search=cy").await.total, 0);
    assert_eq!(page(&admin, "show=all").await.total, 3);

    let overview: Overview = admin.get("/api/admin/overview").await.json().await.unwrap();
    let expected = Overview {
        members: 3,
        joined_this_week: 3,
        admins: 1,
        blocked: 1,
        sign_ups_open: true,
    };
    assert_eq!(overview, expected);
    app.advance(jiff::SignedDuration::from_hours(24 * 8));
    let overview: Overview = admin.get("/api/admin/overview").await.json().await.unwrap();
    assert_eq!(overview.joined_this_week, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn details_show_activity_but_not_addresses() {
    let app = TestApp::start().await;
    let (admin, _) = app.admin("Ada", "ada@example.com").await;
    let (bo, id) = app.member("Bo", "bo@example.com").await;
    app.email_sign_in(&app.browser(), "bo@example.com").await;
    let path = format!("/api/admin/accounts/{id}");
    let text = admin.get(&path).await.text().await.unwrap();
    assert!(!text.contains("bo@example.com"), "{text}");
    let details: MemberDetails = serde_json::from_str(&text).unwrap();
    assert_eq!(details.member.id, id);
    assert_eq!(details.methods, [MethodKind::Email]);
    assert_eq!(details.devices, 2);
    assert!(details.last_seen_at.is_some());

    // Signing someone out everywhere doesn't keep them out.
    let ended = admin.delete(&format!("{path}/devices")).await;
    assert_eq!(ended.status(), 204);
    assert_eq!(bo.get("/api/me").await.status(), 401);
    let details: MemberDetails = admin.get(&path).await.json().await.unwrap();
    assert_eq!((details.devices, details.last_seen_at), (0, None));
    app.email_sign_in(&bo, "bo@example.com").await;

    for id in [Uuid::now_v7().to_string(), "odd".into()] {
        let path = format!("/api/admin/accounts/{id}");
        refused(
            404,
            ErrorCode::NotFound,
            error(admin.get(&path).await).await,
        );
        let ended = admin.delete(&format!("{path}/devices")).await;
        refused(404, ErrorCode::NotFound, error(ended).await);
    }
}
