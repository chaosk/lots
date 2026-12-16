//! Deleting an account, with everything it owns. Other tables refer to the
//! account with `ON DELETE CASCADE`, so later features are covered too.

use axum::extract::State;
use axum::response::Response;
use chrono::TimeDelta;
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use lots_types::ErrorCode;

use super::admin;
use super::sessions::{self, SignedIn};
use crate::error::{Error, Result};
use crate::schema::{accounts, email_links, sign_in_methods};
use crate::serve::Web;

/// How recently they must have signed in, so that a device left unlocked isn't
/// enough.
const FRESH: TimeDelta = TimeDelta::minutes(10);

pub async fn delete(State(web): State<Web>, person: SignedIn) -> Result<Response> {
    if web.clock.now() - person.signed_in_at >= FRESH {
        return Err(ErrorCode::FreshSignInNeeded.into());
    }
    let id = person.account.id;
    web.db
        .get()
        .await?
        .transaction(async |conn| {
            admin::take_turns(conn).await?;
            // Links to sign in belong to an address, not to an account.
            let addresses = sign_in_methods::table
                .filter(sign_in_methods::account_id.eq(id))
                .filter(sign_in_methods::kind.eq("email"))
                .select(sign_in_methods::identifier);
            diesel::delete(email_links::table.filter(email_links::address.eq_any(addresses)))
                .execute(conn)
                .await?;
            let was_admin: Option<bool> = diesel::delete(accounts::table.find(id))
                .returning(accounts::admin)
                .get_result(conn)
                .await
                .optional()?;
            if was_admin == Some(true) {
                admin::keep_one(conn).await?;
            }
            Ok::<_, Error>(())
        })
        .await?;
    Ok(sessions::signed_out(&web.config))
}
