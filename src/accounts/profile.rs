//! A person's own account.

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use lots_types::{ErrorCode, Me, UpdateMe, clean_display_name, clean_pronouns};

use super::devices::SignedIn;
use super::store::{self, Account};
use crate::error::{Error, Result};
use crate::schema::accounts;
use crate::serve::Web;

pub async fn read(State(web): State<Web>, person: SignedIn) -> Result<Json<Me>> {
    let mut conn = web.db.get().await?;
    Ok(Json(store::me(&mut conn, person.account).await?))
}

/// The name and pronouns as they are kept. The pronouns are `None` when they
/// weren't sent, and hold `None` when they were blank.
pub fn cleaned(
    body: std::result::Result<Json<UpdateMe>, JsonRejection>,
) -> Result<(String, Option<Option<String>>)> {
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let name = clean_display_name(&asked.display_name).map_err(Error::Invalid)?;
    let pronouns = asked.pronouns.as_deref().map(clean_pronouns);
    Ok((name, pronouns.transpose().map_err(Error::Invalid)?))
}

pub async fn update(
    State(web): State<Web>,
    person: SignedIn,
    body: std::result::Result<Json<UpdateMe>, JsonRejection>,
) -> Result<Json<Me>> {
    let (name, pronouns) = cleaned(body)?;
    let mut conn = web.db.get().await?;
    let account = diesel::update(accounts::table.find(person.account.id))
        .set((
            accounts::display_name.eq(name),
            pronouns.map(|pronouns| accounts::pronouns.eq(pronouns)),
        ))
        .returning(Account::as_returning())
        .get_result(&mut conn)
        .await?;
    web.sessions.renamed(account.id);
    Ok(Json(store::me(&mut conn, account).await?))
}
