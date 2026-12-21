//! Taking away a way to sign in, and telling the owner of every change. Adding
//! one is in `email_links` and `discord_sign_in`, because it starts the same way
//! as signing in.

use axum::Json;
use axum::extract::{Path, State};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use lots_types::{ErrorCode, Me, MethodKind};
use uuid::Uuid;

use super::devices::SignedIn;
use super::store;
use crate::email::Mail;
use crate::error::Result;
use crate::schema::{accounts, sign_in_methods};
use crate::serve::Web;

pub async fn remove(
    State(web): State<Web>,
    person: SignedIn,
    Path(id): Path<String>,
) -> Result<Json<Me>> {
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    person.fresh(web.clock.now())?;
    let account = person.account.id;
    let mut removed = None;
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
            let gone: (String, String) = diesel::delete(sign_in_methods::table.find(id))
                .returning((sign_in_methods::kind, sign_in_methods::identifier))
                .get_result(conn)
                .await?;
            removed = Some(gone);
            store::me(conn, person.account).await
        })
        .await?;
    if let Some((kind, identifier)) = removed {
        let kind = store::kind(&kind);
        let what = format!("{} was removed from", named(kind, &identifier));
        // A removed address hears of it too, as it may be the owner's.
        let gone = (kind == Some(MethodKind::Email)).then_some(identifier.as_str());
        tell_owner(&web, account, &what, None, gone).await;
    }
    Ok(Json(me))
}

/// What a way to sign in is called in an email to its owner.
fn named(kind: Option<MethodKind>, identifier: &str) -> String {
    match kind {
        Some(MethodKind::Email) => identifier.to_string(),
        _ => "Discord".into(),
    }
}

/// Emails every address of an account but `except`, and `also` one that was
/// taken off it, that `what` happened to it,
/// such as "Discord was added to". Whoever has a stolen cookie can change how to
/// sign in, as long as they signed in lately, but not without the owner hearing
/// of it. Failing to tell them doesn't undo the change.
pub async fn tell_owner(
    web: &Web,
    account: Uuid,
    what: &str,
    except: Option<&str>,
    also: Option<&str>,
) {
    let addresses = match web.db.get().await {
        Ok(mut conn) => store::addresses(&mut conn, account).await,
        Err(err) => Err(err.into()),
    };
    let mut addresses = match addresses {
        Ok(addresses) => addresses,
        Err(err) => {
            tracing::warn!("nobody was told of a change in how to sign in: {err}");
            return;
        }
    };
    addresses.extend(also.map(str::to_string));
    let body = format!(
        "{what} your {} account.\n\n\
         If that wasn't you, sign in at {}account, remove what you don't know, and \
         sign out of every device.\n",
        web.config.name, web.config.public_url
    );
    for to in addresses
        .into_iter()
        .filter(|one| Some(one.as_str()) != except)
    {
        let mail = Mail {
            to,
            subject: format!("How you sign in to {} changed", web.config.name),
            body: body.clone(),
        };
        if let Err(err) = web.mailer.send(mail).await {
            tracing::warn!("someone wasn't told of a change in how to sign in: {err}");
        }
    }
}
