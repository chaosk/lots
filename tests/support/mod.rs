//! A running LOTS with a database schema of its own.
#![allow(dead_code, reason = "each test file uses a part of this")]

pub mod discord;
pub mod live;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use diesel_async::SimpleAsyncConnection;
use jiff::SignedDuration;
use lots::accounts::codes;
use lots::clock::Clock;
use lots::config::Config;
use lots::discord::Discord;
use lots::email::{Mailer, Outbox};
use lots::serve::{self, Web};
use lots::sessions::{self, Sessions};
use lots::store::{self, Connection};
use lots::voice::{Recorder, Voice};
use lots_types::{ErrorBody, ErrorCode, Me};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, RequestBuilder, Response};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

pub struct TestApp {
    pub url: String,
    pub clock: Clock,
    pub outbox: Outbox,
    schema: String,
    address: SocketAddr,
    settings: HashMap<String, String>,
    /// Stands in for the voice server, if there is one.
    pub voice: Option<Recorder>,
    server: Option<(tokio::runtime::Runtime, Web)>,
    /// Another's database, which it keeps.
    beside: bool,
}

pub fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://lots:lots@127.0.0.1:5433/lots".into())
}

impl TestApp {
    pub async fn start() -> Self {
        Self::start_with(&[]).await
    }

    /// Starts with some settings of the test's own. There is already an admin,
    /// so nobody else becomes one by signing in.
    pub async fn start_with(settings: &[(&str, &str)]) -> Self {
        Self::with_an_admin(Self::start_new(settings).await).await
    }

    pub async fn start_with_voice() -> Self {
        let voice = Some(Recorder::default());
        Self::with_an_admin(Self::start_as(&[], voice).await).await
    }

    async fn with_an_admin(app: Self) -> Self {
        app.db()
            .await
            .batch_execute(&format!(
                "INSERT INTO accounts (id, display_name, admin, created_at)
                   VALUES ('{}', 'Earlier admin', true, now())",
                Uuid::nil()
            ))
            .await
            .unwrap();
        app
    }

    /// Starts a server that nobody has signed in to.
    pub async fn start_new(settings: &[(&str, &str)]) -> Self {
        Self::start_as(settings, None).await
    }

    async fn start_as(settings: &[(&str, &str)], voice: Option<Recorder>) -> Self {
        let schema = format!("lots_test_{}", Uuid::now_v7().simple());
        let mut conn = store::connect(&database_url(), None)
            .await
            .expect("the test database; run `docker compose up -d`");
        conn.batch_execute(&format!("CREATE SCHEMA {schema}"))
            .await
            .unwrap();

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mut app = Self {
            url: format!("http://{address}"),
            clock: Clock::default(),
            outbox: Outbox::default(),
            schema,
            address,
            settings: settings
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            voice,
            server: None,
            beside: false,
        };
        app.launch(listener).await;
        app
    }

    /// A LOTS that runs on its own at `url`, with its database at
    /// `DATABASE_URL`, as the load test can use. Nothing of it is deleted
    /// afterwards, and it can't be stopped or looked inside.
    pub fn outside(url: &str) -> Self {
        let host = url.trim_start_matches("http://").trim_end_matches('/');
        Self {
            url: url.trim_end_matches('/').to_string(),
            clock: Clock::default(),
            outbox: Outbox::default(),
            schema: "public".into(),
            address: host
                .parse()
                .expect("an address such as http://127.0.0.1:4190"),
            settings: HashMap::new(),
            voice: None,
            server: None,
            beside: true,
        }
    }

    /// The server's insides, if it runs in this process.
    pub fn web_here(&self) -> Option<&Web> {
        self.server.as_ref().map(|(_, web)| web)
    }

    /// Another server beside this one, as behind a load balancer: the same
    /// database, address for people, clock, mail and voice server.
    pub async fn beside(&self) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut other = Self {
            url: self.url.clone(),
            clock: self.clock.clone(),
            outbox: self.outbox.clone(),
            schema: self.schema.clone(),
            address: listener.local_addr().unwrap(),
            settings: self.settings.clone(),
            voice: self.voice.clone(),
            server: None,
            beside: true,
        };
        other.launch(listener).await;
        other
    }

    /// Runs the server on threads of its own, so that stopping it is as sudden
    /// as a crash.
    async fn launch(&mut self, listener: tokio::net::TcpListener) {
        let config = Config::read(|name| {
            if let Some(value) = self.settings.get(name) {
                return Some(value.clone());
            }
            Some(match name {
                "DATABASE_URL" => database_url(),
                "LOTS_PUBLIC_URL" => self.url.clone(),
                "LOTS_SMTP_URL" => "smtp://127.0.0.1:1".into(),
                "LOTS_MAIL_FROM" => "lots@lots.example".into(),
                // Lets a test stand in for people at different addresses.
                "LOTS_TRUSTED_PROXIES" => "127.0.0.1/32".into(),
                _ => return None,
            })
        })
        .unwrap();
        // Two are enough for a test. The load test asks for as many as the
        // machine it stands for has.
        let threads = self.settings.get("LOTS_TEST_THREADS");
        let threads = threads
            .and_then(|threads| threads.parse().ok())
            .unwrap_or(2);
        let connections = config.database_connections;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(threads)
            .enable_all()
            .build()
            .unwrap();
        let listener = listener.into_std().unwrap();
        let (clock, outbox, schema) =
            (self.clock.clone(), self.outbox.clone(), self.schema.clone());
        let voice = self.voice.clone().map(Voice::Recorder);
        let web = runtime
            .spawn(async move {
                let db = store::pool(&database_url(), Some(&schema), connections)
                    .await
                    .unwrap();
                let web = Web {
                    mailer: config.email.is_some().then_some(Mailer::Outbox(outbox)),
                    sessions: Sessions::new(clock.now()),
                    db,
                    clock,
                    discord: config
                        .discord
                        .clone()
                        .map(Discord::new)
                        .transpose()
                        .unwrap(),
                    voice,
                    config: Arc::new(config),
                };
                sessions::start(&web, &database_url(), Some(&schema))
                    .await
                    .unwrap();
                let app = serve::router(web.clone(), Router::new())
                    .into_make_service_with_connect_info::<SocketAddr>();
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
                web
            })
            .await
            .unwrap();
        self.server = Some((runtime, web));
    }

    /// Stops the server without warning, in the middle of whatever it does.
    pub fn crash(&mut self) {
        if let Some((runtime, _)) = self.server.take() {
            runtime.shutdown_background();
        }
    }

    /// Starts it again at the same address.
    pub async fn start_again(&mut self) {
        let mut tries = 0;
        let listener = loop {
            match tokio::net::TcpListener::bind(self.address).await {
                Ok(listener) => break listener,
                Err(err) if tries > 100 => panic!("{err}"),
                Err(_) => tries += 1,
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        };
        self.launch(listener).await;
    }

    pub fn web(&self) -> &Web {
        &self.server.as_ref().expect("a running server").1
    }

    pub async fn db(&self) -> Connection {
        store::connect(&database_url(), Some(&self.schema))
            .await
            .unwrap()
    }

    /// The code in the last link sent to `address`.
    pub fn code_sent_to(&self, address: &str) -> String {
        let mail = self.outbox.mail();
        let last = mail
            .iter()
            .rfind(|mail| mail.to == address)
            .unwrap_or_else(|| panic!("no email to {address}"));
        let starts = ["sign-in/link", "account/email"].map(|page| format!("{}/{page}#", self.url));
        last.body
            .split_whitespace()
            .find_map(|word| starts.iter().find_map(|start| word.strip_prefix(start)))
            .unwrap_or_else(|| panic!("no link in {:?}", last.body))
            .to_string()
    }

    /// Signs a browser in by email, as a person would.
    pub async fn email_sign_in(&self, browser: &Browser, address: &str) -> Me {
        let asked = browser.ask_for_link(address).await;
        assert_eq!(asked.status(), 202);
        let response = browser.confirm(&self.code_sent_to(address)).await;
        assert_eq!(response.status(), 200);
        response.json().await.unwrap()
    }

    pub fn advance(&self, by: SignedDuration) {
        self.clock.advance(by);
    }

    /// Someone's browser, signed out.
    pub fn browser(&self) -> Browser {
        let cookies = Arc::new(reqwest::cookie::Jar::default());
        Browser {
            client: Client::builder()
                .cookie_provider(cookies.clone())
                .redirect(Policy::none())
                .build()
                .unwrap(),
            url: self.url.clone(),
            origin: Some(self.url.clone()),
            device: None,
            cookies,
            address: None,
        }
    }

    /// A browser signed in to a new account called `name`.
    pub async fn signed_in(&self, name: &str) -> Browser {
        self.signed_in_on(&mut self.db().await, name).await
    }

    /// The same, on a connection the caller keeps, for tests that sign in
    /// thousands.
    pub async fn signed_in_on(&self, conn: &mut Connection, name: &str) -> Browser {
        let (code, account) = (codes::new_code(), Uuid::now_v7());
        let hash: String = codes::hash(&code)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let now = self.clock.now().to_string();
        conn.batch_execute(&format!(
            "INSERT INTO accounts (id, display_name, created_at)
                   VALUES ('{account}', '{name}', '{now}');
                 INSERT INTO devices VALUES
                   ('{}', '{account}', '\\x{hash}', '{now}', '{now}', 'test');",
            Uuid::now_v7()
        ))
        .await
        .unwrap();
        let mut browser = self.browser();
        browser.device = Some(format!("lots_device={code}"));
        browser
    }

    /// A member who signs in with `address` and is called `name`.
    pub async fn member(&self, name: &str, address: &str) -> (Browser, Uuid) {
        let browser = self.browser();
        let me = self.email_sign_in(&browser, address).await;
        let named = browser
            .patch("/api/me", &json!({ "displayName": name }))
            .await;
        assert_eq!(named.status(), 200);
        (browser, me.id)
    }

    /// The same, who is also an admin, instead of the one from the start.
    pub async fn admin(&self, name: &str, address: &str) -> (Browser, Uuid) {
        let (browser, id) = self.member(name, address).await;
        self.db()
            .await
            .batch_execute(&format!(
                "UPDATE accounts SET admin = true WHERE id = '{id}';
                 DELETE FROM accounts WHERE id = '{}'",
                Uuid::nil()
            ))
            .await
            .unwrap();
        (browser, id)
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        self.crash();
        if self.beside {
            return;
        }
        let schema = self.schema.clone();
        let _ = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    if let Ok(mut conn) = store::connect(&database_url(), None).await {
                        let _ = conn
                            .batch_execute(&format!("DROP SCHEMA {schema} CASCADE"))
                            .await;
                    }
                });
        })
        .join();
    }
}

#[derive(Clone)]
pub struct Browser {
    client: Client,
    url: String,
    /// The site its requests say they come from.
    pub origin: Option<String>,
    /// A cookie set by hand, for a device that no request signed in.
    device: Option<String>,
    cookies: Arc<reqwest::cookie::Jar>,
    /// The address it connects from, as the proxy reports it.
    pub address: Option<String>,
}

impl Browser {
    /// The same browser, sending its requests through this client. For tests
    /// with thousands of browsers, which would run out of ports otherwise. The
    /// client should keep no cookies, as a browser signed in by hand needs none.
    pub fn sharing(self, client: &Client) -> Self {
        Self {
            client: client.clone(),
            ..self
        }
    }

    /// The same browser, sent to that server by the load balancer.
    pub fn through(&self, server: &TestApp) -> Self {
        Self {
            url: format!("http://{}", server.address),
            ..self.clone()
        }
    }

    pub fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let mut request = self.client.request(method, format!("{}{path}", self.url));
        if let Some(origin) = &self.origin {
            request = request.header("origin", origin);
        }
        if let Some(address) = &self.address {
            request = request.header("x-forwarded-for", address);
        }
        if let Some(device) = &self.device {
            request = request.header("cookie", device);
        }
        request
    }

    pub async fn ask_for_link(&self, address: &str) -> Response {
        self.post("/api/auth/email", &json!({ "address": address }))
            .await
    }

    pub async fn confirm(&self, code: &str) -> Response {
        self.post("/api/auth/email/confirm", &json!({ "code": code }))
            .await
    }

    pub async fn get(&self, path: &str) -> Response {
        self.request(Method::GET, path).send().await.unwrap()
    }

    pub async fn post(&self, path: &str, body: &impl Serialize) -> Response {
        self.request(Method::POST, path)
            .json(body)
            .send()
            .await
            .unwrap()
    }

    pub async fn put(&self, path: &str, body: &impl Serialize) -> Response {
        self.request(Method::PUT, path)
            .json(body)
            .send()
            .await
            .unwrap()
    }

    pub async fn delete(&self, path: &str) -> Response {
        self.request(Method::DELETE, path).send().await.unwrap()
    }

    pub async fn me(&self) -> Me {
        self.get("/api/me").await.json().await.unwrap()
    }

    pub async fn patch(&self, path: &str, body: &impl Serialize) -> Response {
        self.request(Method::PATCH, path)
            .json(body)
            .send()
            .await
            .unwrap()
    }
}

/// Where a response sends the browser.
#[track_caller]
pub fn sent_to(response: &Response) -> String {
    assert_eq!(response.status(), 303);
    response.headers()["location"].to_str().unwrap().to_string()
}

/// Checks a refusal and gives its body.
#[track_caller]
pub fn refused(status: u16, code: ErrorCode, got: (u16, ErrorBody)) -> ErrorBody {
    assert_eq!((got.0, got.1.code), (status, code), "{}", got.1.message);
    got.1
}

pub async fn error(response: Response) -> (u16, ErrorBody) {
    let status = response.status().as_u16();
    let text = response.text().await.unwrap();
    let body = serde_json::from_str(&text)
        .unwrap_or_else(|_| panic!("status {status} without an error body: {text:?}"));
    (status, body)
}
