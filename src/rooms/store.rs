//! Files and rooms in the database.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use lots_core::content::{Content, Pack, Problem};
use lots_core::game::Game;
use lots_types::rooms::Files;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::{Error, Result};
use crate::schema::{content, last_choices, library, rooms};
use crate::store::Connection;

/// How games are written now. Raise it when an older LOTS couldn't read them.
const FORMAT: i32 = 2;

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

/// Removes texts that no library or room uses.
pub async fn drop_unused_texts(conn: &mut Connection) -> Result<()> {
    let unused = content::table
        .filter(diesel::dsl::not(diesel::dsl::exists(
            library::table.filter(library::content_hash.eq(content::hash)),
        )))
        .filter(diesel::dsl::not(diesel::dsl::exists(
            rooms::table.filter(
                rooms::pack_hash
                    .eq(content::hash.nullable())
                    .or(rooms::script_hash.eq(content::hash.nullable())),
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

/// A room as the server that runs it keeps it.
pub struct Saved {
    pub id: Uuid,
    pub version: i64,
    pub game: Game,
    /// The newest last.
    pub recent: Vec<Uuid>,
    pub content: Arc<Content>,
    /// Names these files, so that browsers know when they change.
    pub content_name: String,
}

pub async fn load(conn: &mut Connection, id: Uuid) -> Result<Option<Saved>> {
    type Hash = Option<Vec<u8>>;
    type Row = (i64, i32, String, Vec<Uuid>, Hash, Hash);
    let row: Option<Row> = rooms::table
        .find(id)
        .select((
            rooms::version,
            rooms::format_version,
            rooms::state,
            rooms::recent_commands,
            rooms::pack_hash,
            rooms::script_hash,
        ))
        .first(conn)
        .await
        .optional()?;
    let Some((version, format, state, recent, pack, script)) = row else {
        return Ok(None);
    };
    let unreadable = |why: String| Error::Internal(format!("room {id} can't be read: {why}"));
    if format != FORMAT {
        return Err(unreadable(format!("it is in format {format}")));
    }
    let game = serde_json::from_str(&state).map_err(|err| unreadable(err.to_string()))?;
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
        version,
        game,
        recent,
        content: Arc::new(content),
        content_name,
    }))
}

fn written(game: &Game) -> Result<String> {
    serde_json::to_string(game).map_err(|err| Error::Internal(err.to_string()))
}

/// Files that fit together.
pub struct Played {
    pub pack: Vec<u8>,
    pub script: Vec<u8>,
    pub script_name: String,
}

/// Adds a room. False if another one has the code.
pub async fn create(
    conn: &mut Connection,
    owner: Uuid,
    code: &str,
    files: Option<Played>,
    now: DateTime<Utc>,
) -> Result<bool> {
    let files = files.as_ref();
    let added = diesel::insert_into(rooms::table)
        .values((
            rooms::id.eq(Uuid::new_v4()),
            rooms::code.eq(code),
            rooms::owner_id.eq(owner),
            rooms::pack_hash.eq(files.map(|files| &files.pack)),
            rooms::script_hash.eq(files.map(|files| &files.script)),
            rooms::script_name.eq(files.map(|files| &files.script_name)),
            rooms::created_at.eq(now),
            rooms::version.eq(1),
            rooms::format_version.eq(FORMAT),
            rooms::state.eq(written(&Game::new(owner))?),
            rooms::recent_commands.eq(Vec::<Uuid>::new()),
            rooms::storyteller_gone_since.eq(now),
        ))
        .on_conflict(rooms::code)
        .do_nothing()
        .execute(conn)
        .await?;
    Ok(added > 0)
}

/// Puts other files and another game in a room. False if the room changed since
/// `version`.
pub async fn replace(
    conn: &mut Connection,
    id: Uuid,
    version: i64,
    files: &Played,
    game: &Game,
) -> Result<bool> {
    let replaced = diesel::update(rooms::table.find(id).filter(rooms::version.eq(version)))
        .set((
            rooms::pack_hash.eq(&files.pack),
            rooms::script_hash.eq(&files.script),
            rooms::script_name.eq(&files.script_name),
            rooms::version.eq(version + 1),
            rooms::format_version.eq(FORMAT),
            rooms::state.eq(written(game)?),
            rooms::recent_commands.eq(Vec::<Uuid>::new()),
        ))
        .execute(conn)
        .await?;
    Ok(replaced > 0)
}

/// Notes which files someone chose, for their next room.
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

/// Saves a change made to `version`. False if that is no longer the newest,
/// because another server or request got there first.
pub async fn save(
    conn: &mut Connection,
    id: Uuid,
    version: i64,
    game: &Game,
    recent: &[Uuid],
) -> Result<bool> {
    let saved = diesel::update(rooms::table.find(id).filter(rooms::version.eq(version)))
        .set((
            rooms::version.eq(version + 1),
            rooms::state.eq(written(game)?),
            rooms::recent_commands.eq(recent),
        ))
        .execute(conn)
        .await?;
    Ok(saved > 0)
}

/// Notes that a storyteller is here, and gives the version now saved. `None`
/// if the room is gone.
pub async fn storyteller_here(conn: &mut Connection, id: Uuid) -> Result<Option<i64>> {
    diesel::update(
        rooms::table
            .find(id)
            .filter(rooms::storyteller_gone_since.is_not_null()),
    )
    .set(rooms::storyteller_gone_since.eq(None::<DateTime<Utc>>))
    .execute(conn)
    .await?;
    Ok(rooms::table
        .find(id)
        .select(rooms::version)
        .first(conn)
        .await
        .optional()?)
}

/// Starts the countdown, unless it is running.
pub async fn storyteller_gone(conn: &mut Connection, id: Uuid, now: DateTime<Utc>) -> Result<()> {
    diesel::update(
        rooms::table
            .find(id)
            .filter(rooms::storyteller_gone_since.is_null()),
    )
    .set(rooms::storyteller_gone_since.eq(now))
    .execute(conn)
    .await?;
    Ok(())
}
