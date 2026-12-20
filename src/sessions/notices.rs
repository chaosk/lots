//! Hears from the database what happened on whichever server: a device signed
//! out (the `device_signed_out` trigger), someone renamed (`account_renamed` and
//! `picture_changed`), and chat written (`chat::tell_servers`).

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
    conn.batch_execute("LISTEN lots_device_signed_out; LISTEN lots_renamed; LISTEN lots_chat")
        .await?;
    Ok(conn)
}

fn heard(sessions: &Sessions, channel: &str, payload: &str) {
    match channel {
        "lots_device_signed_out" => {
            if let Ok(device) = payload.parse() {
                sessions.device_signed_out(device);
            }
        }
        "lots_renamed" => {
            if let Ok(account) = payload.parse() {
                sessions.renamed(account);
            }
        }
        "lots_chat" => {
            let mut ids = payload.split(' ').map(str::parse::<uuid::Uuid>);
            if let (Some(Ok(server)), Some(Ok(session)), Some(Ok(message))) =
                (ids.next(), ids.next(), ids.next())
                && server != sessions.server()
            {
                sessions.written(session, message);
            }
        }
        _ => {}
    }
}

/// Listens, and connects again whenever the line breaks. Meanwhile the checks
/// in `live` still notice everything, a little later.
pub async fn listen(mut conn: Connection, sessions: Sessions, url: String, schema: Option<String>) {
    loop {
        let quiet = {
            let mut notices = pin!(conn.notifications_stream());
            loop {
                match tokio::time::timeout(QUIET, notices.next()).await {
                    Ok(Some(Ok(notice))) => heard(&sessions, &notice.channel, &notice.payload),
                    Err(_) => break true,
                    Ok(_) => break false,
                }
            }
        };
        // A line that stopped telling is replaced, even if it still answers.
        let mut broken = !quiet;
        while broken || conn.batch_execute("SELECT 1").await.is_err() {
            match connect(&url, schema.as_deref()).await {
                Ok(new) => (conn, broken) = (new, false),
                Err(err) => {
                    tracing::warn!("{err}");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    }
}
