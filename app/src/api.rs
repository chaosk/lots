//! Requests to the server, and leaving the page. Only the browser makes them.

#[cfg(feature = "hydrate")]
use lots_types::VoiceTraffic;
#[cfg(feature = "hydrate")]
use lots_types::sessions::{
    Entered, Files, NewFiles, content::Content, messages::Message,
    random_session_code as clear_session_code,
};
use lots_types::sessions::{
    FileDetails, Imported, LibraryEntry, LibraryOrder, NewPack, NewScript, NewSession, Preferences,
    Publicity, SessionSummary, VoteSettings,
};
use lots_types::{
    ConfirmLinkRequest, Device, EmailLinkRequest, ErrorBody, ErrorCode, LinkFor, LinkUsed, Me,
    Member, MemberDetails, Members, Overview, ServerSettings, UpdateMe, UpdateMember,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

/// Why a request didn't work.
pub type Problem = ErrorBody;
pub type Answer<T> = Result<T, Problem>;

/// `return_page` is where they go on to after signing in.
pub async fn ask_for_link(address: String, return_page: String) -> Answer<()> {
    let body = EmailLinkRequest {
        address,
        return_page,
    };
    send("POST", "/api/auth/email", Some(&body)).await
}

pub async fn look_at_link(code: String) -> Answer<LinkFor> {
    let body = ConfirmLinkRequest { code };
    send("POST", "/api/auth/email/look", Some(&body)).await
}

pub async fn confirm_link(code: String) -> Answer<LinkUsed> {
    let body = ConfirmLinkRequest { code };
    send("POST", "/api/auth/email/confirm", Some(&body)).await
}

/// Gives this browser a guest of its own.
pub async fn play_as_guest(display_name: String, pronouns: Option<String>) -> Answer<Me> {
    let guest = UpdateMe {
        display_name,
        pronouns,
    };
    send("POST", "/api/auth/guest", Some(&guest)).await
}

pub async fn sign_out() -> Answer<()> {
    send("POST", "/api/auth/sign-out", Some(&())).await
}

pub async fn set_profile(display_name: String, pronouns: Option<String>) -> Answer<Me> {
    let profile = UpdateMe {
        display_name,
        pronouns,
    };
    send("PATCH", "/api/me", Some(&profile)).await
}

/// A small square picture, as the browser made it.
#[cfg(feature = "hydrate")]
pub async fn set_picture(bytes: Vec<u8>) -> Answer<()> {
    send_bytes("PUT", "/api/me/picture", bytes).await
}

pub async fn remove_picture() -> Answer<()> {
    send_empty("DELETE", "/api/me/picture").await
}

/// Where someone's picture is, as it was when it last changed.
pub fn picture_path(person: Uuid, changed: i64) -> String {
    format!("/api/people/{person}/picture?v={changed}")
}

pub async fn add_address(address: String) -> Answer<()> {
    let body = EmailLinkRequest {
        address,
        return_page: "/account".into(),
    };
    send("POST", "/api/me/methods/email", Some(&body)).await
}

pub async fn remove_method(id: Uuid) -> Answer<Me> {
    send_empty("DELETE", &format!("/api/me/methods/{id}")).await
}

pub async fn devices() -> Answer<Vec<Device>> {
    send_empty("GET", "/api/me/devices").await
}

pub async fn sign_out_device(id: Uuid) -> Answer<()> {
    send_empty("DELETE", &format!("/api/me/devices/{id}")).await
}

pub async fn sign_out_everywhere() -> Answer<()> {
    send_empty("DELETE", "/api/me/devices").await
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

pub async fn sign_out_member(id: Uuid) -> Answer<()> {
    send_empty("DELETE", &format!("/api/admin/accounts/{id}/devices")).await
}

#[cfg(feature = "hydrate")]
pub async fn voice_traffic() -> Answer<Option<VoiceTraffic>> {
    send_empty("GET", "/api/admin/voice-traffic").await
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

pub async fn packs() -> Answer<Vec<LibraryEntry>> {
    send_empty("GET", "/api/packs").await
}

pub async fn scripts() -> Answer<Vec<LibraryEntry>> {
    send_empty("GET", "/api/scripts").await
}

pub async fn pack(id: Uuid) -> Answer<FileDetails> {
    send_empty("GET", &format!("/api/packs/{id}")).await
}

pub async fn script(id: Uuid) -> Answer<FileDetails> {
    send_empty("GET", &format!("/api/scripts/{id}")).await
}

pub async fn add_pack(text: String) -> Answer<Imported> {
    send("POST", "/api/packs", Some(&NewPack { text })).await
}

pub async fn add_script(text: String, pack: Uuid) -> Answer<Imported> {
    let body = NewScript {
        text,
        link: None,
        pack,
    };
    send("POST", "/api/scripts", Some(&body)).await
}

/// A script that the server fetches from a link.
pub async fn add_linked_script(link: String, pack: Uuid) -> Answer<Imported> {
    let body = NewScript {
        text: String::new(),
        link: Some(link),
        pack,
    };
    send("POST", "/api/scripts", Some(&body)).await
}

/// A new version in the place of a pack.
pub async fn replace_pack(id: Uuid, text: String) -> Answer<Imported> {
    send("PUT", &format!("/api/packs/{id}"), Some(&NewPack { text })).await
}

/// A new version in the place of a script, from its text or from a link.
pub async fn replace_script(
    id: Uuid,
    text: String,
    link: Option<String>,
    pack: Uuid,
) -> Answer<Imported> {
    let body = NewScript { text, link, pack };
    send("PUT", &format!("/api/scripts/{id}"), Some(&body)).await
}

pub async fn remove_pack(id: Uuid) -> Answer<()> {
    send_empty("DELETE", &format!("/api/packs/{id}")).await
}

/// `kind` is "packs" or "scripts". Only the person's own files are listed.
pub async fn order_files(kind: &str, ids: Vec<Uuid>) -> Answer<()> {
    send(
        "PUT",
        &format!("/api/{kind}/order"),
        Some(&LibraryOrder { ids }),
    )
    .await
}

pub async fn remove_script(id: Uuid) -> Answer<()> {
    send_empty("DELETE", &format!("/api/scripts/{id}")).await
}

/// An admin makes a file public, or any public file private. `kind` is `packs`
/// or `scripts`.
pub async fn make_public(kind: &str, id: Uuid, public: bool) -> Answer<LibraryEntry> {
    send(
        "PUT",
        &format!("/api/{kind}/{id}/public"),
        Some(&Publicity { public }),
    )
    .await
}

pub async fn sessions() -> Answer<Vec<SessionSummary>> {
    send_empty("GET", "/api/sessions").await
}

pub async fn create_session(code: String) -> Answer<SessionSummary> {
    send("POST", "/api/sessions", Some(&NewSession { code })).await
}

pub async fn delete_session(id: Uuid) -> Answer<()> {
    send_empty("DELETE", &session(id, "")).await
}

/// Opens a session by its code, as a spectator for someone who wasn't in it.
#[cfg(feature = "hydrate")]
pub async fn enter_session(code: &str) -> Answer<Entered> {
    let path = format!("/api/sessions/{}/enter", encode(code));
    send("POST", &path, Some(&())).await
}

/// Gives a session another code.
#[cfg(feature = "hydrate")]
pub async fn change_code(id: Uuid, code: String) -> Answer<()> {
    send("PATCH", &session(id, ""), Some(&NewSession { code })).await
}

/// How this person likes the votes they run.
pub async fn vote_settings() -> Answer<VoteSettings> {
    send_empty("GET", "/api/me/vote-settings").await
}

/// What this person chose for the board, if they ever did.
pub async fn preferences() -> Answer<Option<Preferences>> {
    send_empty("GET", "/api/me/preferences").await
}

pub async fn change_preferences(chosen: Preferences) -> Answer<Preferences> {
    send("PATCH", "/api/me/preferences", Some(&chosen)).await
}

pub async fn change_vote_settings(settings: VoteSettings) -> Answer<VoteSettings> {
    send("PATCH", "/api/me/vote-settings", Some(&settings)).await
}

/// A code that nobody can guess, for a new session.
pub fn random_session_code() -> String {
    #[cfg(feature = "hydrate")]
    {
        let crypto = leptos::prelude::window().crypto();
        clear_session_code(|| {
            let mut byte = [0];
            if let Ok(crypto) = &crypto {
                let _ = crypto.get_random_values_with_u8_array(&mut byte);
            }
            byte[0]
        })
    }
    #[cfg(not(feature = "hydrate"))]
    String::new()
}

/// Puts the example files in the library.
#[cfg(feature = "hydrate")]
pub async fn example() -> Answer<Files> {
    send("POST", "/api/example", Some(&())).await
}

#[cfg(feature = "hydrate")]
pub async fn session_content(id: Uuid) -> Answer<Content> {
    send_empty("GET", &session(id, "/content")).await
}

/// Whether the session is still there for this person.
#[cfg(feature = "hydrate")]
pub async fn session_here(id: Uuid) -> Answer<()> {
    send_empty("GET", &session(id, "/here")).await
}

/// Night messages from before the newest night with any.
#[cfg(feature = "hydrate")]
pub async fn earlier_messages(id: Uuid) -> Answer<Vec<Message>> {
    send_empty("GET", &session(id, "/messages")).await
}

/// Gives a session other files, which starts its game over.
#[cfg(feature = "hydrate")]
pub async fn choose_files(id: Uuid, files: Files, confirmed: bool) -> Answer<()> {
    let body = NewFiles { files, confirmed };
    send("PUT", &session(id, "/content"), Some(&body)).await
}

fn session(id: Uuid, rest: &str) -> String {
    format!("/api/sessions/{id}{rest}")
}

async fn send_empty<T: DeserializeOwned>(method: &str, path: &str) -> Answer<T> {
    send(method, path, None::<&()>).await
}

#[cfg(feature = "hydrate")]
async fn send_bytes(method: &str, path: &str, bytes: Vec<u8>) -> Answer<()> {
    use gloo_net::http::{Method, RequestBuilder};

    let failed = |message: &str| Problem {
        code: ErrorCode::ServerError,
        message: message.into(),
        retry_after_seconds: None,
        errors: Vec::new(),
    };
    let offline = |_| {
        failed(&format!(
            "{} can't be reached. Check your connection and try again.",
            crate::site_name()
        ))
    };
    let method = if method == "PUT" {
        Method::PUT
    } else {
        Method::POST
    };
    let body = js_sys::Uint8Array::from(&bytes[..]);
    let request = RequestBuilder::new(path)
        .method(method)
        .header("Content-Type", "application/octet-stream")
        .body(body)
        .map_err(offline)?;
    let response = request.send().await.map_err(offline)?;
    if response.ok() {
        return Ok(());
    }
    let text = response.text().await.map_err(offline)?;
    let problem = serde_json::from_str(&text).unwrap_or_else(|_| failed("Something went wrong."));
    if problem.code == ErrorCode::SignedOut {
        reload();
    }
    Err(problem)
}

/// Someone whose device was signed out, because they were blocked or signed out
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
            errors: Vec::new(),
        }
    }
    let offline = |_| {
        failed(&format!(
            "{} can't be reached. Check your connection and try again.",
            crate::site_name()
        ))
    };
    let method = match method {
        "GET" => Method::GET,
        "PATCH" => Method::PATCH,
        "PUT" => Method::PUT,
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
        serde_json::from_str(text).map_err(|_| {
            failed(&format!(
                "{} gave an answer that makes no sense.",
                crate::site_name()
            ))
        })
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

/// Puts `part` after `#` in the address bar, in place of what was there, so
/// that opening the address again opens that part of the page.
pub fn mark_part(part: &str) {
    #[cfg(feature = "hydrate")]
    {
        let window = leptos::prelude::window();
        if let (Ok(path), Ok(history)) = (window.location().pathname(), window.history()) {
            let marked = format!("{path}#{part}");
            let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&marked));
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = part;
}

/// A time from the server as an hour and minute.
pub fn time_of_day(time: &str) -> String {
    #[cfg(feature = "hydrate")]
    {
        let date = js_sys::Date::new(&time.into());
        let (hours, minutes) = (date.get_hours(), date.get_minutes());
        format!("{hours}:{minutes:02}")
    }
    #[cfg(not(feature = "hydrate"))]
    time.chars().skip(11).take(5).collect()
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
