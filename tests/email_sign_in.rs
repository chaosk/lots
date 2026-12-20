//! Signing in with a single-use email link.

mod support;

use jiff::SignedDuration;
use lots_types::{ErrorCode, LinkFor, LinkUsed, Me};
use serde_json::json;
use support::{TestApp, error, refused};

#[tokio::test(flavor = "multi_thread")]
async fn a_link_signs_in_once_and_opens_the_same_account_later() {
    let app = TestApp::start().await;
    let laptop = app.browser();
    let first = app.email_sign_in(&laptop, "ada@example.com").await;
    assert_eq!(first.methods[0].address.as_deref(), Some("ada@example.com"));
    let me: Me = laptop.get("/api/me").await.json().await.unwrap();
    assert_eq!(me, first);

    // Capitals and spaces around an address don't make another person.
    let phone = app.browser();
    assert_eq!(phone.ask_for_link("  Ada@Example.COM ").await.status(), 202);
    let code = app.code_sent_to("ada@example.com");
    let again: Me = phone.confirm(&code).await.json().await.unwrap();
    assert_eq!(again.id, first.id);

    refused(
        410,
        ErrorCode::LinkExpired,
        error(app.browser().confirm(&code).await).await,
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_signs_in_the_device_it_is_opened_on() {
    let app = TestApp::start().await;
    let (asked, opened) = (app.browser(), app.browser());
    asked.ask_for_link("ada@example.com").await;
    let code = app.code_sent_to("ada@example.com");
    assert_eq!(opened.confirm(&code).await.status(), 200);
    assert_eq!(opened.get("/api/me").await.status(), 200);
    assert_eq!(asked.get("/api/me").await.status(), 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_leads_back_to_the_page_it_was_asked_for_on() {
    let app = TestApp::start().await;
    let cases = [
        ("/sessions/k7mr-2xpd", "/sessions/k7mr-2xpd"),
        ("", "/"),
        ("https://elsewhere.example/", "/"),
        ("//elsewhere.example/", "/"),
    ];
    for (number, (asked, leads_to)) in cases.into_iter().enumerate() {
        let (browser, address) = (app.browser(), format!("ada{number}@example.com"));
        let body = json!({ "address": address, "return": asked });
        assert_eq!(browser.post("/api/auth/email", &body).await.status(), 202);
        let used = browser.confirm(&app.code_sent_to(&address)).await;
        let used: LinkUsed = used.json().await.unwrap();
        assert_eq!(used.return_page, leads_to, "{asked}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn old_replaced_and_invented_links_do_not_work() {
    let app = TestApp::start().await;
    let browser = app.browser();
    browser.ask_for_link("ada@example.com").await;
    let replaced = app.code_sent_to("ada@example.com");
    browser.ask_for_link("ada@example.com").await;
    let current = app.code_sent_to("ada@example.com");
    assert_ne!(replaced, current);
    for code in [replaced.as_str(), "invented", ""] {
        refused(
            410,
            ErrorCode::LinkExpired,
            error(browser.confirm(code).await).await,
        );
    }
    app.advance(SignedDuration::from_mins(15));
    refused(
        410,
        ErrorCode::LinkExpired,
        error(browser.confirm(&current).await).await,
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn one_link_used_twice_at_once_signs_in_once() {
    let app = TestApp::start().await;
    let (a, b) = (app.browser(), app.browser());
    a.ask_for_link("ada@example.com").await;
    let code = app.code_sent_to("ada@example.com");
    let (first, second) = tokio::join!(a.confirm(&code), b.confirm(&code));
    let mut statuses = [first.status().as_u16(), second.status().as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 410]);
}

#[tokio::test(flavor = "multi_thread")]
async fn asking_for_a_link_does_not_say_whether_an_account_exists() {
    let app = TestApp::start().await;
    app.email_sign_in(&app.browser(), "known@example.com").await;
    let mut answers = Vec::new();
    for address in ["known@example.com", "unknown@example.com"] {
        let response = app.browser().ask_for_link(address).await;
        answers.push((response.status(), response.text().await.unwrap()));
    }
    assert_eq!(answers[0], answers[1]);
    let mail = app.outbox.mail();
    let [.., known, unknown] = mail.as_slice() else {
        panic!("two emails")
    };
    assert_eq!(known.subject, unknown.subject);
}

#[tokio::test(flavor = "multi_thread")]
async fn unusable_addresses_are_refused() {
    let app = TestApp::start().await;
    let long = format!("{}@example.com", "a".repeat(300));
    for address in [
        "",
        "ada",
        "ada@",
        "a b@example.com",
        "ada@example.com\nBcc: x@y.z",
        &long,
    ] {
        refused(
            422,
            ErrorCode::InvalidRequest,
            error(app.browser().ask_for_link(address).await).await,
        );
    }
    assert!(app.outbox.mail().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn one_address_gets_five_emails_an_hour() {
    let app = TestApp::start().await;
    let mut browser = app.browser();
    for i in 0..5 {
        browser.address = Some(format!("203.0.113.{i}"));
        assert_eq!(browser.ask_for_link("ada@example.com").await.status(), 202);
    }
    let body = refused(
        429,
        ErrorCode::TooManyRequests,
        error(browser.ask_for_link("ADA@example.com").await).await,
    );
    let wait = body.retry_after_seconds.unwrap();
    assert!((1..=3600).contains(&wait), "{wait}");
    assert_eq!(app.outbox.mail().len(), 5);
    assert_eq!(browser.ask_for_link("bo@example.com").await.status(), 202);

    app.advance(SignedDuration::from_secs(wait as i64 + 1));
    assert_eq!(browser.ask_for_link("ada@example.com").await.status(), 202);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_place_can_ask_twenty_times_an_hour() {
    let app = TestApp::start().await;
    let mut browser = app.browser();
    browser.address = Some("203.0.113.1".into());
    for i in 0..20 {
        let response = browser.ask_for_link(&format!("p{i}@example.com")).await;
        assert_eq!(response.status(), 202);
    }
    refused(
        429,
        ErrorCode::TooManyRequests,
        error(browser.ask_for_link("one-more@example.com").await).await,
    );
    browser.address = Some("203.0.113.2".into());
    assert_eq!(browser.ask_for_link("bo@example.com").await.status(), 202);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mail_failure_is_reported() {
    let app = TestApp::start().await;
    app.outbox.set_broken(true);
    refused(
        503,
        ErrorCode::EmailUnavailable,
        error(app.browser().ask_for_link("ada@example.com").await).await,
    );
    app.outbox.set_broken(false);
    app.email_sign_in(&app.browser(), "ada@example.com").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_again_signs_the_browser_out_first() {
    let app = TestApp::start().await;
    let browser = app.signed_in("Ada").await;
    app.email_sign_in(&browser, "bo@example.com").await;
    // The cookie it had before no longer opens Ada's account.
    refused(
        401,
        ErrorCode::SignedOut,
        error(browser.get("/api/me").await).await,
    );
}

/// The page a link opens says which address it is for, before it is used.
#[tokio::test(flavor = "multi_thread")]
async fn a_link_says_which_address_it_is_for_without_being_used() {
    let app = TestApp::start().await;
    let browser = app.browser();
    browser.ask_for_link("Ada@example.com").await;
    let code = app.code_sent_to("ada@example.com");
    let body = json!({ "code": code });
    let look = || browser.post("/api/auth/email/look", &body);
    let link: LinkFor = look().await.json().await.unwrap();
    assert_eq!(link.address, "ada@example.com");
    assert_eq!(browser.confirm(&code).await.status(), 200);
    // Once used, it says nothing.
    refused(410, ErrorCode::LinkExpired, error(look().await).await);
    let invented = json!({ "code": "nothing-like-it" });
    let answer = browser.post("/api/auth/email/look", &invented).await;
    refused(410, ErrorCode::LinkExpired, error(answer).await);
}
