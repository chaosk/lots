//! Removes what has expired. Nothing depends on it running on time, because
//! expired items are ignored anyway.

use std::time::Duration;

use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use jiff::{SignedDuration, Timestamp};

use super::{devices, guests};
use crate::error::Result;
use crate::schema::{discord_attempts, email_links, request_counts};
use crate::serve::Web;
use crate::store::Connection;

/// Runs at startup, then once a day.
pub async fn daily(web: Web) {
    let mut day = tokio::time::interval(Duration::from_secs(24 * 60 * 60));
    loop {
        day.tick().await;
        let done = match web.db.get().await {
            Ok(mut conn) => remove_expired(&mut conn, web.clock.now()).await,
            Err(err) => Err(err.into()),
        };
        if let Err(err) = done {
            tracing::warn!("expired items were not removed: {err}");
        }
        if let Err(err) = guests::remove_gone(&web).await {
            tracing::warn!("guests who left were not deleted: {err}");
        }
    }
}

pub async fn remove_expired(conn: &mut Connection, now: Timestamp) -> Result<()> {
    devices::remove_expired(conn, now).await?;
    diesel::delete(
        email_links::table.filter(
            email_links::expires_at
                .le(now)
                .or(email_links::used_at.is_not_null()),
        ),
    )
    .execute(conn)
    .await?;
    diesel::delete(discord_attempts::table.filter(discord_attempts::expires_at.le(now)))
        .execute(conn)
        .await?;
    // Counts are for a clock hour.
    diesel::delete(
        request_counts::table
            .filter(request_counts::window_start.le(now - SignedDuration::from_hours(1))),
    )
    .execute(conn)
    .await?;
    Ok(())
}
