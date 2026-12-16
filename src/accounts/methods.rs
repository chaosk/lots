//! Taking away a way to sign in. Adding one is in `email_links` and
//! `discord_sign_in`, because it starts the same way as signing in.

use axum::Json;
use axum::extract::{Path, State};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use lots_types::{ErrorCode, Me};
use uuid::Uuid;

use super::sessions::SignedIn;
use super::store;
use crate::error::Result;
use crate::schema::{accounts, sign_in_methods};
use crate::serve::Web;

pub async fn remove(
    State(web): State<Web>,
    person: SignedIn,
    Path(id): Path<String>,
) -> Result<Json<Me>> {
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let me = web
        .db
        .get()
        .await?
        .transaction(async |conn| {
            // Two removals at once take turns, so the second sees one method left.
            accounts::table
                .find(person.account.id)
                .select(accounts::id)
                .for_update()
                .first::<Uuid>(conn)
                .await?;
            let methods: Vec<Uuid> = sign_in_methods::table
                .filter(sign_in_methods::account_id.eq(person.account.id))
                .select(sign_in_methods::id)
                .load(conn)
                .await?;
            if !methods.contains(&id) {
                return Err(ErrorCode::NotFound.into());
            }
            if methods.len() == 1 {
                return Err(ErrorCode::LastMethod.into());
            }
            diesel::delete(sign_in_methods::table.find(id))
                .execute(conn)
                .await?;
            store::me(conn, person.account).await
        })
        .await?;
    Ok(Json(me))
}
