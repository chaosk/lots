//! Signing in with Discord, or adding it to an account. These are pages that a
//! browser visits, so problems lead back to LOTS's own pages, which explain
//! them.

use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{AppendHeaders, IntoResponse, Redirect, Response};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use jiff::SignedDuration;
use lots_types::{ErrorCode, MethodKind};
use serde::Deserialize;
use uuid::Uuid;

use super::email_links::{LINK, SIGN_IN};
use super::limits::{self, Caller};
use super::{codes, cookies, devices, store};
use crate::discord::Discord;
use crate::error::{Error, Result};
use crate::schema::discord_attempts;
use crate::serve::Web;

const LIFETIME: SignedDuration = SignedDuration::from_mins(10);
const PER_CALLER: i32 = 60;
/// Holds the attempt's code, so it can only finish in the browser it started in.
const COOKIE: &str = "discord";
/// Where adding Discord ends: the account page, open on the ways to sign in.
const ACCOUNT_PAGE: &str = "/account#sign-in";

#[derive(Deserialize)]
pub struct Start {
    #[serde(default, rename = "return")]
    return_page: String,
}

pub async fn start(
    State(web): State<Web>,
    caller: Caller,
    Query(asked): Query<Start>,
) -> Result<Response> {
    let page = safe_page(&asked.return_page);
    begin(&web, &caller, None, page).await
}

pub async fn start_linking(
    State(web): State<Web>,
    caller: Caller,
    headers: HeaderMap,
) -> Result<Response> {
    let person = {
        let mut conn = web.db.get().await?;
        devices::find(&mut conn, &headers, &web.config, web.clock.now()).await?
    };
    match person {
        Some(person) => match person.may_add_method(web.clock.now()) {
            Ok(()) => begin(&web, &caller, Some(person.account.id), ACCOUNT_PAGE).await,
            Err(problem) => explain(ACCOUNT_PAGE, problem),
        },
        None if web.discord.is_some() => Ok(Redirect::to(ACCOUNT_PAGE).into_response()),
        None => Err(ErrorCode::NotFound.into()),
    }
}

async fn begin(web: &Web, caller: &Caller, adding: Option<Uuid>, page: &str) -> Result<Response> {
    let discord = web.discord.as_ref().ok_or(ErrorCode::NotFound)?;
    let now = web.clock.now();
    let code = codes::new_code();
    let mut conn = web.db.get().await?;
    let from = format!("discord from {}", caller.key());
    match limits::hourly(&mut conn, &from, PER_CALLER, now).await {
        Err(problem @ Error::TooMany { .. }) => return explain(page, problem),
        other => other?,
    }
    diesel::insert_into(discord_attempts::table)
        .values((
            discord_attempts::id.eq(Uuid::now_v7()),
            discord_attempts::code_hash.eq(codes::hash(&code)),
            discord_attempts::purpose.eq(if adding.is_some() { LINK } else { SIGN_IN }),
            discord_attempts::account_id.eq(adding),
            discord_attempts::return_page.eq(page),
            discord_attempts::expires_at.eq(now + LIFETIME),
        ))
        .execute(&mut conn)
        .await?;
    let cookie = cookies::write(&web.config, COOKIE, &code, LIFETIME.as_secs());
    let approval = discord.approval_page(&code, &callback(web));
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to(&approval)).into_response())
}

#[derive(Deserialize)]
pub struct Finish {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// Where Discord sends the browser back to.
pub async fn finish(
    State(web): State<Web>,
    headers: HeaderMap,
    Query(answer): Query<Finish>,
) -> Result<Response> {
    let discord = web.discord.as_ref().ok_or(ErrorCode::NotFound)?;
    let started_here = cookies::read(&headers, &web.config, COOKIE);
    let attempt = match answer.state.as_deref() {
        Some(state) if started_here == Some(state) => take(&web, state).await?,
        _ => None,
    };
    let Some((adding, page)) = attempt else {
        return explain("/", ErrorCode::DiscordExpired.into());
    };
    let done = match (&answer.code, &answer.error) {
        (Some(code), None) => complete(&web, discord, code, adding, &headers).await,
        _ => Err(ErrorCode::DiscordCancelled.into()),
    };
    let forget = cookies::write(&web.config, COOKIE, "", 0);
    let response = match done {
        Ok(cookie) => {
            let cookies = cookie.map(|cookie| AppendHeaders([(header::SET_COOKIE, cookie)]));
            (cookies, Redirect::to(&page)).into_response()
        }
        Err(problem) => explain(&page, problem)?,
    };
    Ok((AppendHeaders([(header::SET_COOKIE, forget)]), response).into_response())
}

/// Uses an attempt up. Gives the account to add Discord to, if that is what it
/// was for, and the page to return to.
async fn take(web: &Web, code: &str) -> Result<Option<(Option<Uuid>, String)>> {
    Ok(diesel::delete(
        discord_attempts::table
            .filter(discord_attempts::code_hash.eq(codes::hash(code)))
            .filter(discord_attempts::expires_at.gt(web.clock.now())),
    )
    .returning((discord_attempts::account_id, discord_attempts::return_page))
    .get_result(&mut web.db.get().await?)
    .await
    .optional()?)
}

/// Gives the cookie for this device, unless Discord was only being added.
async fn complete(
    web: &Web,
    discord: &Discord,
    code: &str,
    adding: Option<Uuid>,
    headers: &HeaderMap,
) -> Result<Option<HeaderValue>> {
    let id = discord.who_approved(code, &callback(web)).await?;
    let now = web.clock.now();
    let mut conn = web.db.get().await?;
    let person = devices::find(&mut conn, headers, &web.config, now).await?;
    let cookie = conn
        .transaction(async |conn| {
            if let Some(adding) = adding {
                // They may have signed out, or in as someone else, meanwhile.
                if person.is_none_or(|person| person.account.id != adding) {
                    return Err(ErrorCode::DiscordExpired.into());
                }
                store::attach(conn, adding, MethodKind::Discord, &id, now).await?;
                return Ok(None);
            }
            let account = store::find_or_create(conn, MethodKind::Discord, &id, now).await?;
            devices::start(conn, account, headers, &web.config, now)
                .await
                .map(Some)
        })
        .await?;
    if let Some(adding) = adding {
        drop(conn);
        super::methods::tell_owner(web, adding, "Discord was added to", None, None).await;
    }
    Ok(cookie)
}

fn callback(web: &Web) -> String {
    format!("{}auth/discord/callback", web.config.public_url)
}

/// Back to a page that says what went wrong. The address holds only a code
/// from our own list.
fn explain(page: &str, problem: Error) -> Result<Response> {
    let code = problem.code();
    if code == ErrorCode::ServerError {
        return Err(problem);
    }
    let name = serde_json::to_value(code).unwrap_or_default();
    let name = name.as_str().unwrap_or_default();
    // Before any part that names where on the page, which the browser keeps.
    let (path, part) = page.find('#').map_or((page, ""), |at| page.split_at(at));
    let mark = if path.contains('?') { '&' } else { '?' };
    Ok(Redirect::to(&format!("{path}{mark}problem={name}{part}")).into_response())
}

/// A page of ours to return to, or the front page. Anything unusual in the
/// address could lead a browser to another site.
pub fn safe_page(raw: &str) -> &str {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/-_.?=&".contains(c);
    let usable = raw.starts_with('/')
        && !raw.starts_with("//")
        && !raw.starts_with("/auth/")
        && !raw.starts_with("/api/")
        && raw.len() <= 200
        && raw.chars().all(plain);
    if usable { raw } else { "/" }
}
