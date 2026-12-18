//! Files and sessions in the database.

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use lots_core::content::{Content, Pack, Problem, Sides};
use lots_core::part::Part;
use lots_core::session::Session;
use lots_types::sessions::Files;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::chat;
use crate::error::{Error, Result};
use crate::schema::{
    accounts, content, last_choices, library, pictures, session_members, sessions,
};
use crate::store::Connection;

/// How sessions are written now. Raise it when an older LOTS couldn't read them.
const FORMAT: i32 = 3;

/// Keeps a file's text, unless the same one is there already.
pub async fn keep_text(conn: &mut Connection, kind: &str, text: &str) -> Result<Vec<u8>> {
    let hash = Sha256::digest(text.as_bytes()).to_vec();
    diesel::insert_into(content::table)
        .values((
            content::hash.eq(&hash),
            content::kind.eq(kind),
            content::body.eq(text),
        ))
        .on_conflict(content::hash)
        // Changes nothing, but stops it from being removed at this moment.
        .do_update()
        .set(content::kind.eq(kind))
        .execute(conn)
        .await?;
    Ok(hash)
}

/// Removes texts that no library or session uses.
pub async fn drop_unused_texts(conn: &mut Connection) -> Result<()> {
    let unused = content::table
        .filter(diesel::dsl::not(diesel::dsl::exists(
            library::table.filter(library::content_hash.eq(content::hash)),
        )))
        .filter(diesel::dsl::not(diesel::dsl::exists(
            sessions::table.filter(
                sessions::pack_hash
                    .eq(content::hash.nullable())
                    .or(sessions::script_hash.eq(content::hash.nullable())),
            ),
        )));
    match diesel::delete(unused).execute(conn).await {
        // Someone began to use one just now. The next round looks again.
        Err(diesel::result::Error::DatabaseError(
            diesel::result::DatabaseErrorKind::ForeignKeyViolation,
            _,
        )) => Ok(()),
        done => Ok(done.map(drop)?),
    }
}

/// The text of a file that is known to be there.
pub async fn text(conn: &mut Connection, hash: &[u8]) -> Result<String> {
    Ok(content::table
        .find(hash)
        .select(content::body)
        .first(conn)
        .await?)
}

/// A pack and a script together.
pub async fn resolve(
    conn: &mut Connection,
    pack: &[u8],
    script: &[u8],
) -> Result<std::result::Result<Content, Vec<Problem>>> {
    let (pack, script) = (text(conn, pack).await?, text(conn, script).await?);
    Ok(Pack::read(&pack).and_then(|pack| Content::read(&pack, &script)))
}

/// What a pack calls the two sides.
pub async fn sides(conn: &mut Connection, pack: Option<&[u8]>) -> Result<Sides> {
    let Some(pack) = pack else {
        return Ok(Sides::default());
    };
    let pack = Pack::read(&text(conn, pack).await?);
    Ok(pack.map(|pack| pack.sides().clone()).unwrap_or_default())
}

/// A session as the server that runs it keeps it.
pub struct Saved {
    pub id: Uuid,
    pub code: String,
    pub version: i64,
    pub session: Session,
    /// The newest last.
    pub recent: Vec<Uuid>,
    pub content: Arc<Content>,
    /// Names these files, so that browsers know when they change.
    pub content_name: String,
    /// Since when no storyteller has been connected.
    pub gone_since: Option<DateTime<Utc>>,
}

pub async fn load(conn: &mut Connection, id: Uuid) -> Result<Option<Saved>> {
    type Hash = Option<Vec<u8>>;
    type Gone = Option<DateTime<Utc>>;
    type Row = (String, i64, i32, String, Vec<Uuid>, Hash, Hash, Gone);
    let row: Option<Row> = sessions::table
        .find(id)
        .select((
            sessions::code,
            sessions::version,
            sessions::format_version,
            sessions::state,
            sessions::recent_commands,
            sessions::pack_hash,
            sessions::script_hash,
            sessions::storyteller_gone_since,
        ))
        .first(conn)
        .await
        .optional()?;
    let Some((code, version, format, state, recent, pack, script, gone_since)) = row else {
        return Ok(None);
    };
    let unreadable = |why: String| Error::Internal(format!("session {id} can't be read: {why}"));
    if format != FORMAT {
        return Err(unreadable(format!("it is in format {format}")));
    }
    let session = read(&state)?;
    let (content, content_name) = match pack.zip(script) {
        None => (Content::none(), "none".into()),
        Some((pack, script)) => {
            let content = resolve(conn, &pack, &script)
                .await?
                .map_err(|_| unreadable("its files are no longer accepted".into()))?;
            let name = Sha256::digest([pack, script].concat());
            let name = name[..8].iter().map(|byte| format!("{byte:02x}"));
            (content, name.collect())
        }
    };
    Ok(Some(Saved {
        id,
        code,
        version,
        session,
        recent,
        content: Arc::new(content),
        content_name,
        gone_since,
    }))
}

fn written(session: &Session) -> Result<String> {
    serde_json::to_string(session).map_err(|err| Error::Internal(err.to_string()))
}

pub fn read(state: &str) -> Result<Session> {
    serde_json::from_str(state).map_err(|err| Error::Internal(format!("a session's state: {err}")))
}

/// Notes who is in a session, where that can be searched.
async fn note_members(conn: &mut Connection, id: Uuid, session: &Session) -> Result<()> {
    diesel::delete(session_members::table.filter(session_members::session_id.eq(id)))
        .execute(conn)
        .await?;
    let members: Vec<_> = session
        .people
        .iter()
        .map(|(person, one)| {
            let part = match one.part {
                Part::Storyteller => "storyteller",
                Part::Player { .. } => "player",
                Part::Spectator => "spectator",
            };
            (
                session_members::session_id.eq(id),
                session_members::account_id.eq(*person),
                session_members::part.eq(part),
            )
        })
        .collect();
    diesel::insert_into(session_members::table)
        .values(members)
        .execute(conn)
        .await?;
    Ok(())
}

/// When the pictures of those who have one last changed.
pub async fn pictures(conn: &mut Connection, people: &[Uuid]) -> Result<BTreeMap<Uuid, i64>> {
    let rows: Vec<(Uuid, DateTime<Utc>)> = pictures::table
        .filter(pictures::account_id.eq_any(people))
        .select((pictures::account_id, pictures::changed_at))
        .load(conn)
        .await?;
    let changed = rows.into_iter().map(|(id, at)| (id, at.timestamp_millis()));
    Ok(changed.collect())
}

/// What these people are called now, and their pronouns if they gave any.
pub async fn names(conn: &mut Connection, people: &[Uuid]) -> Result<(Names, Names)> {
    let rows: Vec<(Uuid, Option<String>, Option<String>)> = accounts::table
        .filter(accounts::id.eq_any(people))
        .select((accounts::id, accounts::display_name, accounts::pronouns))
        .load(conn)
        .await?;
    let (mut names, mut pronouns) = (Names::new(), Names::new());
    for (id, name, theirs) in rows {
        names.extend(name.map(|name| (id, name)));
        pronouns.extend(theirs.map(|theirs| (id, theirs)));
    }
    Ok((names, pronouns))
}

/// Words by whose they are.
type Names = BTreeMap<Uuid, String>;

/// Files that fit together.
pub struct Played {
    pub pack: Vec<u8>,
    pub script: Vec<u8>,
    pub script_name: String,
    /// The rules pack's, where people can go to talk by day.
    pub locations: Vec<String>,
}

/// Adds a session. False if another one has the code.
pub async fn create(
    conn: &mut Connection,
    owner: Uuid,
    code: &str,
    files: Option<Played>,
    now: DateTime<Utc>,
) -> Result<bool> {
    let files = files.as_ref();
    let id = Uuid::new_v4();
    let mut session = Session::new(owner, now.timestamp_millis());
    if let Some(files) = files {
        session.use_locations(&files.locations);
    }
    let added = diesel::insert_into(sessions::table)
        .values((
            sessions::id.eq(id),
            sessions::code.eq(code),
            sessions::owner_id.eq(owner),
            sessions::pack_hash.eq(files.map(|files| &files.pack)),
            sessions::script_hash.eq(files.map(|files| &files.script)),
            sessions::script_name.eq(files.map(|files| &files.script_name)),
            sessions::created_at.eq(now),
            sessions::version.eq(1),
            sessions::format_version.eq(FORMAT),
            sessions::state.eq(written(&session)?),
            sessions::recent_commands.eq(Vec::<Uuid>::new()),
            sessions::storyteller_gone_since.eq(now),
        ))
        .on_conflict(sessions::code)
        .do_nothing()
        .execute(conn)
        .await?;
    if added > 0 {
        note_members(conn, id, &session).await?;
    }
    Ok(added > 0)
}

/// Puts other files and another game in a session. False if the session changed
/// since `version`.
pub async fn replace(
    conn: &mut Connection,
    id: Uuid,
    version: i64,
    files: &Played,
    session: &Session,
) -> Result<bool> {
    let replaced = diesel::update(
        sessions::table
            .find(id)
            .filter(sessions::version.eq(version)),
    )
    .set((
        sessions::pack_hash.eq(&files.pack),
        sessions::script_hash.eq(&files.script),
        sessions::script_name.eq(&files.script_name),
        sessions::version.eq(version + 1),
        sessions::format_version.eq(FORMAT),
        sessions::state.eq(written(session)?),
        sessions::recent_commands.eq(Vec::<Uuid>::new()),
    ))
    .execute(conn)
    .await?;
    if replaced > 0 {
        chat::clear(conn, id).await?;
    }
    Ok(replaced > 0)
}

/// Notes which files someone chose, for their next session.
pub async fn remember_choice(conn: &mut Connection, owner: Uuid, files: Files) -> Result<()> {
    let choice = (
        last_choices::pack_id.eq(files.pack),
        last_choices::script_id.eq(files.script),
    );
    diesel::insert_into(last_choices::table)
        .values((last_choices::owner_id.eq(owner), choice))
        .on_conflict(last_choices::owner_id)
        .do_update()
        .set(choice)
        .execute(conn)
        .await?;
    Ok(())
}

/// The files someone chose last, unless one has been deleted since.
pub async fn last_choice(conn: &mut Connection, owner: Uuid) -> Result<Option<Files>> {
    let choice: Option<(Uuid, Uuid)> = last_choices::table
        .find(owner)
        .select((last_choices::pack_id, last_choices::script_id))
        .first(conn)
        .await
        .optional()?;
    Ok(choice.map(|(pack, script)| Files { pack, script }))
}

/// Saves a change made to `version`, from one state to another. False if that is no longer the newest,
/// because another server or request got there first.
pub async fn save(
    conn: &mut Connection,
    id: Uuid,
    version: i64,
    (before, session): (&Session, &Session),
    recent: &[Uuid],
) -> Result<bool> {
    let state = written(session)?;
    conn.transaction(async |conn| {
        let saved = diesel::update(
            sessions::table
                .find(id)
                .filter(sessions::version.eq(version)),
        )
        .set((
            sessions::version.eq(version + 1),
            sessions::owner_id.eq(session.owner),
            sessions::state.eq(state),
            sessions::recent_commands.eq(recent),
        ))
        .execute(conn)
        .await?;
        if saved > 0 && before.people != session.people {
            note_members(conn, id, session).await?;
        }
        if saved > 0 && before.number != session.number {
            chat::clear(conn, id).await?;
        }
        Ok(saved > 0)
    })
    .await
}

/// The version and code a session has now. `None` if it is gone.
pub async fn look(conn: &mut Connection, id: Uuid) -> Result<Option<(i64, String)>> {
    Ok(sessions::table
        .find(id)
        .select((sessions::version, sessions::code))
        .first(conn)
        .await
        .optional()?)
}

/// Notes that a storyteller is here.
pub async fn storyteller_here(conn: &mut Connection, id: Uuid) -> Result<()> {
    diesel::update(
        sessions::table
            .find(id)
            .filter(sessions::storyteller_gone_since.is_not_null()),
    )
    .set(sessions::storyteller_gone_since.eq(None::<DateTime<Utc>>))
    .execute(conn)
    .await?;
    Ok(())
}

/// Starts the countdown, unless it is running.
pub async fn storyteller_gone(conn: &mut Connection, id: Uuid, now: DateTime<Utc>) -> Result<()> {
    diesel::update(
        sessions::table
            .find(id)
            .filter(sessions::storyteller_gone_since.is_null()),
    )
    .set(sessions::storyteller_gone_since.eq(now))
    .execute(conn)
    .await?;
    Ok(())
}

/// Takes someone out of every session they are in, because their account is
/// blocked or about to be deleted. Where nobody else could run the session,
/// nothing changes. Gives the sessions that changed.
pub async fn leave_every_session(
    conn: &mut Connection,
    account: Uuid,
    now: DateTime<Utc>,
) -> Result<Vec<Uuid>> {
    let theirs = session_members::table
        .filter(session_members::account_id.eq(account))
        .select(session_members::session_id);
    let found: Vec<(Uuid, i64, String, Vec<Uuid>)> = sessions::table
        .filter(sessions::id.eq_any(theirs))
        .order(sessions::id)
        .select((
            sessions::id,
            sessions::version,
            sessions::state,
            sessions::recent_commands,
        ))
        .for_update()
        .load(conn)
        .await?;
    let mut changed = Vec::new();
    for (id, version, state, recent) in found {
        let before = read(&state)?;
        if let Some(session) = before.without(account, now.timestamp_millis()) {
            save(conn, id, version, (&before, &session), &recent).await?;
            changed.push(id);
        }
    }
    Ok(changed)
}
