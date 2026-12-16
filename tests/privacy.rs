//! What must never be written down or shown to someone else.

mod support;

use std::io::Write;
use std::sync::{Arc, Mutex};

use serde_json::json;
use support::discord::{CLIENT_SECRET, FakeDiscord, TOKEN, USERNAME};
use support::{TestApp, sent_to};

const ADA: &str = "100000000000000001";

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn logs_and_answers_to_others_hold_nothing_private() {
    let log = Log::default();
    let writer = log.clone();
    tracing_subscriber::fmt()
        .with_env_filter("debug")
        .with_writer(move || writer.clone())
        .init();

    let discord = FakeDiscord::start().await;
    let app = TestApp::start_with(&discord.settings()).await;
    let (ada, ada_id) = app.member("Ada", "ada@example.com").await;
    let used = app.code_sent_to("ada@example.com");
    discord.visit(&ada, "/auth/discord/link", ADA).await;
    let (admin, _) = app.admin("Bo", "bo@example.com").await;

    // What an admin, the most trusted stranger, is told. Includes refusals.
    let mut told = String::new();
    admin
        .post(
            "/api/me/methods/email",
            &json!({ "address": "ada@example.com" }),
        )
        .await;
    let taken = app.code_sent_to("ada@example.com");
    for response in [
        admin.get("/api/admin/accounts").await,
        admin.get("/api/admin/accounts?search=ada").await,
        admin.get("/api/admin/settings").await,
        admin
            .patch(
                &format!("/api/admin/accounts/{ada_id}"),
                &json!({ "admin": true }),
            )
            .await,
        admin.confirm(&taken).await,
        admin.confirm(&used).await,
        admin.get("/api/me/sessions").await,
        discord.visit(&admin, "/auth/discord/link", ADA).await,
        admin.get("/api/me").await,
    ] {
        told += &format!("{:?}\n", response.headers());
        told += &response.text().await.unwrap();
    }
    assert!(told.contains("Ada"), "the checks below saw something");
    for private in ["ada@example.com", ADA, USERNAME, TOKEN] {
        assert!(!told.contains(private), "{private} in {told}");
    }

    // Things going wrong are logged, without saying who they happened to.
    app.outbox.set_broken(true);
    ada.ask_for_link("ada@example.com").await;
    discord.set_down(true);
    let back = discord.visit(&app.browser(), "/auth/discord", ADA).await;
    assert_eq!(sent_to(&back), "/?problem=discord_unavailable");

    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("asking Discord"), "{log}");
    for private in [
        "ada@example.com",
        "bo@example.com",
        "Ada",
        ADA,
        USERNAME,
        TOKEN,
        CLIENT_SECRET,
        "discord-code-",
        &used,
        &taken,
    ] {
        assert!(!log.contains(private), "{private} in the log");
    }
}
