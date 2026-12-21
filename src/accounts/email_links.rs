//! Links sent by email, to sign in or to add an address to an account.

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use jiff::SignedDuration;
use lettre::Address;
use lots_types::{
    ConfirmLinkRequest, EmailLinkRequest, ErrorCode, LinkFor, LinkUsed, Me, MethodKind,
};
use uuid::Uuid;

use super::devices::SignedIn;
use super::discord_sign_in::safe_page;
use super::limits::{self, Caller};
use super::methods;
use super::{codes, devices, store};
use crate::email::Mail;
use crate::error::{Error, Result};
use crate::schema::{accounts, email_links};
use crate::serve::Web;

const LIFETIME: SignedDuration = SignedDuration::from_mins(15);
const PER_CALLER: i32 = 20;
const PER_ADDRESS: i32 = 5;
pub const SIGN_IN: &str = "sign_in";
pub const LINK: &str = "link";

type Asked = std::result::Result<Json<EmailLinkRequest>, JsonRejection>;

/// Sends a link to sign in. The answer is the same whether or not the address
/// has an account.
pub async fn ask(State(web): State<Web>, caller: Caller, body: Asked) -> Result<StatusCode> {
    send(&web, &caller, body, None).await
}

/// Sends a link that adds an address to this person's account. The answer is
/// the same whether or not the address has an account of its own.
pub async fn ask_to_add(
    State(web): State<Web>,
    person: SignedIn,
    caller: Caller,
    body: Asked,
) -> Result<StatusCode> {
    person.may_add_method(web.clock.now())?;
    send(&web, &caller, body, Some(person.account.id)).await
}

async fn send(web: &Web, caller: &Caller, body: Asked, adding: Option<Uuid>) -> Result<StatusCode> {
    let mailer = web.mailer.as_ref().ok_or(ErrorCode::NotFound)?;
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let purpose = if adding.is_some() { LINK } else { SIGN_IN };
    let address = clean_address(&asked.address)?;
    let return_page = safe_page(&asked.return_page);
    let now = web.clock.now();
    let code = codes::new_code();
    let id = Uuid::now_v7();
    {
        let mut conn = web.db.get().await?;
        let from = format!("email from {}", caller.key());
        limits::hourly(&mut conn, &from, PER_CALLER, now).await?;
        limits::hourly(&mut conn, &format!("email to {address}"), PER_ADDRESS, now).await?;
        conn.transaction(async |conn| {
            // Only the newest link works.
            diesel::delete(
                email_links::table
                    .filter(email_links::address.eq(&address))
                    .filter(email_links::purpose.eq(purpose))
                    .filter(email_links::account_id.is_not_distinct_from(adding)),
            )
            .execute(conn)
            .await?;
            diesel::insert_into(email_links::table)
                .values((
                    email_links::id.eq(id),
                    email_links::address.eq(&address),
                    email_links::code_hash.eq(codes::hash(&code)),
                    email_links::purpose.eq(purpose),
                    email_links::account_id.eq(adding),
                    email_links::expires_at.eq(now + LIFETIME),
                    email_links::return_page.eq(return_page),
                ))
                .execute(conn)
                .await?;
            Ok::<_, Error>(())
        })
        .await?;
    }
    // After '#', the code stays in the browser and out of server logs.
    let name = &web.config.name;
    let (subject, task, page) = match adding {
        None => (
            format!("Your {name} sign-in link"),
            format!("Open this link to sign in to {name}:"),
            "sign-in/link",
        ),
        Some(_) => (
            format!("Add this address to your {name} account"),
            format!(
                "Open this link where you're signed in to {name}, to add this address to your \
                 account:"
            ),
            "account/email",
        ),
    };
    let link = format!("{}{page}#{code}", web.config.public_url);
    mailer
        .send(Mail {
            to: address,
            subject,
            body: format!(
                "{task}\n\n{link}\n\n\
                 It works once, for 15 minutes. If you didn't ask for it, you can ignore this \
                 email.\n"
            ),
        })
        .await?;
    Ok(StatusCode::ACCEPTED)
}

/// Which address a link is for, so that the page it opens can say so before it
/// is used. Otherwise someone could send a link to their own account, and whoever
/// opened it would be signed in as them without knowing. It tells only whoever
/// has the link, who could use it anyway.
pub async fn look(
    State(web): State<Web>,
    body: std::result::Result<Json<ConfirmLinkRequest>, JsonRejection>,
) -> Result<Json<LinkFor>> {
    set_up(&web)?;
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let mut conn = web.db.get().await?;
    let address: String = email_links::table
        .filter(email_links::code_hash.eq(codes::hash(&asked.code)))
        .filter(email_links::used_at.is_null())
        .filter(email_links::expires_at.gt(web.clock.now()))
        .select(email_links::address)
        .first(&mut conn)
        .await
        .optional()?
        .ok_or(ErrorCode::LinkExpired)?;
    Ok(Json(LinkFor { address }))
}

/// Uses a link. One to sign in signs this browser in. One to add an address
/// works only where the person who asked is signed in, so nobody can be led to
/// add their address to someone else's account.
pub async fn confirm(
    State(web): State<Web>,
    headers: HeaderMap,
    body: std::result::Result<Json<ConfirmLinkRequest>, JsonRejection>,
) -> Result<Response> {
    set_up(&web)?;
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let now = web.clock.now();
    let mut conn = web.db.get().await?;
    let person = devices::find(&mut conn, &headers, &web.config, now).await?;
    // Refusing undoes the whole transaction, so the link can still be used.
    let (cookie, me, return_page, added): (_, Me, String, _) = conn
        .transaction(async |conn| {
            let (address, adding, page): (String, Option<Uuid>, String) = diesel::update(
                email_links::table
                    .filter(email_links::code_hash.eq(codes::hash(&asked.code)))
                    .filter(email_links::used_at.is_null())
                    .filter(email_links::expires_at.gt(now)),
            )
            .set(email_links::used_at.eq(now))
            .returning((
                email_links::address,
                email_links::account_id,
                email_links::return_page,
            ))
            .get_result(conn)
            .await
            .optional()?
            .ok_or(ErrorCode::LinkExpired)?;
            if let Some(adding) = adding {
                let person = person.ok_or(ErrorCode::SignedOut)?;
                if person.account.id != adding {
                    return Err(Error::Invalid(
                        "That link was asked for by another account. Sign in to that one first.",
                    ));
                }
                store::attach(conn, adding, MethodKind::Email, &address, now).await?;
                let me = store::me(conn, person.account).await?;
                return Ok((None, me, page, Some((adding, address))));
            }
            let id = store::find_or_create(conn, MethodKind::Email, &address, now).await?;
            let cookie = devices::start(conn, id, &headers, &web.config, now).await?;
            let account = accounts::table
                .find(id)
                .select(store::Account::as_select())
                .first(conn)
                .await?;
            Ok((Some(cookie), store::me(conn, account).await?, page, None))
        })
        .await?;
    if let Some((account, address)) = added {
        let what = format!("{address} was added to");
        methods::tell_owner(&web, account, &what, Some(&address), None).await;
    }
    let cookie = cookie.map(|cookie| [(header::SET_COOKIE, cookie)]);
    Ok((cookie, Json(LinkUsed { me, return_page })).into_response())
}

/// Links sent before email was turned off don't work after it.
fn set_up(web: &Web) -> Result<()> {
    match web.mailer {
        Some(_) => Ok(()),
        None => Err(ErrorCode::NotFound.into()),
    }
}

/// The address as it is stored and compared.
fn clean_address(raw: &str) -> Result<String> {
    let address = raw.trim().to_lowercase();
    let usable = address.len() <= 254
        && !address.chars().any(|c| c.is_control() || c.is_whitespace())
        && address.parse::<Address>().is_ok();
    if usable {
        Ok(address)
    } else {
        Err(Error::Invalid("Enter an email address."))
    }
}
