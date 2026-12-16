//! What spectators and storytellers write to each other. Players never receive
//! any of it, nor any sign of it.

use chrono::{DateTime, TimeDelta, Utc};
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use lots_types::sessions::ChatMessage;
use uuid::Uuid;

use crate::error::Result;
use crate::schema::{accounts, spectator_messages as messages};
use crate::store::Connection;

/// How far back spectators see.
const SHOWN_FOR: TimeDelta = TimeDelta::minutes(5);
/// How far back storytellers see.
const MOST_SHOWN: i64 = 200;
/// How much one person can write, and in how long.
const MOST_AT_ONCE: i64 = 8;
const AT_ONCE: TimeDelta = TimeDelta::seconds(15);

/// Who someone is in the chat, if they are in it at all.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    Storyteller,
    Spectator,
}

/// The newest messages of this game, oldest first.
pub async fn history(
    conn: &mut Connection,
    session: Uuid,
    reader: Reader,
    now: DateTime<Utc>,
) -> Result<Vec<ChatMessage>> {
    let mut query = messages::table
        .inner_join(accounts::table)
        .filter(messages::session_id.eq(session))
        .order((messages::sent_at.desc(), messages::id.desc()))
        .limit(MOST_SHOWN)
        .select((
            messages::id,
            messages::account_id,
            accounts::display_name,
            messages::body,
            messages::sent_at,
        ))
        .into_boxed();
    if reader == Reader::Spectator {
        query = query.filter(messages::sent_at.gt(now - SHOWN_FOR));
    }
    type Row = (Uuid, Uuid, Option<String>, String, DateTime<Utc>);
    let rows: Vec<Row> = query.load(conn).await?;
    let shown = rows
        .into_iter()
        .rev()
        .map(|(id, from, name, text, at)| ChatMessage {
            id,
            from,
            name: name.unwrap_or_default(),
            text,
            at: at.timestamp_millis(),
        });
    Ok(shown.collect())
}

/// Whether someone has to wait before writing more.
pub async fn too_fast(
    conn: &mut Connection,
    session: Uuid,
    from: Uuid,
    now: DateTime<Utc>,
) -> Result<bool> {
    let count: i64 = messages::table
        .filter(messages::session_id.eq(session))
        .filter(messages::account_id.eq(from))
        .filter(messages::sent_at.gt(now - AT_ONCE))
        .count()
        .get_result(conn)
        .await?;
    Ok(count >= MOST_AT_ONCE)
}

/// Keeps a message. False if it was already there, sent twice by a browser that
/// lost the answer.
pub async fn keep(conn: &mut Connection, session: Uuid, message: &ChatMessage) -> Result<bool> {
    let at = DateTime::from_timestamp_millis(message.at).unwrap_or_default();
    let kept = diesel::insert_into(messages::table)
        .values((
            messages::id.eq(message.id),
            messages::session_id.eq(session),
            messages::account_id.eq(message.from),
            messages::body.eq(&message.text),
            messages::sent_at.eq(at),
        ))
        .on_conflict(messages::id)
        .do_nothing()
        .execute(conn)
        .await?;
    Ok(kept > 0)
}

/// Another game starts without them.
pub async fn clear(conn: &mut Connection, session: Uuid) -> Result<()> {
    diesel::delete(messages::table.filter(messages::session_id.eq(session)))
        .execute(conn)
        .await?;
    Ok(())
}
