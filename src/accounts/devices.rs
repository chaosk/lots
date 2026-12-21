//! Who is signed in, and on which devices. The browser holds a random code in a
//! cookie; the database holds its hash and whose it is.

use axum::Json;
use axum::extract::{FromRequestParts, Path, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use jiff::{SignedDuration, Timestamp};
use lots_types::{Device, ErrorCode};
use uuid::Uuid;

use super::store::Account;
use super::{codes, cookies, delete_account};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::schema::{accounts, devices};
use crate::serve::Web;
use crate::store::Connection;

/// A device is signed out this long after its last use.
const LIFETIME: SignedDuration = SignedDuration::from_hours(24 * 30);
/// The same for a guest, who only comes for a game.
const GUEST_LIFETIME: SignedDuration = SignedDuration::from_hours(24);
/// Use is noted at most this often.
const NOTE_EVERY: SignedDuration = SignedDuration::from_hours(1);
/// Browsers keep the cookie longer, because the server decides when a device is
/// signed out. This is the longest they allow.
const COOKIE_SECONDS: i64 = 400 * 24 * 60 * 60;

const COOKIE: &str = "device";

/// The person making the request, who may not have chosen a name yet.
#[derive(Clone)]
pub struct SignedIn {
    pub account: Account,
    pub device: Uuid,
    pub signed_in_at: Timestamp,
}

/// How recently someone must have signed in for what a device left unlocked, or a
/// stolen cookie, mustn't be enough for: deleting the account, and changing how
/// to sign in to it.
const FRESH: SignedDuration = SignedDuration::from_mins(10);

impl SignedIn {
    /// Refused unless they signed in within [`FRESH`]. A guest can't sign in
    /// again, and has nothing worth a thief's while.
    pub fn fresh(&self, now: Timestamp) -> Result<()> {
        if self.account.guest {
            return Ok(());
        }
        if now - self.signed_in_at >= FRESH {
            return Err(ErrorCode::FreshSignInNeeded.into());
        }
        Ok(())
    }

    /// Refused unless they may give their account another way to sign in now.
    pub fn may_add_method(&self, now: Timestamp) -> Result<()> {
        if self.account.guest {
            return Err(Error::Invalid("A guest can't add a way to sign in."));
        }
        self.fresh(now)
    }
}

impl FromRequestParts<Web> for SignedIn {
    type Rejection = Error;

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

/// Whether a device was used recently enough to still be signed in.
#[diesel::dsl::auto_type]
pub fn in_use(now: Timestamp) -> _ {
    let member_since: Timestamp = now - LIFETIME;
    let guest_since: Timestamp = now - GUEST_LIFETIME;
    devices::last_used_at.gt(member_since).and(
        accounts::guest
            .eq(false)
            .or(devices::last_used_at.gt(guest_since)),
    )
}

/// Notes that these devices are in use now.
async fn note_use(conn: &mut Connection, used: &[Uuid], now: Timestamp) -> Result<()> {
    diesel::update(devices::table.filter(devices::id.eq_any(used)))
        .set(devices::last_used_at.eq(now))
        .execute(conn)
        .await?;
    Ok(())
}

/// The device that a request's cookie belongs to, if it is still signed in.
pub async fn find(
    conn: &mut Connection,
    headers: &HeaderMap,
    config: &Config,
    now: Timestamp,
) -> Result<Option<SignedIn>> {
    let Some(code) = cookies::read(headers, config, COOKIE) else {
        return Ok(None);
    };
    type Found = (Account, Uuid, Timestamp, Timestamp);
    let found: Option<Found> = devices::table
        .inner_join(accounts::table)
        .filter(devices::code_hash.eq(codes::hash(code)))
        .filter(in_use(now))
        .filter(accounts::status.eq("active"))
        .select((
            Account::as_select(),
            devices::id,
            devices::signed_in_at,
            devices::last_used_at,
        ))
        .first(conn)
        .await
        .optional()?;
    let Some((account, device, signed_in_at, last_used)) = found else {
        return Ok(None);
    };
    if now - last_used >= NOTE_EVERY {
        note_use(conn, &[device], now).await?;
    }
    Ok(Some(SignedIn {
        account,
        device,
        signed_in_at,
    }))
}

/// Which of these devices are still signed in. Asked again while a connection
/// stays open, long after its request, which counts as using them.
pub async fn still_good(
    conn: &mut Connection,
    asked: &[Uuid],
    now: Timestamp,
) -> Result<Vec<Uuid>> {
    let good: Vec<(Uuid, Timestamp)> = devices::table
        .inner_join(accounts::table)
        .filter(devices::id.eq_any(asked))
        .filter(in_use(now))
        .filter(accounts::status.eq("active"))
        .select((devices::id, devices::last_used_at))
        .load(conn)
        .await?;
    let long_ago = good
        .iter()
        .filter(|(_, last_used)| now - *last_used >= NOTE_EVERY);
    let long_ago: Vec<Uuid> = long_ago.map(|(id, _)| *id).collect();
    if !long_ago.is_empty() {
        note_use(conn, &long_ago, now).await?;
    }
    Ok(good.into_iter().map(|(id, _)| id).collect())
}

/// Signs this browser in, in place of whoever was before. Gives the cookie.
pub async fn start(
    conn: &mut Connection,
    account: Uuid,
    headers: &HeaderMap,
    config: &Config,
    now: Timestamp,
) -> Result<HeaderValue> {
    end(conn, headers, config).await?;
    let code = codes::new_code();
    let name = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map_or_else(|| describe(""), describe);
    diesel::insert_into(devices::table)
        .values((
            devices::id.eq(Uuid::now_v7()),
            devices::account_id.eq(account),
            devices::code_hash.eq(codes::hash(&code)),
            devices::signed_in_at.eq(now),
            devices::last_used_at.eq(now),
            devices::name.eq(name),
        ))
        .execute(conn)
        .await?;
    Ok(cookies::write(config, COOKIE, &code, COOKIE_SECONDS))
}

async fn end(conn: &mut Connection, headers: &HeaderMap, config: &Config) -> Result<()> {
    if let Some(code) = cookies::read(headers, config, COOKIE) {
        diesel::delete(devices::table.filter(devices::code_hash.eq(codes::hash(code))))
            .execute(conn)
            .await?;
    }
    Ok(())
}

/// Signs this browser out. Nobody could be a guest again after that, so a guest
/// is deleted.
pub async fn sign_out(State(web): State<Web>, headers: HeaderMap) -> Result<Response> {
    let person = {
        let mut conn = web.db.get().await?;
        let person = find(&mut conn, &headers, &web.config, web.clock.now()).await?;
        end(&mut conn, &headers, &web.config).await?;
        person
    };
    if let Some(guest) = person.filter(|person| person.account.guest) {
        delete_account::erase(&web, guest.account.id).await?;
    }
    Ok(signed_out(&web.config))
}

/// Tells the browser to forget its cookie, which no longer works.
pub fn signed_out(config: &Config) -> Response {
    let cookie = cookies::write(config, COOKIE, "", 0);
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

/// Where this person is signed in, the latest used first.
pub async fn list(State(web): State<Web>, person: SignedIn) -> Result<Json<Vec<Device>>> {
    let rows: Vec<(Uuid, String, Timestamp)> = devices::table
        .inner_join(accounts::table)
        .filter(devices::account_id.eq(person.account.id))
        .filter(in_use(web.clock.now()))
        .order((devices::last_used_at.desc(), devices::id.desc()))
        .select((devices::id, devices::name, devices::last_used_at))
        .load(&mut web.db.get().await?)
        .await?;
    let list = rows.into_iter().map(|(id, name, last_used_at)| Device {
        id,
        name,
        last_used_at: last_used_at.to_string(),
        current: id == person.device,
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
        devices::table
            .find(id)
            .filter(devices::account_id.eq(person.account.id)),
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
    diesel::delete(devices::table.filter(devices::account_id.eq(account)))
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn remove_expired(conn: &mut Connection, now: Timestamp) -> Result<()> {
    let guests = accounts::table.filter(accounts::guest).select(accounts::id);
    let expired = devices::last_used_at
        .le(now - LIFETIME)
        .or(devices::last_used_at
            .le(now - GUEST_LIFETIME)
            .and(devices::account_id.eq_any(guests)));
    diesel::delete(devices::table.filter(expired))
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
