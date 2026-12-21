//! Playing without signing in, where the server allows it. A guest is an account
//! with a name and one device, and no way back to it from another. Once that
//! device is signed out, the account goes too.

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use lots_types::{ErrorCode, UpdateMe};
use uuid::Uuid;

use super::limits::{self, Caller};
use super::store::{self, Account};
use super::{delete_account, devices, profile};
use crate::error::{Error, Result};
use crate::schema::{accounts, devices as devices_table};
use crate::serve::Web;

/// A whole group may share one address.
const PER_CALLER: i32 = 60;

/// Makes a guest with this name, and signs this browser in as them.
pub async fn start(
    State(web): State<Web>,
    caller: Caller,
    headers: HeaderMap,
    body: std::result::Result<Json<UpdateMe>, JsonRejection>,
) -> Result<Response> {
    if !web.config.guests {
        return Err(ErrorCode::NotFound.into());
    }
    let (name, pronouns) = profile::cleaned(body)?;
    let now = web.clock.now();
    let mut conn = web.db.get().await?;
    let from = format!("guest from {}", caller.key());
    limits::hourly(&mut conn, &from, PER_CALLER, now).await?;
    let (cookie, me) = conn
        .transaction(async |conn| {
            store::sign_ups_open(conn).await?;
            let account: Account = diesel::insert_into(accounts::table)
                .values((
                    accounts::id.eq(Uuid::now_v7()),
                    accounts::display_name.eq(name),
                    accounts::pronouns.eq(pronouns.flatten()),
                    accounts::guest.eq(true),
                    accounts::created_at.eq(now),
                ))
                .returning(Account::as_returning())
                .get_result(conn)
                .await?;
            let cookie = devices::start(conn, account.id, &headers, &web.config, now).await?;
            Ok::<_, Error>((cookie, store::me(conn, account).await?))
        })
        .await?;
    Ok(([(header::SET_COOKIE, cookie)], Json(me)).into_response())
}

/// Deletes the guests who can't come back, because they are signed out. One who
/// can't be deleted doesn't keep the others.
pub async fn remove_gone(web: &Web) -> Result<()> {
    let gone: Vec<Uuid> = accounts::table
        .filter(accounts::guest)
        .filter(accounts::id.ne_all(devices_table::table.select(devices_table::account_id)))
        .select(accounts::id)
        .load(&mut web.db.get().await?)
        .await?;
    for guest in gone {
        if let Err(err) = delete_account::erase(web, guest).await {
            tracing::warn!("a guest who left was not deleted: {err}");
        }
    }
    Ok(())
}
