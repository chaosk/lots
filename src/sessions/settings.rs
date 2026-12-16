//! How a storyteller likes to run votes, kept with their account.

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use lots_types::ErrorCode;
use lots_types::sessions::VoteSettings;
use lots_types::sessions::game::PACE_MS;

use crate::accounts::devices::SignedIn;
use crate::error::Result;
use crate::schema::vote_settings;
use crate::serve::Web;

pub async fn show(State(web): State<Web>, person: SignedIn) -> Result<Json<VoteSettings>> {
    let found: Option<(i32, bool)> = vote_settings::table
        .find(person.account.id)
        .select((vote_settings::per_seat_ms, vote_settings::countdown))
        .first(&mut web.db.get().await?)
        .await
        .optional()?;
    let settings = found.map(|(per_seat_ms, countdown)| VoteSettings {
        per_seat_ms: per_seat_ms.unsigned_abs(),
        countdown,
    });
    Ok(Json(settings.unwrap_or_default()))
}

pub async fn change(
    State(web): State<Web>,
    person: SignedIn,
    body: std::result::Result<Json<VoteSettings>, JsonRejection>,
) -> Result<Json<VoteSettings>> {
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let pace = i32::try_from(asked.per_seat_ms).map_err(|_| ErrorCode::InvalidRequest)?;
    if !PACE_MS.contains(&asked.per_seat_ms) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let values = (
        vote_settings::per_seat_ms.eq(pace),
        vote_settings::countdown.eq(asked.countdown),
    );
    diesel::insert_into(vote_settings::table)
        .values((vote_settings::account_id.eq(person.account.id), values))
        .on_conflict(vote_settings::account_id)
        .do_update()
        .set(values)
        .execute(&mut web.db.get().await?)
        .await?;
    Ok(Json(asked))
}
