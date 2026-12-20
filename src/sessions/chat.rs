//! What people in a session write to each other, kept and passed on. Who may
//! read what is in `lots_core::talk::chat`.

use std::collections::BTreeMap;

use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use jiff::{SignedDuration, Timestamp};
use lots_types::sessions::talk::chat::{Channel, Kind, Readable, Reader};
use lots_types::sessions::{ChatMessage, Talk};
use uuid::Uuid;

use crate::error::Result;
use crate::schema::{accounts, messages};
use crate::store::Connection;

/// How far back everyone but storytellers sees.
const SHOWN_FOR: SignedDuration = SignedDuration::from_mins(5);
/// How far back storytellers see.
const MOST_SHOWN: i64 = 500;
/// How much one person can write, and in how long.
const MOST_AT_ONCE: i64 = 8;
const AT_ONCE: SignedDuration = SignedDuration::from_secs(15);

/// A message as it is kept.
pub struct Note {
    pub id: Uuid,
    pub channel: Channel,
    pub from: Uuid,
    pub text: String,
    pub at: Timestamp,
}

impl Note {
    /// What one person receives of it.
    pub fn seen_by(
        &self,
        who: Uuid,
        reader: Reader,
        names: &BTreeMap<Uuid, String>,
    ) -> Option<ChatMessage> {
        let talk = self.channel.seen_by(who, reader, self.from)?;
        let name = |id: &Uuid| names.get(id).cloned().unwrap_or_default();
        Some(ChatMessage {
            id: self.id,
            talk,
            from: self.from,
            name: name(&self.from),
            with: match talk {
                Talk::Player { person } | Talk::Teller { person } => Some(name(&person)),
                Talk::Between { one, other } => {
                    Some(format!("{} and {}", name(&one), name(&other)))
                }
                _ => None,
            },
            text: self.text.clone(),
            at: self.at.as_millisecond(),
        })
    }
}

type Row = (Uuid, Uuid, String, Option<Uuid>, String, Timestamp);

fn note_of((id, from, kind, with, text, at): Row) -> Option<Note> {
    let kind = Kind::named(&kind)?;
    Some(Note {
        id,
        channel: Channel { kind, with },
        from,
        text,
        at,
    })
}

/// One message, as it was kept.
pub async fn note(conn: &mut Connection, session: Uuid, id: Uuid) -> Result<Option<Note>> {
    let row: Option<Row> = messages::table
        .filter(messages::session_id.eq(session))
        .filter(messages::id.eq(id))
        .select((
            messages::id,
            messages::account_id,
            messages::channel,
            messages::with_id,
            messages::body,
            messages::sent_at,
        ))
        .first(conn)
        .await
        .optional()?;
    Ok(row.and_then(note_of))
}

/// Tells other servers with the session open, so that they pass it on too.
pub async fn tell_servers(
    conn: &mut Connection,
    server: Uuid,
    session: Uuid,
    message: Uuid,
) -> Result<()> {
    diesel::sql_query("SELECT pg_notify('lots_chat', $1)")
        .bind::<diesel::sql_types::Text, _>(format!("{server} {session} {message}"))
        .execute(conn)
        .await?;
    Ok(())
}

/// The newest messages of this game that someone may read, oldest first.
pub async fn history(
    conn: &mut Connection,
    session: Uuid,
    who: Uuid,
    reader: Reader,
    now: Timestamp,
) -> Result<Vec<ChatMessage>> {
    let mut query = messages::table
        .filter(messages::session_id.eq(session))
        .order((messages::sent_at.desc(), messages::id.desc()))
        .limit(MOST_SHOWN)
        .select((
            messages::id,
            messages::account_id,
            messages::channel,
            messages::with_id,
            messages::body,
            messages::sent_at,
        ))
        .into_boxed();
    if reader != Reader::Storyteller {
        query = query.filter(messages::sent_at.gt(now - SHOWN_FOR));
    }
    // `seen_by` has the last word. This only keeps the limit for what counts.
    let readable = Readable::by(reader);
    let names = |kinds: &[Kind]| kinds.iter().map(|kind| kind.name()).collect::<Vec<_>>();
    if readable.all.len() < Kind::ALL.len() {
        query = query.filter(
            messages::channel
                .eq_any(names(&readable.all))
                .or(messages::channel
                    .eq_any(names(&readable.with_them))
                    .and(messages::with_id.eq(who)))
                .or(messages::channel
                    .eq_any(names(&readable.by_them))
                    .and(messages::account_id.eq(who))),
        );
    }
    let rows: Vec<Row> = query.load(conn).await?;
    let notes: Vec<Note> = rows.into_iter().rev().filter_map(note_of).collect();
    let mut people: Vec<Uuid> = notes
        .iter()
        .flat_map(|note| [Some(note.from), note.channel.with])
        .flatten()
        .collect();
    people.sort();
    people.dedup();
    let names: Vec<(Uuid, Option<String>)> = accounts::table
        .filter(accounts::id.eq_any(&people))
        .select((accounts::id, accounts::display_name))
        .load(conn)
        .await?;
    let names = names.into_iter();
    let names = names
        .map(|(id, name)| (id, name.unwrap_or_default()))
        .collect();
    let seen = notes.iter();
    Ok(seen
        .filter_map(|note| note.seen_by(who, reader, &names))
        .collect())
}

/// Whether someone has to wait before writing more.
pub async fn too_fast(
    conn: &mut Connection,
    session: Uuid,
    from: Uuid,
    now: Timestamp,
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
pub async fn keep(conn: &mut Connection, session: Uuid, note: &Note) -> Result<bool> {
    let kept = diesel::insert_into(messages::table)
        .values((
            messages::id.eq(note.id),
            messages::session_id.eq(session),
            messages::account_id.eq(note.from),
            messages::channel.eq(note.channel.kind.name()),
            messages::with_id.eq(note.channel.with),
            messages::body.eq(&note.text),
            messages::sent_at.eq(note.at),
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
