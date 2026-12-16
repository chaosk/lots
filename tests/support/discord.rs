//! A stand-in for Discord's sign-in, so tests never reach the real one.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use reqwest::{Response, Url};
use serde_json::{Value, json};

use super::{Browser, sent_to};

pub const CLIENT_ID: &str = "lots-app";
pub const CLIENT_SECRET: &str = "kept-secret";
/// What Discord calls everyone here. LOTS should never keep or show it.
pub const USERNAME: &str = "discord-username";
pub const TOKEN: &str = "discord-token";

#[derive(Clone)]
pub struct FakeDiscord {
    pub url: String,
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {
    /// Codes handed out, with who approved and for which return address.
    codes: HashMap<String, (String, String)>,
    made: usize,
    down: bool,
}

impl FakeDiscord {
    pub async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fake = Self {
            url: format!("http://{}", listener.local_addr().unwrap()),
            inner: Arc::default(),
        };
        let app = Router::new()
            .route("/api/oauth2/token", post(token))
            .route("/api/v10/users/@me", get(whoami))
            .with_state(fake.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        fake
    }

    pub fn settings(&self) -> [(&str, &str); 3] {
        [
            ("LOTS_DISCORD_CLIENT_ID", CLIENT_ID),
            ("LOTS_DISCORD_CLIENT_SECRET", CLIENT_SECRET),
            ("LOTS_DISCORD_URL", &self.url),
        ]
    }

    pub fn set_down(&self, down: bool) {
        self.inner.lock().unwrap().down = down;
    }

    /// What someone does on Discord's page: checks it, then approves as `id`.
    /// Gives the path that Discord sends their browser back to.
    pub fn approve(&self, page: &str, id: &str) -> String {
        let (redirect, state) = self.read(page);
        let mut inner = self.inner.lock().unwrap();
        inner.made += 1;
        let code = format!("discord-code-{}", inner.made);
        inner
            .codes
            .insert(code.clone(), (id.into(), redirect.clone()));
        format!("{}?code={code}&state={state}", path(&redirect))
    }

    pub fn cancel(&self, page: &str) -> String {
        let (redirect, state) = self.read(page);
        format!("{}?error=access_denied&state={state}", path(&redirect))
    }

    fn read(&self, page: &str) -> (String, String) {
        let page = Url::parse(page).unwrap();
        assert!(page.as_str().starts_with(&self.url));
        assert_eq!(page.path(), "/oauth2/authorize");
        let query: HashMap<_, _> = page.query_pairs().into_owned().collect();
        assert_eq!(query["client_id"], CLIENT_ID);
        assert_eq!(query["response_type"], "code");
        assert_eq!(query["scope"], "identify");
        (query["redirect_uri"].clone(), query["state"].clone())
    }

    /// The whole visit: starting at `start`, approving, and coming back.
    pub async fn visit(&self, browser: &Browser, start: &str, id: &str) -> Response {
        let page = sent_to(&browser.get(start).await);
        browser.get(&self.approve(&page, id)).await
    }
}

fn path(address: &str) -> String {
    Url::parse(address).unwrap().path().to_string()
}

async fn token(
    State(fake): State<FakeDiscord>,
    Form(asked): Form<HashMap<String, String>>,
) -> (StatusCode, Json<Value>) {
    let mut inner = fake.inner.lock().unwrap();
    if inner.down {
        return (StatusCode::BAD_GATEWAY, Json(json!("down")));
    }
    let known = asked.get("client_id").map(String::as_str) == Some(CLIENT_ID)
        && asked.get("client_secret").map(String::as_str) == Some(CLIENT_SECRET)
        && asked.get("grant_type").map(String::as_str) == Some("authorization_code");
    match inner.codes.remove(&asked["code"]) {
        Some((id, redirect)) if known && asked["redirect_uri"] == redirect => (
            StatusCode::OK,
            Json(json!({
                "access_token": format!("{TOKEN}-{id}"),
                "token_type": "Bearer",
                "expires_in": 604800,
                "refresh_token": TOKEN,
                "scope": "identify",
            })),
        ),
        _ => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid_grant" })),
        ),
    }
}

async fn whoami(headers: HeaderMap) -> (StatusCode, Json<Value>) {
    let id = headers["authorization"]
        .to_str()
        .unwrap()
        .strip_prefix(&format!("Bearer {TOKEN}-"))
        .map(str::to_string);
    match id {
        Some(id) => (
            StatusCode::OK,
            Json(json!({ "id": id, "username": USERNAME, "global_name": USERNAME })),
        ),
        None => (StatusCode::UNAUTHORIZED, Json(json!({}))),
    }
}
