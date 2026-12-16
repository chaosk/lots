//! Requests to the server, and leaving the page. Only the browser makes them.

use lots_types::{
    ConfirmLinkRequest, EmailLinkRequest, ErrorBody, ErrorCode, Me, Member, MemberDetails, Members,
    Overview, ServerSettings, Session, UpdateMe, UpdateMember,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

/// Why a request didn't work.
pub type Problem = ErrorBody;
pub type Answer<T> = Result<T, Problem>;

pub async fn ask_for_link(address: String) -> Answer<()> {
    send(
        "POST",
        "/api/auth/email",
        Some(&EmailLinkRequest { address }),
    )
    .await
}

pub async fn confirm_link(code: String) -> Answer<Me> {
    let body = ConfirmLinkRequest { code };
    send("POST", "/api/auth/email/confirm", Some(&body)).await
}

pub async fn sign_out() -> Answer<()> {
    send("POST", "/api/auth/sign-out", Some(&())).await
}

pub async fn set_name(display_name: String) -> Answer<Me> {
    send("PATCH", "/api/me", Some(&UpdateMe { display_name })).await
}

pub async fn add_address(address: String) -> Answer<()> {
    let body = EmailLinkRequest { address };
    send("POST", "/api/me/methods/email", Some(&body)).await
}

pub async fn remove_method(id: Uuid) -> Answer<Me> {
    send_empty("DELETE", &format!("/api/me/methods/{id}")).await
}

pub async fn sessions() -> Answer<Vec<Session>> {
    send_empty("GET", "/api/me/sessions").await
}

pub async fn end_session(id: Uuid) -> Answer<()> {
    send_empty("DELETE", &format!("/api/me/sessions/{id}")).await
}

pub async fn end_all_sessions() -> Answer<()> {
    send_empty("DELETE", "/api/me/sessions").await
}

pub async fn delete_account() -> Answer<()> {
    send_empty("DELETE", "/api/me").await
}

/// `query` is what follows `?`, as in the address of the members page.
pub async fn find_members(query: String) -> Answer<Members> {
    send_empty("GET", &format!("/api/admin/accounts?{query}")).await
}

pub async fn member(id: Uuid) -> Answer<MemberDetails> {
    send_empty("GET", &format!("/api/admin/accounts/{id}")).await
}

pub async fn end_member_sessions(id: Uuid) -> Answer<()> {
    send_empty("DELETE", &format!("/api/admin/accounts/{id}/sessions")).await
}

pub async fn overview() -> Answer<Overview> {
    send_empty("GET", "/api/admin/overview").await
}

pub async fn change_member(id: Uuid, change: UpdateMember) -> Answer<Member> {
    send("PATCH", &format!("/api/admin/accounts/{id}"), Some(&change)).await
}

pub async fn server_settings() -> Answer<ServerSettings> {
    send_empty("GET", "/api/admin/settings").await
}

pub async fn open_sign_ups(sign_ups_open: bool) -> Answer<ServerSettings> {
    let body = ServerSettings { sign_ups_open };
    send("PATCH", "/api/admin/settings", Some(&body)).await
}

async fn send_empty<T: DeserializeOwned>(method: &str, path: &str) -> Answer<T> {
    send(method, path, None::<&()>).await
}

/// Someone whose session has ended, because they were blocked or signed out
/// elsewhere, is taken to sign in again.
async fn send<B: Serialize, T: DeserializeOwned>(
    method: &str,
    path: &str,
    body: Option<&B>,
) -> Answer<T> {
    let answer = fetch(method, path, body).await;
    if matches!(&answer, Err(problem) if problem.code == ErrorCode::SignedOut) {
        reload();
    }
    answer
}

#[cfg(feature = "hydrate")]
async fn fetch<B: Serialize, T: DeserializeOwned>(
    method: &str,
    path: &str,
    body: Option<&B>,
) -> Answer<T> {
    use gloo_net::http::{Method, RequestBuilder};

    fn failed(message: &str) -> Problem {
        Problem {
            code: ErrorCode::ServerError,
            message: message.into(),
            retry_after_seconds: None,
        }
    }
    let offline = |_| failed("LOTS can't be reached. Check your connection and try again.");
    let method = match method {
        "GET" => Method::GET,
        "PATCH" => Method::PATCH,
        "DELETE" => Method::DELETE,
        _ => Method::POST,
    };
    let request = RequestBuilder::new(path).method(method);
    let request = match body {
        Some(body) => request.json(body),
        None => request.build(),
    };
    let response = request.map_err(offline)?.send().await.map_err(offline)?;
    let ok = response.ok();
    let text = response.text().await.map_err(offline)?;
    if ok {
        // An answer with nothing in it reads as `()`.
        let text = if text.is_empty() { "null" } else { &text };
        serde_json::from_str(text).map_err(|_| failed("LOTS gave an answer that makes no sense."))
    } else {
        Err(serde_json::from_str(&text).unwrap_or_else(|_| failed("Something went wrong.")))
    }
}

#[cfg(not(feature = "hydrate"))]
async fn fetch<B, T>(_: &str, _: &str, _: Option<&B>) -> Answer<T> {
    unreachable!("the server doesn't send itself requests")
}

/// Text as it can appear in an address.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Loads a page afresh, so the server draws it for whoever is signed in now.
pub fn load(path: &str) {
    #[cfg(feature = "hydrate")]
    let _ = leptos::prelude::window().location().assign(path);
    #[cfg(not(feature = "hydrate"))]
    let _ = path;
}

/// Loads this page afresh, without any problem its address mentions.
pub fn reload() {
    #[cfg(feature = "hydrate")]
    if let Ok(path) = leptos::prelude::window().location().pathname() {
        load(&path);
    }
}

/// Takes the code after `#` out of the address bar, and out of the history.
pub fn take_code() -> Option<String> {
    #[cfg(feature = "hydrate")]
    {
        let window = leptos::prelude::window();
        let hash = window.location().hash().ok()?;
        let code = hash.strip_prefix('#').filter(|code| !code.is_empty())?;
        let path = window.location().pathname().ok()?;
        let _ = window.history().ok()?.replace_state_with_url(
            &wasm_bindgen::JsValue::NULL,
            "",
            Some(&path),
        );
        Some(code.to_string())
    }
    #[cfg(not(feature = "hydrate"))]
    None
}

/// A time from the server as a date, the way this person's browser writes it.
pub fn date(time: &str) -> String {
    #[cfg(feature = "hydrate")]
    {
        let date = js_sys::Date::new(&time.into());
        date.to_locale_date_string("default", &js_sys::Object::new())
            .into()
    }
    #[cfg(not(feature = "hydrate"))]
    time.chars().take(10).collect()
}
