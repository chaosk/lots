//! Sessions are temporary: one goes 15 minutes after its storyteller has left.

use std::time::Duration;

use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use jiff::{SignedDuration, Timestamp};
use lots_types::sessions::closed;
use lots_types::sessions::session::ALONE_MS;
use uuid::Uuid;

use super::notices::Nudge;
use super::store;
use crate::error::Result;
use crate::schema::sessions;
use crate::serve::Web;

pub const KEPT_FOR: SignedDuration = SignedDuration::from_millis(ALONE_MS);
/// After starting, how long the server waits for storytellers to return.
const GRACE: SignedDuration = SignedDuration::from_mins(1);
const LOOK_EVERY: Duration = Duration::from_secs(10);

/// Whoever was connected to a server that stopped is gone now: sessions that no
/// server holds have their countdowns started. Countdowns that were already
/// running go on, and sessions that another server runs stay as they are.
pub async fn start_countdowns(web: &Web) -> Result<()> {
    let now = web.clock.now();
    let unheld = sessions::table
        .filter(sessions::storyteller_gone_since.is_null())
        // Kept until deleted.
        .filter(sessions::in_person.eq(false))
        .filter(
            sessions::held_until
                .is_null()
                .or(sessions::held_until.lt(now)),
        );
    diesel::update(unheld)
        .set((
            sessions::storyteller_gone_since.eq(now),
            sessions::held_until.eq(None::<Timestamp>),
        ))
        .execute(&mut web.db.get().await?)
        .await?;
    Ok(())
}

pub async fn forever(web: Web) {
    let mut look = tokio::time::interval(LOOK_EVERY);
    loop {
        look.tick().await;
        // A server that stopped without letting go may not come back.
        if let Err(err) = start_countdowns(&web).await {
            tracing::warn!("sessions no server holds were not counted down: {err}");
        }
        if let Err(err) = remove_abandoned(&web).await {
            tracing::warn!("abandoned sessions were not removed: {err}");
        }
    }
}

/// When a session will be deleted, if its storyteller stays away.
pub fn deleted_at(web: &Web, gone_since: Timestamp) -> Timestamp {
    (gone_since + KEPT_FOR).max(web.sessions.started_at() + GRACE)
}

pub async fn remove_abandoned(web: &Web) -> Result<()> {
    let now = web.clock.now();
    if now < web.sessions.started_at() + GRACE {
        return Ok(());
    }
    let mut conn = web.db.get().await?;
    let gone: Vec<Uuid> =
        diesel::delete(sessions::table.filter(sessions::storyteller_gone_since.le(now - KEPT_FOR)))
            .returning(sessions::id)
            .get_results(&mut conn)
            .await?;
    for session in &gone {
        super::notices::nudge(web, *session, Nudge::Stop(closed::STORYTELLER_GONE)).await;
    }
    if !gone.is_empty() {
        store::drop_unused_texts(&mut conn).await?;
    }
    Ok(())
}
