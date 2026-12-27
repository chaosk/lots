//! Files an admin makes public (specs/008-public-library).

mod support;

use lots_types::ErrorCode;
use lots_types::sessions::{Imported, LibraryEntry, SessionSummary};
use serde_json::{Value, json};
use support::live::{PACK, SCRIPT};
use support::{Browser, error, refused};
use uuid::Uuid;

async fn list(browser: &Browser, path: &str) -> Vec<LibraryEntry> {
    browser.get(path).await.json().await.unwrap()
}

async fn make(browser: &Browser, kind: &str, id: Uuid, public: bool) -> reqwest::Response {
    let path = format!("/api/{kind}/{id}/public");
    browser.put(&path, &json!({ "public": public })).await
}

/// The name of the script a session plays, if it has one.
async fn played(browser: &Browser, code: &str) -> Option<String> {
    let path = format!("{}/content", browser.session(code).await);
    let content: Value = browser.get(&path).await.json().await.unwrap();
    content["script"]["name"].as_str().map(str::to_string)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_public_script_and_its_pack_are_for_every_member() {
    let app = support::TestApp::start().await;
    let (admin, _) = app.admin("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let files = admin.import().await;
    assert!(list(&bo, "/api/scripts").await.is_empty());

    // FR-002: the script brings its pack.
    let made = make(&admin, "scripts", files.script, true).await;
    assert_eq!(made.status(), 200);
    let made: LibraryEntry = made.json().await.unwrap();
    assert!(made.public && !made.theirs);
    let packs = list(&bo, "/api/packs").await;
    let scripts = list(&bo, "/api/scripts").await;
    assert_eq!((packs.len(), scripts.len()), (1, 1));
    assert!(packs[0].public && packs[0].theirs);
    assert_eq!(scripts[0].pack, Some(files.pack));
    // The admin's own list says they are theirs and public.
    let own = list(&admin, "/api/packs").await;
    assert!(own[0].public && !own[0].theirs);

    // FR-003: opened, downloaded and played with.
    for (kind, id) in [("packs", files.pack), ("scripts", files.script)] {
        assert_eq!(bo.get(&format!("/api/{kind}/{id}")).await.status(), 200);
        assert_eq!(
            bo.get(&format!("/api/{kind}/{id}/file")).await.status(),
            200
        );
    }
    bo.create("pubs").await;
    let path = format!("{}/content", bo.session("pubs").await);
    assert_eq!(bo.put(&path, &files).await.status(), 204);
    assert_eq!(
        played(&bo, "pubs").await.as_deref(),
        Some("Night at Gull Rock")
    );

    // FR-005: a script of their own, read with the public pack.
    let body =
        json!({ "text": SCRIPT.replace("Night at Gull Rock", "Bo's Night"), "pack": files.pack });
    let own = bo.post("/api/scripts", &body).await;
    assert_eq!(own.status(), 200);
    let own: Imported = own.json().await.unwrap();
    assert!(!own.entry.public && !own.entry.theirs);
    assert!(
        list(&admin, "/api/scripts")
            .await
            .iter()
            .all(|entry| entry.id != own.entry.id)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_owner_changes_a_public_file_and_only_admins_make_one_public() {
    let app = support::TestApp::start().await;
    let (ada, _) = app.admin("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let (cy, _) = app.admin("Cy", "cy@example.com").await;
    let files = ada.import().await;
    assert_eq!(
        make(&ada, "scripts", files.script, true).await.status(),
        200
    );

    // FR-004: nobody else replaces or deletes it.
    for (kind, id) in [("packs", files.pack), ("scripts", files.script)] {
        let path = format!("/api/{kind}/{id}");
        refused(
            404,
            ErrorCode::NotFound,
            error(bo.delete(&path).await).await,
        );
        let text = if kind == "packs" { PACK } else { SCRIPT };
        let body = json!({ "text": text, "pack": files.pack });
        refused(
            404,
            ErrorCode::NotFound,
            error(bo.put(&path, &body).await).await,
        );
    }
    // FR-001: a member who isn't an admin makes nothing public or private.
    let own = bo.import().await;
    for (kind, id) in [("scripts", own.script), ("scripts", files.script)] {
        for public in [true, false] {
            let answer = error(make(&bo, kind, id, public).await).await;
            refused(403, ErrorCode::NotAdmin, answer);
        }
    }
    assert!(
        list(&cy, "/api/scripts")
            .await
            .iter()
            .all(|entry| entry.id != own.script)
    );

    // Another admin can only make it private.
    let theirs = make(&cy, "scripts", own.script, true).await;
    refused(404, ErrorCode::NotFound, error(theirs).await);
    assert_eq!(make(&cy, "packs", files.pack, false).await.status(), 200);

    // FR-006 and FR-007: the pack took its script with it, and both are gone for others.
    assert!(
        list(&bo, "/api/packs")
            .await
            .iter()
            .all(|entry| !entry.theirs)
    );
    assert!(
        list(&bo, "/api/scripts")
            .await
            .iter()
            .all(|entry| !entry.theirs)
    );
    for (kind, id) in [("packs", files.pack), ("scripts", files.script)] {
        let answer = error(bo.get(&format!("/api/{kind}/{id}")).await).await;
        refused(404, ErrorCode::NotFound, answer);
    }
    // They stay the owner's.
    let scripts = list(&ada, "/api/scripts").await;
    assert_eq!(scripts.len(), 1);
    assert!(!scripts[0].public);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_without_its_pack_isnt_made_public() {
    let app = support::TestApp::start().await;
    let (ada, _) = app.admin("Ada", "ada@example.com").await;
    let files = ada.import().await;
    assert_eq!(
        ada.delete(&format!("/api/packs/{}", files.pack))
            .await
            .status(),
        204
    );
    let (status, _) = error(make(&ada, "scripts", files.script, true).await).await;
    assert_eq!(status, 422);
    assert!(!list(&ada, "/api/scripts").await[0].public);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_public_pack_takes_its_public_scripts_out() {
    let app = support::TestApp::start().await;
    let (ada, _) = app.admin("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let files = ada.import().await;
    assert_eq!(
        make(&ada, "scripts", files.script, true).await.status(),
        200
    );
    assert_eq!(
        ada.delete(&format!("/api/packs/{}", files.pack))
            .await
            .status(),
        204
    );
    assert!(list(&bo, "/api/scripts").await.is_empty());
    assert!(!list(&ada, "/api/scripts").await[0].public);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_session_starts_with_public_files_while_they_are_public() {
    let app = support::TestApp::start().await;
    let (ada, _) = app.admin("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let files = ada.import().await;
    assert_eq!(
        make(&ada, "scripts", files.script, true).await.status(),
        200
    );
    bo.create("first").await;
    let path = format!("{}/content", bo.session("first").await);
    assert_eq!(bo.put(&path, &files).await.status(), 204);

    // FR-008, and 002 FR-047.
    let second: SessionSummary = bo.create("second").await.json().await.unwrap();
    assert_eq!(second.script.as_deref(), Some("Night at Gull Rock"));
    assert_eq!(
        make(&ada, "scripts", files.script, false).await.status(),
        200
    );
    let third = bo.create("third").await;
    assert_eq!(third.status(), 200);
    let third: SessionSummary = third.json().await.unwrap();
    assert_eq!(third.script, None);
    // A session that plays with it keeps it.
    assert_eq!(
        played(&bo, "first").await.as_deref(),
        Some("Night at Gull Rock")
    );
}
