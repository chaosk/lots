//! Who is signed in. The browser holds a random code in a cookie; the database
//! holds its hash and whose it is.

use axum::Json;
use axum::extract::{FromRequestParts, Path, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, TimeDelta, Utc};
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use lots_types::{ErrorCode, Session};
use uuid::Uuid;

use super::store::Account;
use super::{codes, cookies};
use crate::config::Config;
use crate::error::Result;
use crate::schema::{accounts, sessions};
use crate::serve::Web;
use crate::store::Connection;

/// A session ends this long after its last use.
pub const LIFETIME: TimeDelta = TimeDelta::days(30);
/// Use is noted at most this often.
const NOTE_EVERY: TimeDelta = TimeDelta::hours(1);
/// Browsers keep the cookie longer than the session, whose end the server
/// decides. This is the longest they allow.
const COOKIE_SECONDS: i64 = 400 * 24 * 60 * 60;

const COOKIE: &str = "session";

/// The person making the request, who may not have chosen a name yet.
#[derive(Clone)]
pub struct SignedIn {
    pub account: Account,
    pub session: Uuid,
    pub signed_in_at: DateTime<Utc>,
}

impl FromRequestParts<Web> for SignedIn {
    type Rejection = crate::error::Error;

    async fn from_request_parts(parts: &mut Parts, web: &Web) -> Result<Self> {
        if let Some(person) = parts.extensions.get::<Self>() {
            return Ok(person.clone());
        }
        let mut conn = web.db.get().await?;
        find(&mut conn, &parts.headers, &web.config, web.clock.now())
            .await?
            .ok_or_else(|| ErrorCode::SignedOut.into())
    }
}

/// Looks up who is asking once, for the whole request. Until they have a name,
/// someone signed in can only choose one or leave.
pub async fn identify(
    State(web): State<Web>,
    mut request: Request,
    next: Next,
) -> Result<Response> {
    let path = request.uri().path();
    let always_open =
        path == "/api/me" || !path.starts_with("/api/") || path.starts_with("/api/auth/");
    if !always_open {
        let person = {
            let mut conn = web.db.get().await?;
            find(&mut conn, request.headers(), &web.config, web.clock.now()).await?
        };
        if let Some(person) = person {
            if person.account.display_name.is_none() {
                return Err(ErrorCode::NameNeeded.into());
            }
            request.extensions_mut().insert(person);
        }
    }
    Ok(next.run(request).await)
}

/// The session a request's cookie opens, if it is still good.
pub async fn find(
    conn: &mut Connection,
    headers: &HeaderMap,
    config: &Config,
    now: DateTime<Utc>,
) -> Result<Option<SignedIn>> {
    let Some(code) = cookies::read(headers, config, COOKIE) else {
        return Ok(None);
    };
    type Found = (Account, Uuid, DateTime<Utc>, DateTime<Utc>);
    let found: Option<Found> = sessions::table
        .inner_join(accounts::table)
        .filter(sessions::code_hash.eq(codes::hash(code)))
        .filter(sessions::last_used_at.gt(now - LIFETIME))
        .filter(accounts::status.eq("active"))
        .select((
            Account::as_select(),
            sessions::id,
            sessions::signed_in_at,
            sessions::last_used_at,
        ))
        .first(conn)
        .await
        .optional()?;
    let Some((account, session, signed_in_at, last_used)) = found else {
        return Ok(None);
    };
    if now - last_used >= NOTE_EVERY {
        diesel::update(sessions::table.find(session))
            .set(sessions::last_used_at.eq(now))
            .execute(conn)
            .await?;
    }
    Ok(Some(SignedIn {
        account,
        session,
        signed_in_at,
    }))
}

/// Which of these sessions still open the door. Asked again while a connection
/// stays open, long after its request.
pub async fn still_good(
    conn: &mut Connection,
    asked: &[Uuid],
    now: DateTime<Utc>,
) -> Result<Vec<Uuid>> {
    Ok(sessions::table
        .inner_join(accounts::table)
        .filter(sessions::id.eq_any(asked))
        .filter(sessions::last_used_at.gt(now - LIFETIME))
        .filter(accounts::status.eq("active"))
        .select(sessions::id)
        .load(conn)
        .await?)
}

/// Signs this browser in, in place of any session it had. Gives the cookie.
pub async fn start(
    conn: &mut Connection,
    account: Uuid,
    headers: &HeaderMap,
    config: &Config,
    now: DateTime<Utc>,
) -> Result<HeaderValue> {
    end(conn, headers, config).await?;
    let code = codes::new_code();
    let device = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map_or_else(|| describe(""), describe);
    diesel::insert_into(sessions::table)
        .values((
            sessions::id.eq(Uuid::now_v7()),
            sessions::account_id.eq(account),
            sessions::code_hash.eq(codes::hash(&code)),
            sessions::signed_in_at.eq(now),
            sessions::last_used_at.eq(now),
            sessions::device.eq(device),
        ))
        .execute(conn)
        .await?;
    Ok(cookies::write(config, COOKIE, &code, COOKIE_SECONDS))
}

async fn end(conn: &mut Connection, headers: &HeaderMap, config: &Config) -> Result<()> {
    if let Some(code) = cookies::read(headers, config, COOKIE) {
        diesel::delete(sessions::table.filter(sessions::code_hash.eq(codes::hash(code))))
            .execute(conn)
            .await?;
    }
    Ok(())
}

pub async fn sign_out(State(web): State<Web>, headers: HeaderMap) -> Result<Response> {
    end(&mut *web.db.get().await?, &headers, &web.config).await?;
    Ok(signed_out(&web.config))
}

/// Tells the browser to forget its session, which has ended.
pub fn signed_out(config: &Config) -> Response {
    let cookie = cookies::write(config, COOKIE, "", 0);
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

/// Where this person is signed in, the latest used first.
pub async fn list(State(web): State<Web>, person: SignedIn) -> Result<Json<Vec<Session>>> {
    let rows: Vec<(Uuid, String, DateTime<Utc>)> = sessions::table
        .filter(sessions::account_id.eq(person.account.id))
        .filter(sessions::last_used_at.gt(web.clock.now() - LIFETIME))
        .order((sessions::last_used_at.desc(), sessions::id.desc()))
        .select((sessions::id, sessions::device, sessions::last_used_at))
        .load(&mut web.db.get().await?)
        .await?;
    let list = rows.into_iter().map(|(id, device, last_used_at)| Session {
        id,
        device,
        last_used_at: last_used_at.to_rfc3339(),
        current: id == person.session,
    });
    Ok(Json(list.collect()))
}

/// Signs one of this person's devices out.
pub async fn end_one(
    State(web): State<Web>,
    person: SignedIn,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let ended = diesel::delete(
        sessions::table
            .find(id)
            .filter(sessions::account_id.eq(person.account.id)),
    )
    .execute(&mut web.db.get().await?)
    .await?;
    if ended == 0 {
        return Err(ErrorCode::NotFound.into());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Signs this person out everywhere, here included.
pub async fn end_all(State(web): State<Web>, person: SignedIn) -> Result<Response> {
    end_every(&mut *web.db.get().await?, person.account.id).await?;
    Ok(signed_out(&web.config))
}

pub async fn end_every(conn: &mut Connection, account: Uuid) -> Result<()> {
    diesel::delete(sessions::table.filter(sessions::account_id.eq(account)))
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn remove_expired(conn: &mut Connection, now: DateTime<Utc>) -> Result<()> {
    diesel::delete(sessions::table.filter(sessions::last_used_at.le(now - LIFETIME)))
        .execute(conn)
        .await?;
    Ok(())
}

/// A browser and system that their owner will recognise. Nothing more precise
/// is kept.
fn describe(agent: &str) -> String {
    let first = |names: &[(&str, &'static str)]| {
        names
            .iter()
            .find(|(mark, _)| agent.contains(mark))
            .map(|(_, name)| *name)
    };
    // Most browsers also name the ones they copied, so the order matters.
    let browser = first(&[
        ("Edg", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("FxiOS/", "Firefox"),
        ("CriOS/", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ]);
    let system = first(&[
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Mac OS X", "Mac"),
        ("CrOS", "ChromeOS"),
        ("Linux", "Linux"),
    ]);
    match (browser, system) {
        (Some(browser), Some(system)) => format!("{browser} on {system}"),
        (Some(one), None) | (None, Some(one)) => one.into(),
        (None, None) => "Unknown device".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn devices_are_described_for_people() {
        for (agent, device) in [
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) \
                 Chrome/140.0.0.0 Safari/537.36 Edg/140.0.0.0",
                "Edge on Windows",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 \
                 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1",
                "Safari on iPhone",
            ),
            (
                "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0",
                "Firefox on Linux",
            ),
            ("curl/8", "Unknown device"),
            ("", "Unknown device"),
        ] {
            assert_eq!(describe(agent), device);
        }
    }
}
