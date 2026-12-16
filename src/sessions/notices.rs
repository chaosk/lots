//! Hears from the database when a device is signed out, on whichever server that
//! happened, and closes its boards. See the `device_signed_out` trigger.

use std::pin::pin;
use std::time::Duration;

use diesel_async::SimpleAsyncConnection;
use futures_util::StreamExt;

use super::live::Sessions;
use crate::error::{Error, Result};
use crate::store::{self, Connection};

/// How long to listen before making sure that the line still works.
const QUIET: Duration = Duration::from_secs(60);

pub async fn connect(url: &str, schema: Option<&str>) -> Result<Connection> {
    let mut conn = store::connect(url, schema)
        .await
        .map_err(|err| Error::Internal(format!("could not listen to the database: {err}")))?;
    conn.batch_execute("LISTEN lots_device_signed_out").await?;
    Ok(conn)
}

/// Listens, and connects again whenever the line breaks. Meanwhile the checks
/// in `live` still notice everything, a little later.
pub async fn listen(mut conn: Connection, sessions: Sessions, url: String, schema: Option<String>) {
    loop {
        {
            let mut notices = pin!(conn.notifications_stream());
            while let Ok(Some(Ok(notice))) = tokio::time::timeout(QUIET, notices.next()).await {
                if let Ok(device) = notice.payload.parse() {
                    sessions.device_signed_out(device);
                }
            }
        }
        while conn.batch_execute("SELECT 1").await.is_err() {
            match connect(&url, schema.as_deref()).await {
                Ok(new) => conn = new,
                Err(err) => {
                    tracing::warn!("{err}");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    }
}
