//! Rooms are temporary: one goes 15 minutes after its storyteller has left.

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use lots_types::rooms::closed;
use uuid::Uuid;

use super::store;
use crate::error::Result;
use crate::schema::rooms;
use crate::serve::Web;

pub const KEPT_FOR: TimeDelta = TimeDelta::minutes(15);
/// After starting, how long the server waits for storytellers to return.
const GRACE: TimeDelta = TimeDelta::minutes(1);
const LOOK_EVERY: Duration = Duration::from_secs(10);

/// Whoever was connected until the server stopped is gone now. Countdowns that
/// were already running go on.
pub async fn start_countdowns(web: &Web) -> Result<()> {
    diesel::update(rooms::table.filter(rooms::storyteller_gone_since.is_null()))
        .set(rooms::storyteller_gone_since.eq(web.clock.now()))
        .execute(&mut web.db.get().await?)
        .await?;
    Ok(())
}

pub async fn forever(web: Web) {
    let mut look = tokio::time::interval(LOOK_EVERY);
    loop {
        look.tick().await;
        if let Err(err) = remove_abandoned(&web).await {
            tracing::warn!("abandoned rooms were not removed: {err}");
        }
    }
}

/// When a room will be deleted, if its storyteller stays away.
pub fn deleted_at(web: &Web, gone_since: DateTime<Utc>) -> DateTime<Utc> {
    (gone_since + KEPT_FOR).max(web.rooms.started_at() + GRACE)
}

pub async fn remove_abandoned(web: &Web) -> Result<()> {
    let now = web.clock.now();
    if now < web.rooms.started_at() + GRACE {
        return Ok(());
    }
    let mut conn = web.db.get().await?;
    let gone: Vec<Uuid> =
        diesel::delete(rooms::table.filter(rooms::storyteller_gone_since.le(now - KEPT_FOR)))
            .returning(rooms::id)
            .get_results(&mut conn)
            .await?;
    for room in &gone {
        web.rooms.stop(*room, closed::GONE);
    }
    if !gone.is_empty() {
        store::drop_unused_texts(&mut conn).await?;
    }
    Ok(())
}
