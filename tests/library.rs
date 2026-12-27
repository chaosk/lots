//! Keeping rules packs and scripts (User Story 1, FR-001 to FR-006, FR-038 to
//! FR-041).

mod support;

use diesel::QueryableByName;
use diesel::sql_types::BigInt;
use diesel_async::RunQueryDsl;
use lots_types::sessions::{FileDetails, Imported, LibraryEntry};
use lots_types::{ErrorBody, ErrorCode};
use serde_json::{Value, json};
use support::live::{PACK, SCRIPT};
use support::{Browser, TestApp, error, refused};
use uuid::Uuid;

#[derive(QueryableByName)]
struct Count {
    #[diesel(sql_type = BigInt)]
    count: i64,
}

async fn contents_kept(app: &TestApp) -> i64 {
    let row: Count = diesel::sql_query("SELECT count(*) AS count FROM content")
        .get_result(&mut app.db().await)
        .await
        .unwrap();
    row.count
}

async fn list(browser: &Browser, path: &str) -> Vec<LibraryEntry> {
    browser.get(path).await.json().await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn files_are_imported_listed_and_removed() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let files = ada.import().await;
    let packs = list(&ada, "/api/packs").await;
    assert_eq!((packs.len(), packs[0].name.as_str()), (1, "Lighthouse"));
    let scripts = list(&ada, "/api/scripts").await;
    assert_eq!(
        (scripts.len(), scripts[0].name.as_str()),
        (1, "Night at Gull Rock")
    );
    assert_eq!(scripts[0].pack, Some(files.pack));

    // Importing the same file again doesn't list it twice.
    assert_eq!(ada.import().await.script, files.script);
    assert_eq!(list(&ada, "/api/scripts").await.len(), 1);

    assert_eq!(
        ada.delete(&format!("/api/packs/{}", files.pack))
            .await
            .status(),
        204
    );
    assert!(list(&ada, "/api/packs").await.is_empty());
    // The script stays, without a pack.
    assert_eq!(list(&ada, "/api/scripts").await[0].pack, None);
    assert_eq!(
        ada.delete(&format!("/api/scripts/{}", files.script))
            .await
            .status(),
        204
    );
    assert_eq!(
        ada.delete(&format!("/api/scripts/{}", files.script))
            .await
            .status(),
        404
    );
    assert_eq!(contents_kept(&app).await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn unsupported_features_are_listed() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let mut pack: Value = serde_json::from_str(PACK).unwrap();
    pack["music"] = json!("loud");
    let response = ada
        .post("/api/packs", &json!({ "text": pack.to_string() }))
        .await;
    let imported: Imported = response.json().await.unwrap();
    assert!(imported.unsupported[0].contains("music"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_file_lists_every_problem_and_saves_nothing() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let files = ada.import().await;
    let script = json!([
        "nobody", "cook", "cook",
        { "id": "odd", "name": "Odd", "team": "crw", "ability": "" }
    ]);
    let body = json!({ "text": script.to_string(), "pack": files.pack });
    let refusal = refused(
        422,
        ErrorCode::FileRefused,
        error(ada.post("/api/scripts", &body).await).await,
    );
    let paths: Vec<&str> = refusal
        .errors
        .iter()
        .map(|problem| problem.path.as_str())
        .collect();
    assert_eq!(paths, ["[0]", "[2]", "[3].team"]);
    assert_eq!(list(&ada, "/api/scripts").await.len(), 1);

    let refusal = error(ada.post("/api/packs", &json!({ "text": "{" })).await).await;
    refused(422, ErrorCode::FileRefused, refusal);
    assert_eq!(list(&ada, "/api/packs").await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn files_up_to_the_limit_fit_through() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    // Line breaks take twice the session on the way.
    let padded = format!("{PACK}{}", "\n".repeat(2 * 1024 * 1024 - PACK.len()));
    assert_eq!(
        ada.post("/api/packs", &json!({ "text": padded }))
            .await
            .status(),
        200
    );
    let refusal = error(
        ada.post("/api/packs", &json!({ "text": format!("{padded}\n") }))
            .await,
    )
    .await;
    let refusal = refused(422, ErrorCode::FileRefused, refusal);
    assert!(refusal.errors[0].message.contains("2 MB"));
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_else_can_tell_that_a_file_exists() {
    let app = TestApp::start().await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let (admin, _) = app.admin("Cy", "cy@example.com").await;
    let files = ada.import().await;
    for other in [&bo, &admin] {
        assert!(list(other, "/api/packs").await.is_empty());
        assert!(list(other, "/api/scripts").await.is_empty());
        for (path, id) in [("packs", files.pack), ("scripts", files.script)] {
            let real: (u16, ErrorBody) =
                error(other.delete(&format!("/api/{path}/{id}")).await).await;
            let made_up = error(
                other
                    .delete(&format!("/api/{path}/{}", Uuid::now_v7()))
                    .await,
            )
            .await;
            assert_eq!(real, made_up);
            assert_eq!(real.0, 404);
        }
        let with_hers = json!({ "text": SCRIPT, "pack": files.pack });
        refused(
            404,
            ErrorCode::NotFound,
            error(other.post("/api/scripts", &with_hers).await).await,
        );
    }
    // A pack isn't a script.
    assert_eq!(
        ada.delete(&format!("/api/scripts/{}", files.pack))
            .await
            .status(),
        404
    );
    assert_eq!(list(&ada, "/api/packs").await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_named_members_have_a_library() {
    let app = TestApp::start().await;
    let stranger = app.browser();
    let nameless = app.browser();
    app.email_sign_in(&nameless, "new@example.com").await;
    for path in ["/api/packs", "/api/scripts", "/api/sessions"] {
        refused(
            401,
            ErrorCode::SignedOut,
            error(stranger.get(path).await).await,
        );
        refused(
            403,
            ErrorCode::NameNeeded,
            error(nameless.get(path).await).await,
        );
        let body = json!({ "text": PACK, "pack": Uuid::nil(), "script": Uuid::nil() });
        refused(
            401,
            ErrorCode::SignedOut,
            error(stranger.post(path, &body).await).await,
        );
        refused(
            403,
            ErrorCode::NameNeeded,
            error(nameless.post(path, &body).await).await,
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn files_can_be_looked_at_and_downloaded_as_they_were() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let files = ada.import().await;

    let path = format!("/api/packs/{}", files.pack);
    let pack: FileDetails = ada.get(&path).await.json().await.unwrap();
    assert_eq!(pack.entry.name, "Lighthouse");
    let content = pack.content.unwrap();
    let all = serde_json::from_str::<Value>(PACK).unwrap()["characters"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(content.characters.len(), all);

    let script_path = format!("/api/scripts/{}", files.script);
    let script: FileDetails = ada.get(&script_path).await.json().await.unwrap();
    assert_eq!(script.entry.pack, Some(files.pack));
    let content = script.content.unwrap();
    assert_eq!(content.script.name, "Night at Gull Rock");
    assert!(content.character("gullfeeder").is_some());

    for (path, text, name) in [
        (&path, PACK, "lighthouse.json"),
        (&script_path, SCRIPT, "night-at-gull-rock.json"),
    ] {
        let answer = ada.get(&format!("{path}/file")).await;
        assert_eq!(answer.status(), 200);
        let header = |name: &str| answer.headers()[name].to_str().unwrap().to_string();
        assert_eq!(
            header("content-disposition"),
            format!("attachment; filename=\"{name}\"")
        );
        assert_eq!(header("content-type"), "application/json");
        assert_eq!(header("x-content-type-options"), "nosniff");
        assert_eq!(header("cache-control"), "no-store");
        assert_eq!(answer.text().await.unwrap(), text);
    }

    // Without its pack, a script can only be downloaded.
    ada.delete(&path).await;
    let script: FileDetails = ada.get(&script_path).await.json().await.unwrap();
    assert_eq!((script.content, script.entry.pack), (None, None));
    let file = ada.get(&format!("{script_path}/file")).await;
    assert_eq!(file.text().await.unwrap(), SCRIPT);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_gets_a_plain_file_name() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    for (name, file) in [
        ("../a \"b\"\r\nX: y", "a-b-x-y.json"),
        ("\u{707f}\u{53f0}", "rules-pack.json"),
    ] {
        let mut pack: Value = serde_json::from_str(PACK).unwrap();
        pack["name"] = json!(name);
        let added = ada
            .post("/api/packs", &json!({ "text": pack.to_string() }))
            .await;
        let added: Imported = added.json().await.unwrap();
        let answer = ada
            .get(&format!("/api/packs/{}/file", added.entry.id))
            .await;
        assert_eq!(
            answer.headers()["content-disposition"],
            format!("attachment; filename=\"{file}\"").as_str()
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_else_can_look_at_a_file() {
    let app = TestApp::start().await;
    let (ada, _) = app.member("Ada", "ada@example.com").await;
    let (bo, _) = app.member("Bo", "bo@example.com").await;
    let (admin, _) = app.admin("Cy", "cy@example.com").await;
    let files = ada.import().await;
    for (path, id) in [("packs", files.pack), ("scripts", files.script)] {
        for end in ["", "/file"] {
            let real = format!("/api/{path}/{id}{end}");
            let made_up = format!("/api/{path}/{}{end}", Uuid::now_v7());
            for other in [&bo, &admin] {
                let answer = error(other.get(&real).await).await;
                assert_eq!(answer, error(other.get(&made_up).await).await);
                refused(404, ErrorCode::NotFound, answer);
            }
            refused(
                401,
                ErrorCode::SignedOut,
                error(app.browser().get(&real).await).await,
            );
        }
    }
    // A script isn't a pack.
    let wrong = format!("/api/packs/{}", files.script);
    assert_eq!(ada.get(&wrong).await.status(), 404);
}

/// A file kept somewhere else, as a link would lead to.
async fn elsewhere() -> String {
    use axum::Router;
    use axum::routing::get;
    let big = "[\"cook\"]".to_string() + &" ".repeat(512 * 1024);
    let routes = Router::new()
        .route("/gull-rock.json", get(|| async { SCRIPT }))
        .route(
            "/page",
            get(|| async { "<!doctype html><title>A script</title>" }),
        )
        .route("/big.json", get(move || async move { big }))
        .route(
            "/moved",
            get(|| async { axum::response::Redirect::temporary("/gull-rock.json") }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    format!("http://{address}")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_version_takes_the_place_of_a_file() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let files = ada.import().await;
    let session = ada.start_session().await;
    let mut pack: Value = serde_json::from_str(PACK).unwrap();
    pack["name"] = json!("Lighthouse, again");
    let path = format!("/api/packs/{}", files.pack);
    let new: Imported = ada
        .put(&path, &json!({ "text": pack.to_string() }))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!((new.entry.id, new.unchanged), (files.pack, false));
    assert!(new.entry.updated_at.is_some());
    assert!(new.broken.is_empty());
    let packs = list(&ada, "/api/packs").await;
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].name, "Lighthouse, again");
    // Its script is still for it, and the session plays with what it had.
    assert_eq!(list(&ada, "/api/scripts").await[0].pack, Some(files.pack));
    let played = format!("{}/content", ada.session(&session).await);
    let played: Value = ada.get(&played).await.json().await.unwrap();
    assert_eq!(played["pack"]["name"], "Lighthouse");
    // Only the text the library and the session keep is left.
    assert_eq!(contents_kept(&app).await, 3);

    // The same text again changes nothing.
    let again: Imported = ada
        .put(&path, &json!({ "text": pack.to_string() }))
        .await
        .json()
        .await
        .unwrap();
    assert!(again.unchanged);

    // A pack that no longer has its script's characters says so.
    pack["characters"] = json!([pack["characters"][0].clone()]);
    let fewer: Imported = ada
        .put(&path, &json!({ "text": pack.to_string() }))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(fewer.broken, ["Night at Gull Rock"]);

    // Another file's text is that file.
    let other = ada
        .post("/api/packs", &json!({ "text": PACK }))
        .await
        .json::<Imported>()
        .await
        .unwrap();
    let refusal = refused(
        422,
        ErrorCode::FileRefused,
        error(ada.put(&path, &json!({ "text": PACK })).await).await,
    );
    assert!(refusal.errors[0].message.contains(&other.entry.name));

    // A new version of a script may be for another pack.
    let script = format!("/api/scripts/{}", files.script);
    let body = json!({ "text": SCRIPT, "pack": other.entry.id });
    let moved: Imported = ada.put(&script, &body).await.json().await.unwrap();
    assert_eq!(moved.entry.pack, Some(other.entry.id));
    assert!(moved.unchanged);
    // Nobody else's file can be replaced.
    let bo = app.signed_in("Bo").await;
    assert_eq!(bo.put(&script, &body).await.status(), 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_comes_from_a_link_and_can_be_fetched_again() {
    let app = TestApp::start_with(&[("LOTS_PRIVATE_LINKS", "true")]).await;
    let ada = app.signed_in("Ada").await;
    let files = ada.import().await;
    ada.delete(&format!("/api/scripts/{}", files.script)).await;
    let site = elsewhere().await;
    let link = format!("{site}/gull-rock.json");
    let body = json!({ "link": link, "pack": files.pack });
    let imported: Imported = ada.post("/api/scripts", &body).await.json().await.unwrap();
    assert_eq!(imported.entry.name, "Night at Gull Rock");
    assert_eq!(imported.entry.link.as_deref(), Some(link.as_str()));
    assert_eq!(list(&ada, "/api/scripts").await[0].link, Some(link.clone()));

    let path = format!("/api/scripts/{}", imported.entry.id);
    let again: Imported = ada.put(&path, &body).await.json().await.unwrap();
    assert!(again.unchanged);
    // A file from the device is from no link.
    let body = json!({ "text": SCRIPT, "pack": files.pack });
    let own: Imported = ada.put(&path, &body).await.json().await.unwrap();
    assert_eq!(own.entry.link, None);
    // A link may send you on.
    let moved = json!({ "link": format!("{site}/moved"), "pack": files.pack });
    assert_eq!(ada.put(&path, &moved).await.status(), 200);

    for (path, said) in [
        ("/page", "web page"),
        ("/big.json", "over 512 KB"),
        ("/nothing.json", "Nothing is at that link"),
    ] {
        let body = json!({ "link": format!("{site}{path}"), "pack": files.pack });
        let refusal = refused(
            422,
            ErrorCode::FileRefused,
            error(ada.post("/api/scripts", &body).await).await,
        );
        assert!(
            refusal.errors[0].message.contains(said),
            "{path}: {refusal:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_cant_reach_into_the_servers_own_network() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let files = ada.import().await;
    let site = elsewhere().await;
    let local = site.replace("http://127.0.0.1", "https://localhost");
    for link in [
        format!("{site}/gull-rock.json"),
        format!("{local}/gull-rock.json"),
        "https://169.254.169.254/latest/meta-data".into(),
        "https://[::1]/gull-rock.json".into(),
    ] {
        let body = json!({ "link": link, "pack": files.pack });
        let refusal = refused(
            422,
            ErrorCode::FileRefused,
            error(ada.post("/api/scripts", &body).await).await,
        );
        let said = &refusal.errors[0].message;
        assert!(
            said.contains("https") || said.contains("private network"),
            "{link}: {said}"
        );
    }
    assert_eq!(list(&ada, "/api/scripts").await.len(), 1);
}

/// The example pack under another name.
async fn pack_named(browser: &Browser, name: &str) -> Uuid {
    let mut pack: Value = serde_json::from_str(PACK).unwrap();
    pack["name"] = json!(name);
    let response = browser
        .post("/api/packs", &json!({ "text": pack.to_string() }))
        .await;
    let imported: Imported = response.json().await.unwrap();
    imported.entry.id
}

async fn names(browser: &Browser) -> Vec<String> {
    let packs = list(browser, "/api/packs").await;
    packs.into_iter().map(|entry| entry.name).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn files_stay_in_the_order_they_are_put_in() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let mut ids = Vec::new();
    for name in ["One", "Two", "Three"] {
        ids.push(pack_named(&ada, name).await);
        app.advance(jiff::SignedDuration::from_secs(1));
    }
    // Newest first, until they are moved.
    assert_eq!(names(&ada).await, ["Three", "Two", "One"]);
    let order = |ids: Vec<Uuid>| json!({ "ids": ids });
    let put = ada.put("/api/packs/order", &order(ids.clone())).await;
    assert_eq!(put.status(), 204);
    assert_eq!(names(&ada).await, ["One", "Two", "Three"]);

    // A new one comes first, and one left out of the order goes first too.
    pack_named(&ada, "Four").await;
    assert_eq!(names(&ada).await, ["Four", "One", "Two", "Three"]);
    let put = ada
        .put("/api/packs/order", &order(vec![ids[2], ids[0]]))
        .await;
    assert_eq!(put.status(), 204);
    assert_eq!(names(&ada).await, ["Four", "Two", "Three", "One"]);

    // Someone else's ids change nothing of theirs, and scripts are apart.
    let bo = app.signed_in("Bo").await;
    let theirs = pack_named(&bo, "Bo's").await;
    let put = ada
        .put("/api/packs/order", &order(vec![theirs, ids[0]]))
        .await;
    assert_eq!(put.status(), 204);
    assert_eq!(names(&bo).await, ["Bo's"]);
    // Hers that it leaves out go first, newest first.
    assert_eq!(names(&ada).await, ["Four", "Three", "Two", "One"]);
    let put = ada.put("/api/scripts/order", &order(ids.clone())).await;
    assert_eq!(put.status(), 204);

    // It takes a list.
    let put = ada.put("/api/packs/order", &json!({ "ids": "One" })).await;
    assert_eq!(put.status(), 422);
}
