//! Each member's rules packs and scripts. Other people's answer like ones that
//! don't exist.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use lots_core::content::{Content, Pack};
use lots_types::ErrorCode;
use lots_types::sessions::{FileDetails, Files, Imported, LibraryEntry, NewPack, NewScript};
use uuid::Uuid;

use super::store::{self, Played};
use crate::accounts::devices::SignedIn;
use crate::error::{Error, Result};
use crate::schema::{content, library};
use crate::serve::Web;
use crate::store::Connection;

/// Enough for anyone, and not enough to fill the disk.
const MOST_FILES: i64 = 100;

type Body<T> = std::result::Result<Json<T>, JsonRejection>;

pub async fn add_pack(
    State(web): State<Web>,
    person: SignedIn,
    body: Body<NewPack>,
) -> Result<Json<Imported>> {
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let pack = Pack::read(&new.text).map_err(Error::File)?;
    let unsupported = pack.unsupported();
    let file = File {
        kind: "pack",
        text: &new.text,
        name: pack.name(),
        pack: None,
    };
    let entry = add(&web, person.account.id, file).await?;
    Ok(Json(Imported { entry, unsupported }))
}

pub async fn add_script(
    State(web): State<Web>,
    person: SignedIn,
    body: Body<NewScript>,
) -> Result<Json<Imported>> {
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let owner = person.account.id;
    let pack = {
        let mut conn = web.db.get().await?;
        let hash = find(&mut conn, owner, new.pack, "pack").await?;
        store::text(&mut conn, &hash).await?
    };
    let content = Pack::read(&pack)
        .and_then(|pack| Content::read(&pack, &new.text))
        .map_err(Error::File)?;
    let file = File {
        kind: "script",
        text: &new.text,
        name: &content.script.name,
        pack: Some(new.pack),
    };
    let entry = add(&web, owner, file).await?;
    Ok(Json(Imported {
        entry,
        unsupported: content.unsupported,
    }))
}

struct File<'a> {
    kind: &'static str,
    text: &'a str,
    name: &'a str,
    pack: Option<Uuid>,
}

async fn add(web: &Web, owner: Uuid, file: File<'_>) -> Result<LibraryEntry> {
    let now = web.clock.now();
    web.db
        .get()
        .await?
        .transaction(async |conn| {
            let hash = store::keep_text(conn, file.kind, file.text).await?;
            let mine = library::table.filter(library::owner_id.eq(owner));
            let others: i64 = mine
                .filter(library::content_hash.ne(&hash))
                .count()
                .get_result(conn)
                .await?;
            if others >= MOST_FILES {
                return Err(ErrorCode::LibraryFull.into());
            }
            // Importing a file again keeps its place.
            let (id, added_at): (Uuid, DateTime<Utc>) = diesel::insert_into(library::table)
                .values((
                    library::id.eq(Uuid::new_v4()),
                    library::owner_id.eq(owner),
                    library::content_hash.eq(&hash),
                    library::pack_id.eq(file.pack),
                    library::name.eq(file.name),
                    library::added_at.eq(now),
                ))
                .on_conflict((library::owner_id, library::content_hash))
                .do_update()
                .set(library::pack_id.eq(file.pack))
                .returning((library::id, library::added_at))
                .get_result(conn)
                .await?;
            Ok::<_, Error>(LibraryEntry {
                id,
                name: file.name.into(),
                added_at: added_at.to_rfc3339(),
                pack: file.pack,
            })
        })
        .await
}

pub async fn packs(web: State<Web>, person: SignedIn) -> Result<Json<Vec<LibraryEntry>>> {
    list(&web, person, "pack").await
}

pub async fn scripts(web: State<Web>, person: SignedIn) -> Result<Json<Vec<LibraryEntry>>> {
    list(&web, person, "script").await
}

/// The newest first.
async fn list(web: &Web, person: SignedIn, kind: &str) -> Result<Json<Vec<LibraryEntry>>> {
    type Row = (Uuid, String, DateTime<Utc>, Option<Uuid>);
    let rows: Vec<Row> = library::table
        .inner_join(content::table)
        .filter(library::owner_id.eq(person.account.id))
        .filter(content::kind.eq(kind))
        .order((library::added_at.desc(), library::id))
        .select((
            library::id,
            library::name,
            library::added_at,
            library::pack_id,
        ))
        .load(&mut web.db.get().await?)
        .await?;
    let entries = rows
        .into_iter()
        .map(|(id, name, added_at, pack)| LibraryEntry {
            id,
            name,
            added_at: added_at.to_rfc3339(),
            pack,
        });
    Ok(Json(entries.collect()))
}

pub async fn pack(web: State<Web>, person: SignedIn, id: Path<String>) -> Result<Response> {
    show(&web, person, &id, "pack").await
}

pub async fn script(web: State<Web>, person: SignedIn, id: Path<String>) -> Result<Response> {
    show(&web, person, &id, "script").await
}

/// A file and what LOTS reads in it.
async fn show(web: &Web, person: SignedIn, id: &str, kind: &str) -> Result<Response> {
    let mut conn = web.db.get().await?;
    let (entry, text) = open(&mut conn, person.account.id, id, kind).await?;
    let read = if kind == "pack" {
        Some(Pack::read(&text).map(|pack| pack.contents()))
    } else if let Some(pack) = entry.pack {
        let hash = find(&mut conn, person.account.id, pack, "pack").await?;
        let pack = store::text(&mut conn, &hash).await?;
        Some(Pack::read(&pack).and_then(|pack| Content::read(&pack, &text)))
    } else {
        None
    };
    let (content, problems) = match read {
        None => (None, Vec::new()),
        Some(Ok(content)) => (Some(content), Vec::new()),
        Some(Err(problems)) => (None, problems),
    };
    let details = FileDetails {
        entry,
        content,
        problems,
    };
    let private = [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))];
    Ok((private, Json(details)).into_response())
}

pub async fn pack_file(web: State<Web>, person: SignedIn, id: Path<String>) -> Result<Response> {
    download(&web, person, &id, "pack").await
}

pub async fn script_file(web: State<Web>, person: SignedIn, id: Path<String>) -> Result<Response> {
    download(&web, person, &id, "script").await
}

/// The file itself, exactly as it was imported.
async fn download(web: &Web, person: SignedIn, id: &str, kind: &str) -> Result<Response> {
    let mut conn = web.db.get().await?;
    let (entry, text) = open(&mut conn, person.account.id, id, kind).await?;
    let usual = if kind == "pack" { "rules-pack" } else { kind };
    let name = file_name(&entry.name, usual);
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{name}\""))
        .map_err(|err| Error::Internal(err.to_string()))?;
    let headers = [
        (header::CONTENT_DISPOSITION, disposition),
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        ),
        (
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ),
        (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
    ];
    Ok((headers, text).into_response())
}

/// A name that is safe in a header and on any disk.
fn file_name(name: &str, usual: &str) -> String {
    let words = name.split(|one: char| !one.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    let name = words.join("-").to_ascii_lowercase();
    let name = if name.is_empty() { usual } else { &name };
    format!("{name}.json")
}

/// One of this person's files, with its text.
async fn open(
    conn: &mut Connection,
    owner: Uuid,
    id: &str,
    kind: &str,
) -> Result<(LibraryEntry, String)> {
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let row: Option<(String, DateTime<Utc>, Option<Uuid>, String)> = library::table
        .inner_join(content::table)
        .filter(library::id.eq(id))
        .filter(library::owner_id.eq(owner))
        .filter(content::kind.eq(kind))
        .select((
            library::name,
            library::added_at,
            library::pack_id,
            content::body,
        ))
        .first(conn)
        .await
        .optional()?;
    let (name, added_at, pack, text) = row.ok_or(ErrorCode::NotFound)?;
    let entry = LibraryEntry {
        id,
        name,
        added_at: added_at.to_rfc3339(),
        pack,
    };
    Ok((entry, text))
}

pub async fn remove_pack(
    web: State<Web>,
    person: SignedIn,
    id: Path<String>,
) -> Result<StatusCode> {
    remove(&web, person, &id, "pack").await
}

pub async fn remove_script(
    web: State<Web>,
    person: SignedIn,
    id: Path<String>,
) -> Result<StatusCode> {
    remove(&web, person, &id, "script").await
}

async fn remove(web: &Web, person: SignedIn, id: &str, kind: &str) -> Result<StatusCode> {
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let mut conn = web.db.get().await?;
    find(&mut conn, person.account.id, id, kind).await?;
    diesel::delete(library::table.find(id))
        .execute(&mut conn)
        .await?;
    store::drop_unused_texts(&mut conn).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Which text one of this person's files has.
async fn find(conn: &mut Connection, owner: Uuid, id: Uuid, kind: &str) -> Result<Vec<u8>> {
    library::table
        .inner_join(content::table)
        .filter(library::id.eq(id))
        .filter(library::owner_id.eq(owner))
        .filter(content::kind.eq(kind))
        .select(library::content_hash)
        .first(conn)
        .await
        .optional()?
        .ok_or_else(|| ErrorCode::NotFound.into())
}

/// The original example that comes with LOTS.
const EXAMPLE_PACK: &str = include_str!("../../content/example/lighthouse.pack.json");
const EXAMPLE_SCRIPT: &str = include_str!("../../content/example/gull-rock.script.json");

/// Puts the example in someone's library, unless it is there already.
pub async fn add_example(State(web): State<Web>, person: SignedIn) -> Result<Json<Files>> {
    let owner = person.account.id;
    let pack = Pack::read(EXAMPLE_PACK).map_err(Error::File)?;
    let content = Content::read(&pack, EXAMPLE_SCRIPT).map_err(Error::File)?;
    let file = File {
        kind: "pack",
        text: EXAMPLE_PACK,
        name: pack.name(),
        pack: None,
    };
    let pack = add(&web, owner, file).await?.id;
    let file = File {
        kind: "script",
        text: EXAMPLE_SCRIPT,
        name: &content.script.name,
        pack: Some(pack),
    };
    let script = add(&web, owner, file).await?.id;
    Ok(Json(Files { pack, script }))
}

/// Two of this person's files, if a game can be played with them.
pub async fn to_play_with(conn: &mut Connection, owner: Uuid, files: Files) -> Result<Played> {
    let pack = find(conn, owner, files.pack, "pack").await?;
    let script = find(conn, owner, files.script, "script").await?;
    let content = store::resolve(conn, &pack, &script)
        .await?
        .map_err(Error::File)?;
    Ok(Played {
        pack,
        script,
        script_name: content.script.name,
        locations: content.locations,
    })
}
