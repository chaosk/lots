//! Hears from the database what happened on whichever server: a device signed
//! out (the `device_signed_out` trigger), someone renamed (`account_renamed` and
//! `picture_changed`), chat written (`chat::tell_servers`), and a session to be
//! looked at again or stopped ([`nudge`]).

use std::pin::pin;
use std::time::Duration;

use diesel_async::{RunQueryDsl, SimpleAsyncConnection};
use futures_util::StreamExt;
use uuid::Uuid;

use super::live::Sessions;
use crate::error::{Error, Result};
use crate::serve::Web;
use crate::store::{self, Connection};

/// How long to listen before making sure that the line still works.
const QUIET: Duration = Duration::from_secs(60);

pub async fn connect(url: &str, schema: Option<&str>) -> Result<Connection> {
    let mut conn = store::connect(url, schema)
        .await
        .map_err(|err| Error::Internal(format!("could not listen to the database: {err}")))?;
    conn.batch_execute(
        "LISTEN lots_device_signed_out; LISTEN lots_renamed; LISTEN lots_chat; \
         LISTEN lots_session",
    )
    .await?;
    Ok(conn)
}

/// What the server that runs a session is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nudge {
    /// Read the session's row again: its code, or who is in it, changed.
    Look,
    /// Read the whole session again, and show it: it has other files.
    Reload,
    /// Close every connection with this code: the session was replaced or is gone.
    Stop(u16),
}

impl Nudge {
    fn written(self) -> String {
        match self {
            Self::Look => "look".into(),
            Self::Reload => "reload".into(),
            Self::Stop(code) => format!("stop {code}"),
        }
    }

    fn read(words: &[&str]) -> Option<Self> {
        match words {
            ["look"] => Some(Self::Look),
            ["reload"] => Some(Self::Reload),
            ["stop", code] => code.parse().ok().map(Self::Stop),
            _ => None,
        }
    }

    fn apply(self, sessions: &Sessions, session: Uuid) {
        match self {
            Self::Look => sessions.look(session),
            Self::Reload => sessions.reload(session),
            Self::Stop(code) => sessions.stop(session, code),
        }
    }
}

/// Tells the server that runs this session, whichever it is, once what changed
/// is in the database. This one hears at once; the others, through the
/// database. Otherwise they notice at their next look, a few seconds later.
pub async fn nudge(web: &Web, session: Uuid, nudge: Nudge) {
    nudge.apply(&web.sessions, session);
    let told = async {
        let mut conn = web.db.get().await?;
        let server = web.sessions.server();
        diesel::sql_query("SELECT pg_notify('lots_session', $1)")
            .bind::<diesel::sql_types::Text, _>(format!("{server} {session} {}", nudge.written()))
            .execute(&mut conn)
            .await?;
        Ok::<_, Error>(())
    };
    if let Err(err) = told.await {
        tracing::warn!("other servers were not told about a session: {err}");
    }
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
        "lots_session" => {
            let words: Vec<&str> = payload.split(' ').collect();
            if let [server, session, what @ ..] = words.as_slice()
                && let (Ok(server), Ok(session)) = (server.parse::<Uuid>(), session.parse())
                && server != sessions.server()
                && let Some(nudge) = Nudge::read(what)
            {
                nudge.apply(sessions, session);
            }
        }
        "lots_chat" => {
            let mut ids = payload.split(' ').map(str::parse::<Uuid>);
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

#[cfg(test)]
mod tests {
    use super::Nudge;

    #[test]
    fn a_nudge_is_read_as_it_was_written() {
        for nudge in [Nudge::Look, Nudge::Stop(4001)] {
            let written = nudge.written();
            let words: Vec<&str> = written.split(' ').collect();
            assert_eq!(Nudge::read(&words), Some(nudge));
        }
        assert_eq!(Nudge::read(&["stop"]), None);
        assert_eq!(Nudge::read(&["wake"]), None);
    }
}
