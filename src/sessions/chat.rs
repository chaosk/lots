//! What people in a session write to each other, and who receives it. Nobody is
//! told that there is something they may not read, except that everyone sees
//! when one player passes another a message.

use std::collections::BTreeMap;

use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use jiff::{SignedDuration, Timestamp};
use lots_types::sessions::part::Part;
use lots_types::sessions::session::Session;
use lots_types::sessions::{ChatMessage, ONLY_BESIDE, Talk};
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

const EVERYONE: &str = "everyone";
const SPECTATORS: &str = "spectators";
const STORYTELLERS: &str = "storytellers";
const DIRECT: &str = "direct";
const TELLERS: &str = "tellers";

/// What someone is, as far as messages are concerned.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    Storyteller,
    Player,
    Spectator,
}

impl From<Part> for Reader {
    fn from(part: Part) -> Self {
        match part {
            Part::Storyteller => Self::Storyteller,
            Part::Player { .. } => Self::Player,
            Part::Spectator => Self::Spectator,
        }
    }
}

/// Where a message goes, the same for everyone who reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    kind: &'static str,
    /// The player who talks with storytellers, or who a direct message is for.
    with: Option<Uuid>,
}

impl Channel {
    /// Where `from` writes with `to`, or why they can't.
    pub fn of(session: &Session, from: Uuid, to: Talk) -> std::result::Result<Self, &'static str> {
        let Some(reader) = session.part_of(from).map(Reader::from) else {
            return Err("You aren't in this session.");
        };
        let channel = |kind, with| Ok(Self { kind, with });
        match (to, reader) {
            (Talk::Everyone, Reader::Spectator) => {
                Err("Only players and storytellers can write here.")
            }
            (Talk::Everyone, _) => channel(EVERYONE, None),
            (Talk::Spectators, Reader::Player) => {
                Err("Only spectators and storytellers can write here.")
            }
            (Talk::Spectators, _) => channel(SPECTATORS, None),
            (Talk::Storytellers, Reader::Player) => channel(STORYTELLERS, Some(from)),
            (Talk::Player { person }, Reader::Storyteller) => match session.part_of(person) {
                Some(Part::Player { .. }) => channel(STORYTELLERS, Some(person)),
                _ => Err("They aren't playing now."),
            },
            // Only to those beside (feature 006).
            (Talk::Player { person }, Reader::Player) => {
                if session.neighbours(from).contains(&person) {
                    channel(DIRECT, Some(person))
                } else if session.fellows(from).iter().any(|one| one.person == person) {
                    Err(ONLY_BESIDE)
                } else {
                    Err("They aren't playing now.")
                }
            }
            (Talk::Between { .. }, _) => Err("Only the two players can write there."),
            (Talk::Tellers, Reader::Storyteller) => channel(TELLERS, None),
            (Talk::Tellers, _) => Err("Only storytellers can write there."),
            (Talk::Storytellers | Talk::Player { .. }, _) => Err("Only players can write there."),
        }
    }

    /// Who a direct message between players is for.
    pub fn between_players(self) -> Option<Uuid> {
        self.with.filter(|_| self.kind == DIRECT)
    }

    /// How this looks to someone, if they may read what `from` wrote here.
    fn seen_by(self, who: Uuid, reader: Reader, from: Uuid) -> Option<Talk> {
        match (self.kind, reader) {
            (EVERYONE, _) => Some(Talk::Everyone),
            (SPECTATORS, Reader::Storyteller | Reader::Spectator) => Some(Talk::Spectators),
            (TELLERS, Reader::Storyteller) => Some(Talk::Tellers),
            (STORYTELLERS, Reader::Storyteller) => Some(Talk::Player { person: self.with? }),
            (STORYTELLERS, Reader::Player) if self.with == Some(who) => Some(Talk::Storytellers),
            (DIRECT, Reader::Player) if from == who => Some(Talk::Player { person: self.with? }),
            (DIRECT, Reader::Player) if self.with == Some(who) => {
                Some(Talk::Player { person: from })
            }
            // The same for both directions.
            (DIRECT, Reader::Storyteller) => {
                let with = self.with?;
                let (one, other) = (from.min(with), from.max(with));
                Some(Talk::Between { one, other })
            }
            _ => None,
        }
    }
}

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
                Talk::Player { person } => Some(name(&person)),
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
    let kinds = [EVERYONE, SPECTATORS, STORYTELLERS, DIRECT, TELLERS];
    let kind = kinds.into_iter().find(|one| *one == kind)?;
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
    query = match reader {
        Reader::Storyteller => query,
        Reader::Spectator => query.filter(messages::channel.eq_any([EVERYONE, SPECTATORS])),
        Reader::Player => query.filter(
            messages::channel
                .eq(EVERYONE)
                .or(messages::with_id.eq(who))
                .or(messages::channel
                    .eq(DIRECT)
                    .and(messages::account_id.eq(who))),
        ),
    };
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
            messages::channel.eq(note.channel.kind),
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
