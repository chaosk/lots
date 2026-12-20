//! Deleting an account, with everything it owns. Other tables refer to the
//! account with `ON DELETE CASCADE`, so later features are covered too.

use axum::extract::State;
use axum::response::Response;
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use jiff::SignedDuration;
use lots_types::ErrorCode;

use super::admin;
use super::devices::{self, SignedIn};
use crate::error::{Error, Result};
use crate::schema::{accounts, email_links, sign_in_methods};
use crate::serve::Web;
use crate::sessions;

/// How recently they must have signed in, so that a device left unlocked isn't
/// enough.
const FRESH: SignedDuration = SignedDuration::from_mins(10);

pub async fn delete(State(web): State<Web>, person: SignedIn) -> Result<Response> {
    if web.clock.now() - person.signed_in_at >= FRESH {
        return Err(ErrorCode::FreshSignInNeeded.into());
    }
    let id = person.account.id;
    let now = web.clock.now();
    let left = web
        .db
        .get()
        .await?
        .transaction(async |conn| {
            // Sessions first, in the order in which a running session locks
            // things.
            let left = sessions::leave_every_session(conn, id, now).await?;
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
            Ok::<_, Error>(left)
        })
        .await?;
    sessions::tell_left(&web, &left);
    Ok(devices::signed_out(&web.config))
}
