//! Files and sessions in the database.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use jiff::Timestamp;
use lots_core::content::{Content, Pack, Problem, Sides};
use lots_core::messages::Message;
use lots_core::part::Part;
use lots_core::session::Session;
use lots_types::sessions::Files;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::chat;
use super::formats::{self, FORMAT, Votes};
use crate::error::{Error, Result};
use crate::schema::{
    accounts, content, last_choices, library, pictures, session_members, sessions,
};
use crate::store::Connection;

/// How many packs with scripts, and packs alone, are kept read.
const MOST_PARSED: usize = 32;

/// Texts never change once they are kept, so what was read from them stays true.
#[derive(Default)]
struct Parsed {
    contents: HashMap<(Vec<u8>, Vec<u8>), Arc<Content>>,
    sides: HashMap<Vec<u8>, Sides>,
}

static PARSED: LazyLock<Mutex<Parsed>> = LazyLock::new(Mutex::default);

fn parsed() -> std::sync::MutexGuard<'static, Parsed> {
    PARSED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes room for one more, by forgetting any one.
fn room_in<K: Clone + Eq + std::hash::Hash, V>(map: &mut HashMap<K, V>) {
    if map.len() >= MOST_PARSED
        && let Some(any) = map.keys().next().cloned()
    {
        map.remove(&any);
    }
}

/// Reading a large file takes a while, so it doesn't hold up other requests.
async fn off_the_runtime<T: Send + 'static>(
    read: impl FnOnce() -> T + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(read)
        .await
        .map_err(|err| Error::Internal(format!("a file could not be read: {err}")))
}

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

/// A pack and a script together, read once for everyone who uses them.
pub async fn resolve(
    conn: &mut Connection,
    pack: &[u8],
    script: &[u8],
) -> Result<std::result::Result<Arc<Content>, Vec<Problem>>> {
    let key = (pack.to_vec(), script.to_vec());
    if let Some(found) = parsed().contents.get(&key) {
        return Ok(Ok(found.clone()));
    }
    let (pack, script) = (text(conn, pack).await?, text(conn, script).await?);
    let read =
        off_the_runtime(move || Pack::read(&pack).and_then(|pack| Content::read(&pack, &script)));
    let content = match read.await? {
        Ok(content) => Arc::new(content),
        Err(problems) => return Ok(Err(problems)),
    };
    let mut parsed = parsed();
    room_in(&mut parsed.contents);
    parsed.contents.insert(key, content.clone());
    Ok(Ok(content))
}

/// What a pack calls the two sides.
pub async fn sides(conn: &mut Connection, pack: Option<&[u8]>) -> Result<Sides> {
    let Some(pack) = pack else {
        return Ok(Sides::default());
    };
    if let Some(found) = parsed().sides.get(pack) {
        return Ok(found.clone());
    }
    let text = text(conn, pack).await?;
    let read = off_the_runtime(move || Pack::read(&text).map(|pack| pack.sides().clone()));
    let sides = read.await?.unwrap_or_default();
    let mut parsed = parsed();
    room_in(&mut parsed.sides);
    parsed.sides.insert(pack.to_vec(), sides.clone());
    Ok(sides)
}

/// What names a pack and script together, so that browsers know when they change.
fn content_name(files: Option<(&[u8], &[u8])>) -> String {
    let Some((pack, script)) = files else {
        return "none".into();
    };
    let name = Sha256::digest([pack, script].concat());
    name[..8].iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A session's files, without the rest of it.
pub async fn files_of(conn: &mut Connection, id: Uuid) -> Result<Option<Arc<Content>>> {
    type Hash = Option<Vec<u8>>;
    let row: Option<(Hash, Hash)> = sessions::table
        .find(id)
        .select((sessions::pack_hash, sessions::script_hash))
        .first(conn)
        .await
        .optional()?;
    let Some((pack, script)) = row else {
        return Ok(None);
    };
    let Some((pack, script)) = pack.zip(script) else {
        return Ok(Some(Arc::new(Content::none())));
    };
    let content = resolve(conn, &pack, &script).await?;
    let content = content.map_err(|_| {
        Error::Internal(format!(
            "session {id} has files that are no longer accepted"
        ))
    })?;
    Ok(Some(content))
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
    pub gone_since: Option<Timestamp>,
}

pub async fn load(conn: &mut Connection, id: Uuid) -> Result<Option<Saved>> {
    type Hash = Option<Vec<u8>>;
    type Gone = Option<Timestamp>;
    type Row = (
        String,
        i64,
        i32,
        String,
        String,
        String,
        Vec<Uuid>,
        Hash,
        Hash,
        Gone,
    );
    let row: Option<Row> = sessions::table
        .find(id)
        .select((
            sessions::code,
            sessions::version,
            sessions::format_version,
            sessions::state,
            sessions::night_messages,
            sessions::votes,
            sessions::recent_commands,
            sessions::pack_hash,
            sessions::script_hash,
            sessions::storyteller_gone_since,
        ))
        .first(conn)
        .await
        .optional()?;
    let Some((code, version, format, state, messages, votes, recent, pack, script, gone_since)) =
        row
    else {
        return Ok(None);
    };
    let unreadable = |why: String| Error::Internal(format!("session {id} can't be read: {why}"));
    let session = formats::read(format, &state, &messages, &votes).map_err(unreadable)?;
    let (content, content_name) = match pack.zip(script) {
        None => (Arc::new(Content::none()), content_name(None)),
        Some((pack, script)) => {
            let content = resolve(conn, &pack, &script)
                .await?
                .map_err(|_| unreadable("its files are no longer accepted".into()))?;
            (content, content_name(Some((&pack, &script))))
        }
    };
    Ok(Some(Saved {
        id,
        code,
        version,
        session,
        recent,
        content,
        content_name,
        gone_since,
    }))
}

/// The state, without the night messages and the votes, which are written on
/// their own.
fn written(session: &mut Session) -> Result<String> {
    let messages = std::mem::take(&mut session.messages);
    let votes = Votes::take(&mut session.game);
    let written = serde_json::to_string(session);
    session.messages = messages;
    votes.put(&mut session.game);
    written.map_err(|err| Error::Internal(err.to_string()))
}

fn votes_written(session: &mut Session) -> Result<String> {
    let votes = Votes::take(&mut session.game);
    let written = serde_json::to_string(&votes);
    votes.put(&mut session.game);
    written.map_err(|err| Error::Internal(err.to_string()))
}

/// Whether nothing but the votes changed.
fn only_votes_changed(before: &Session, session: &mut Session) -> bool {
    let votes = Votes::take(&mut session.game);
    Votes::of(&before.game).put(&mut session.game);
    let same = *before == *session;
    votes.put(&mut session.game);
    same
}

fn messages_written(messages: &[Message]) -> Result<String> {
    serde_json::to_string(messages).map_err(|err| Error::Internal(err.to_string()))
}

/// A saved session, whatever format it was written in.
pub fn read(id: Uuid, format: i32, state: &str, messages: &str, votes: &str) -> Result<Session> {
    formats::read(format, state, messages, votes)
        .map_err(|why| Error::Internal(format!("session {id} can't be read: {why}")))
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
    let rows: Vec<(Uuid, Timestamp)> = pictures::table
        .filter(pictures::account_id.eq_any(people))
        .select((pictures::account_id, pictures::changed_at))
        .load(conn)
        .await?;
    let changed = rows.into_iter().map(|(id, at)| (id, at.as_millisecond()));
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
    in_person: bool,
    now: Timestamp,
) -> Result<bool> {
    let files = files.as_ref();
    let id = Uuid::new_v4();
    let mut session = Session::new(owner, now.as_millisecond());
    session.in_person = in_person;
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
            sessions::state.eq(written(&mut session)?),
            sessions::night_messages.eq(messages_written(&session.messages)?),
            sessions::votes.eq(votes_written(&mut session)?),
            sessions::recent_commands.eq(Vec::<Uuid>::new()),
            // One in person is kept, so it never counts down.
            sessions::storyteller_gone_since.eq((!in_person).then_some(now)),
            sessions::in_person.eq(in_person),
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
    session: &mut Session,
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
        sessions::night_messages.eq(messages_written(&session.messages)?),
        sessions::votes.eq(votes_written(session)?),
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
    (before, session): (&Session, &mut Session),
    recent: &[Uuid],
) -> Result<bool> {
    let votes = votes_written(session)?;
    // Most moves while a vote goes on. Nothing else is written, so it takes one
    // statement. A session that an older LOTS wrote since it was read is written
    // in full instead.
    if only_votes_changed(before, session) {
        let saved = diesel::update(
            sessions::table
                .find(id)
                .filter(sessions::version.eq(version))
                .filter(sessions::format_version.eq(FORMAT)),
        )
        .set((
            sessions::version.eq(version + 1),
            sessions::votes.eq(&votes),
            sessions::recent_commands.eq(recent),
        ))
        .execute(conn)
        .await?;
        if saved > 0 {
            crate::observe::metrics::state_written(votes.len());
            return Ok(true);
        }
    }
    let state = written(session)?;
    crate::observe::metrics::state_written(state.len() + votes.len());
    // They are most of a session by the end of a game, and change only at night.
    let changed = before.messages != session.messages;
    let session = &*session;
    conn.transaction(async |conn| {
        // The format it was in, since it was read.
        let format: Option<i32> = diesel::update(
            sessions::table
                .find(id)
                .filter(sessions::version.eq(version)),
        )
        .set((
            sessions::version.eq(version + 1),
            sessions::owner_id.eq(session.owner),
            sessions::state.eq(state),
            sessions::votes.eq(votes),
            sessions::recent_commands.eq(recent),
        ))
        .returning(sessions::format_version)
        .get_result(conn)
        .await
        .optional()?;
        let saved = format.is_some();
        // What an older format kept elsewhere is written now, with the rest.
        if format.is_some_and(|format| format != FORMAT) || (saved && changed) {
            diesel::update(sessions::table.find(id))
                .set((
                    sessions::night_messages.eq(messages_written(&session.messages)?),
                    sessions::format_version.eq(FORMAT),
                ))
                .execute(conn)
                .await?;
        }
        if saved && before.people != session.people {
            note_members(conn, id, session).await?;
        }
        if saved && before.number != session.number {
            chat::clear(conn, id).await?;
        }
        Ok(saved)
    })
    .await
}

/// What a session's row says now. `None` if it is gone.
pub struct Looked {
    pub version: i64,
    pub code: String,
    /// Whether its countdown runs.
    pub counting: bool,
}

pub async fn look(conn: &mut Connection, id: Uuid) -> Result<Option<Looked>> {
    let found: Option<(i64, String, bool)> = sessions::table
        .find(id)
        .select((
            sessions::version,
            sessions::code,
            sessions::storyteller_gone_since.is_not_null(),
        ))
        .first(conn)
        .await
        .optional()?;
    Ok(found.map(|(version, code, counting)| Looked {
        version,
        code,
        counting,
    }))
}

/// Notes that a storyteller is here.
pub async fn storyteller_here(conn: &mut Connection, id: Uuid) -> Result<()> {
    diesel::update(
        sessions::table
            .find(id)
            .filter(sessions::storyteller_gone_since.is_not_null()),
    )
    .set(sessions::storyteller_gone_since.eq(None::<Timestamp>))
    .execute(conn)
    .await?;
    Ok(())
}

/// Holds a session for this server until then, or lets go of it.
pub async fn hold(conn: &mut Connection, id: Uuid, until: Option<Timestamp>) -> Result<()> {
    diesel::update(sessions::table.find(id))
        .set(sessions::held_until.eq(until))
        .execute(conn)
        .await?;
    Ok(())
}

/// Starts the countdown, unless it is running.
pub async fn storyteller_gone(conn: &mut Connection, id: Uuid, now: Timestamp) -> Result<()> {
    diesel::update(
        sessions::table
            .find(id)
            .filter(sessions::storyteller_gone_since.is_null())
            .filter(sessions::in_person.eq(false)),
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
    now: Timestamp,
) -> Result<Vec<Uuid>> {
    let theirs = session_members::table
        .filter(session_members::account_id.eq(account))
        .select(session_members::session_id);
    // Its id, version and format, the state, night messages and votes, and recent moves.
    type Row = (Uuid, i64, i32, String, String, String, Vec<Uuid>);
    let found: Vec<Row> = sessions::table
        .filter(sessions::id.eq_any(theirs))
        .order(sessions::id)
        .select((
            sessions::id,
            sessions::version,
            sessions::format_version,
            sessions::state,
            sessions::night_messages,
            sessions::votes,
            sessions::recent_commands,
        ))
        .for_update()
        .load(conn)
        .await?;
    let mut changed = Vec::new();
    for (id, version, format, state, messages, votes, recent) in found {
        // What they wrote at night goes too.
        let before = read(id, format, &state, &messages, &votes)?;
        if let Some(mut session) = before.without(account, now.as_millisecond()) {
            save(conn, id, version, (&before, &mut session), &recent).await?;
            changed.push(id);
        }
    }
    Ok(changed)
}
