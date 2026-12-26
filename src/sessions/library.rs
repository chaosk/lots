//! Each member's rules packs and scripts. Other people's answer like ones that
//! don't exist.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use jiff::Timestamp;
use lots_core::content::{Content, Pack, Problem, SCRIPT_BYTES};
use lots_types::ErrorCode;
use lots_types::sessions::{FileDetails, Files, Imported, LibraryEntry, NewPack, NewScript};
use uuid::Uuid;

use super::links;
use super::store::{self, Played};
use crate::accounts::devices::SignedIn;
use crate::error::{Error, Result};
use crate::schema::{content, library};
use crate::serve::Web;
use crate::store::Connection;

/// Enough for anyone, and not enough to fill the disk.
const MOST_FILES: i64 = 100;

type Body<T> = std::result::Result<Json<T>, JsonRejection>;

fn imported(entry: LibraryEntry, unsupported: Vec<String>) -> Imported {
    Imported {
        entry,
        unsupported,
        unchanged: false,
        broken: Vec::new(),
    }
}

pub async fn add_pack(
    State(web): State<Web>,
    person: SignedIn,
    body: Body<NewPack>,
) -> Result<Json<Imported>> {
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let pack = Pack::read(&new.text).map_err(Error::File)?;
    let file = File {
        kind: "pack",
        text: &new.text,
        name: pack.name(),
        pack: None,
        link: None,
    };
    let entry = add(&web, person.account.id, file).await?;
    Ok(Json(imported(entry, pack.unsupported())))
}

pub async fn add_script(
    State(web): State<Web>,
    person: SignedIn,
    body: Body<NewScript>,
) -> Result<Json<Imported>> {
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let owner = person.account.id;
    let (text, link) = script_text(&web, &new).await?;
    let content = read_script(&web, owner, new.pack, &text).await?;
    let file = File {
        kind: "script",
        text: &text,
        name: &content.script.name,
        pack: Some(new.pack),
        link: link.as_deref(),
    };
    let entry = add(&web, owner, file).await?;
    Ok(Json(imported(entry, content.unsupported)))
}

/// A script's text, as sent or from its link, and the link.
async fn script_text(web: &Web, new: &NewScript) -> Result<(String, Option<String>)> {
    match &new.link {
        Some(link) if new.text.is_empty() => {
            let private = web.config.private_links;
            let text = links::fetch(link, SCRIPT_BYTES, private).await.map_err(
                |links::Refused(why)| {
                    Error::File(vec![Problem {
                        path: String::new(),
                        message: why,
                    }])
                },
            )?;
            Ok((text, Some(link.trim().to_string())))
        }
        None if !new.text.is_empty() => Ok((new.text.clone(), None)),
        _ => Err(ErrorCode::InvalidRequest.into()),
    }
}

/// A script, read with one of this person's packs.
async fn read_script(web: &Web, owner: Uuid, pack: Uuid, text: &str) -> Result<Content> {
    let pack = {
        let mut conn = web.db.get().await?;
        let hash = find(&mut conn, owner, pack, "pack").await?;
        store::text(&mut conn, &hash).await?
    };
    Pack::read(&pack)
        .and_then(|pack| Content::read(&pack, text))
        .map_err(Error::File)
}

struct File<'a> {
    kind: &'static str,
    text: &'a str,
    name: &'a str,
    pack: Option<Uuid>,
    link: Option<&'a str>,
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
            let row: Row = diesel::insert_into(library::table)
                .values((
                    library::id.eq(Uuid::new_v4()),
                    library::owner_id.eq(owner),
                    library::content_hash.eq(&hash),
                    library::pack_id.eq(file.pack),
                    library::name.eq(file.name),
                    library::added_at.eq(now),
                    library::link.eq(file.link),
                ))
                .on_conflict((library::owner_id, library::content_hash))
                .do_update()
                .set((library::pack_id.eq(file.pack), library::link.eq(file.link)))
                .returning(ROW)
                .get_result(conn)
                .await?;
            Ok::<_, Error>(entry(row))
        })
        .await
}

pub async fn replace_pack(
    State(web): State<Web>,
    person: SignedIn,
    id: Path<String>,
    body: Body<NewPack>,
) -> Result<Json<Imported>> {
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let owner = person.account.id;
    let pack = Pack::read(&new.text).map_err(Error::File)?;
    let file = File {
        kind: "pack",
        text: &new.text,
        name: pack.name(),
        pack: None,
        link: None,
    };
    let (entry, unchanged) = replace(&web, owner, id, file).await?;
    // Its scripts are read with it from now on, so say which no longer can be.
    let mut conn = web.db.get().await?;
    let scripts: Vec<(String, String)> = library::table
        .inner_join(content::table)
        .filter(library::owner_id.eq(owner))
        .filter(library::pack_id.eq(id))
        .filter(content::kind.eq("script"))
        .order(library::name)
        .select((library::name, content::body))
        .load(&mut conn)
        .await?;
    let broken = scripts
        .into_iter()
        .filter(|(_, text)| Content::read(&pack, text).is_err())
        .map(|(name, _)| name)
        .collect();
    Ok(Json(Imported {
        unchanged,
        broken,
        ..imported(entry, pack.unsupported())
    }))
}

pub async fn replace_script(
    State(web): State<Web>,
    person: SignedIn,
    id: Path<String>,
    body: Body<NewScript>,
) -> Result<Json<Imported>> {
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let owner = person.account.id;
    // Nothing is fetched for a file that isn't there.
    {
        let mut conn = web.db.get().await?;
        find(&mut conn, owner, id, "script").await?;
    }
    let (text, link) = script_text(&web, &new).await?;
    let content = read_script(&web, owner, new.pack, &text).await?;
    let file = File {
        kind: "script",
        text: &text,
        name: &content.script.name,
        pack: Some(new.pack),
        link: link.as_deref(),
    };
    let (entry, unchanged) = replace(&web, owner, id, file).await?;
    Ok(Json(Imported {
        unchanged,
        ..imported(entry, content.unsupported)
    }))
}

/// Puts a new version of a file in the place of the one kept, which sessions
/// that already play with it keep. Says whether the text stayed the same.
async fn replace(web: &Web, owner: Uuid, id: Uuid, file: File<'_>) -> Result<(LibraryEntry, bool)> {
    let now = web.clock.now();
    let mut conn = web.db.get().await?;
    let replaced = conn
        .transaction(async |conn| {
            let kept = find(conn, owner, id, file.kind).await?;
            let hash = store::keep_text(conn, file.kind, file.text).await?;
            let unchanged = hash == kept;
            if !unchanged {
                let twin: Option<String> = library::table
                    .filter(library::owner_id.eq(owner))
                    .filter(library::content_hash.eq(&hash))
                    .select(library::name)
                    .first(conn)
                    .await
                    .optional()?;
                if let Some(twin) = twin {
                    return Err(Error::File(vec![Problem {
                        path: String::new(),
                        message: format!(
                            "That is the same file as “{twin}”, which you have already."
                        ),
                    }]));
                }
            }
            let row: Row = diesel::update(library::table.find(id))
                .set((
                    library::content_hash.eq(&hash),
                    library::name.eq(file.name),
                    library::pack_id.eq(file.pack),
                    library::link.eq(file.link),
                ))
                .returning(ROW)
                .get_result(conn)
                .await?;
            let row = if unchanged {
                row
            } else {
                diesel::update(library::table.find(id))
                    .set(library::updated_at.eq(now))
                    .returning(ROW)
                    .get_result(conn)
                    .await?
            };
            Ok::<_, Error>((entry(row), unchanged))
        })
        .await?;
    store::drop_unused_texts(&mut conn).await?;
    Ok(replaced)
}

pub async fn packs(web: State<Web>, person: SignedIn) -> Result<Json<Vec<LibraryEntry>>> {
    list(&web, person, "pack").await
}

pub async fn scripts(web: State<Web>, person: SignedIn) -> Result<Json<Vec<LibraryEntry>>> {
    list(&web, person, "script").await
}

/// What a library entry is read as.
type Row = (
    Uuid,
    String,
    Timestamp,
    Option<Timestamp>,
    Option<Uuid>,
    Option<String>,
);

const ROW: (
    library::id,
    library::name,
    library::added_at,
    library::updated_at,
    library::pack_id,
    library::link,
) = (
    library::id,
    library::name,
    library::added_at,
    library::updated_at,
    library::pack_id,
    library::link,
);

fn entry((id, name, added_at, updated_at, pack, link): Row) -> LibraryEntry {
    LibraryEntry {
        id,
        name,
        added_at: added_at.to_string(),
        updated_at: updated_at.map(|at| at.to_string()),
        pack,
        link,
    }
}

/// The newest first.
async fn list(web: &Web, person: SignedIn, kind: &str) -> Result<Json<Vec<LibraryEntry>>> {
    let rows: Vec<Row> = library::table
        .inner_join(content::table)
        .filter(library::owner_id.eq(person.account.id))
        .filter(content::kind.eq(kind))
        .order((library::added_at.desc(), library::id))
        .select(ROW)
        .load(&mut web.db.get().await?)
        .await?;
    Ok(Json(rows.into_iter().map(entry).collect()))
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
    let row: Option<(Row, String)> = library::table
        .inner_join(content::table)
        .filter(library::id.eq(id))
        .filter(library::owner_id.eq(owner))
        .filter(content::kind.eq(kind))
        .select((ROW, content::body))
        .first(conn)
        .await
        .optional()?;
    let (row, text) = row.ok_or(ErrorCode::NotFound)?;
    let entry = entry(row);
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
        link: None,
    };
    let pack = add(&web, owner, file).await?.id;
    let file = File {
        kind: "script",
        text: EXAMPLE_SCRIPT,
        name: &content.script.name,
        pack: Some(pack),
        link: None,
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
        script_name: content.script.name.clone(),
        locations: content.locations.clone(),
    })
}
