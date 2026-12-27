//! Each member's rules packs and scripts, and those an admin made public. Other
//! people's private ones answer like ones that don't exist.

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
use lots_types::sessions::{
    FileDetails, Files, Imported, LibraryEntry, LibraryOrder, NewPack, NewScript, Publicity,
};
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

/// A script, read with one of this person's packs or a public one.
async fn read_script(web: &Web, owner: Uuid, pack: Uuid, text: &str) -> Result<Content> {
    let pack = {
        let mut conn = web.db.get().await?;
        let hash = readable(&mut conn, owner, pack, "pack").await?;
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
            Ok::<_, Error>(entry(owner, row))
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
            Ok::<_, Error>((entry(owner, row), unchanged))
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
    bool,
    Uuid,
);

const ROW: (
    library::id,
    library::name,
    library::added_at,
    library::updated_at,
    library::pack_id,
    library::link,
    library::public,
    library::owner_id,
) = (
    library::id,
    library::name,
    library::added_at,
    library::updated_at,
    library::pack_id,
    library::link,
    library::public,
    library::owner_id,
);

/// A file as `viewer` sees it, which never says who else owns it.
fn entry(viewer: Uuid, row: Row) -> LibraryEntry {
    let (id, name, added_at, updated_at, pack, link, public, owner) = row;
    LibraryEntry {
        id,
        name,
        added_at: added_at.to_string(),
        updated_at: updated_at.map(|at| at.to_string()),
        pack,
        link,
        public,
        theirs: owner != viewer,
    }
}

/// This person's files in their order, then the public ones of others in theirs.
/// Files never moved are first, newest first.
async fn list(web: &Web, person: SignedIn, kind: &str) -> Result<Json<Vec<LibraryEntry>>> {
    let viewer = person.account.id;
    let rows: Vec<Row> = library::table
        .inner_join(content::table)
        .filter(library::owner_id.eq(viewer).or(library::public))
        .filter(content::kind.eq(kind))
        .order((
            library::owner_id.ne(viewer),
            library::owner_id,
            library::position,
            library::added_at.desc(),
            library::id,
        ))
        .select(ROW)
        .load(&mut web.db.get().await?)
        .await?;
    let entries = rows.into_iter().map(|row| entry(viewer, row));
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
    let viewer = person.account.id;
    let (mut entry, text) = open(&mut conn, viewer, id, kind).await?;
    // A public pack that is private again is gone, for those who don't own it.
    let pack = match entry.pack {
        Some(pack) if kind == "script" => maybe_readable(&mut conn, viewer, pack, "pack").await?,
        _ => None,
    };
    if pack.is_none() {
        entry.pack = None;
    }
    let read = if kind == "pack" {
        Some(Pack::read(&text).map(|pack| pack.contents()))
    } else if let Some(hash) = pack {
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

/// One of this person's files, or a public one, with its text.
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
        .filter(library::owner_id.eq(owner).or(library::public))
        .filter(content::kind.eq(kind))
        .select((ROW, content::body))
        .first(conn)
        .await
        .optional()?;
    let (row, text) = row.ok_or(ErrorCode::NotFound)?;
    let entry = entry(owner, row);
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
    conn.transaction(async |conn| {
        // No public script is left without its pack.
        private_scripts_of(conn, id).await?;
        diesel::delete(library::table.find(id))
            .execute(conn)
            .await?;
        Ok::<_, Error>(())
    })
    .await?;
    store::drop_unused_texts(&mut conn).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Which text one of this person's files, or a public one, has.
async fn readable(conn: &mut Connection, viewer: Uuid, id: Uuid, kind: &str) -> Result<Vec<u8>> {
    maybe_readable(conn, viewer, id, kind)
        .await?
        .ok_or_else(|| ErrorCode::NotFound.into())
}

async fn maybe_readable(
    conn: &mut Connection,
    viewer: Uuid,
    id: Uuid,
    kind: &str,
) -> Result<Option<Vec<u8>>> {
    Ok(library::table
        .inner_join(content::table)
        .filter(library::id.eq(id))
        .filter(library::owner_id.eq(viewer).or(library::public))
        .filter(content::kind.eq(kind))
        .select(library::content_hash)
        .first(conn)
        .await
        .optional()?)
}

/// Which text one of this person's own files has.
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

/// Two files this person may play with, if a game can be played with them.
pub async fn to_play_with(conn: &mut Connection, owner: Uuid, files: Files) -> Result<Played> {
    let pack = readable(conn, owner, files.pack, "pack").await?;
    let script = readable(conn, owner, files.script, "script").await?;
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

pub async fn pack_publicity(
    State(web): State<Web>,
    person: SignedIn,
    id: Path<String>,
    body: Body<Publicity>,
) -> Result<Json<LibraryEntry>> {
    publicity(&web, person, &id, "pack", body).await
}

pub async fn script_publicity(
    State(web): State<Web>,
    person: SignedIn,
    id: Path<String>,
    body: Body<Publicity>,
) -> Result<Json<LibraryEntry>> {
    publicity(&web, person, &id, "script", body).await
}

/// An admin makes one of their files public, with a script's pack, or any public
/// file private, with the public scripts read with a pack.
async fn publicity(
    web: &Web,
    person: SignedIn,
    id: &str,
    kind: &str,
    body: Body<Publicity>,
) -> Result<Json<LibraryEntry>> {
    let Json(Publicity { public }) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let viewer = person.account.id;
    let mut conn = web.db.get().await?;
    let entry = conn
        .transaction(async |conn| {
            let (mut entry, _) = open(conn, viewer, &id.to_string(), kind).await?;
            if !person.account.admin {
                return Err(ErrorCode::NotAdmin.into());
            }
            if public && entry.theirs {
                // Someone else's is public already, and stays theirs.
                return Ok(entry);
            }
            if public && kind == "script" {
                let pack = match entry.pack {
                    Some(pack) => maybe_owned_or_public(conn, viewer, pack).await?,
                    None => None,
                };
                let Some((pack, owned)) = pack else {
                    return Err(Error::Invalid(
                        "Its rules pack is gone, so nobody could play with it.",
                    ));
                };
                if owned {
                    diesel::update(library::table.find(pack))
                        .set(library::public.eq(true))
                        .execute(conn)
                        .await?;
                }
            }
            if !public {
                private_scripts_of(conn, id).await?;
            }
            diesel::update(library::table.find(id))
                .set(library::public.eq(public))
                .execute(conn)
                .await?;
            // Someone else's that is private again isn't theirs to open any more,
            // so it is answered as it is now.
            entry.public = public;
            Ok::<_, Error>(entry)
        })
        .await?;
    Ok(Json(entry))
}

/// A pack this person may read a script with, and whether it is their own.
async fn maybe_owned_or_public(
    conn: &mut Connection,
    viewer: Uuid,
    pack: Uuid,
) -> Result<Option<(Uuid, bool)>> {
    let owner: Option<Uuid> = library::table
        .filter(library::id.eq(pack))
        .filter(library::owner_id.eq(viewer).or(library::public))
        .select(library::owner_id)
        .first(conn)
        .await
        .optional()?;
    Ok(owner.map(|owner| (pack, owner == viewer)))
}

/// Takes the public scripts read with a pack out of the public list.
async fn private_scripts_of(conn: &mut Connection, pack: Uuid) -> Result<()> {
    diesel::update(
        library::table
            .filter(library::pack_id.eq(pack))
            .filter(library::public),
    )
    .set(library::public.eq(false))
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn order_packs(
    State(web): State<Web>,
    person: SignedIn,
    body: Body<LibraryOrder>,
) -> Result<StatusCode> {
    order(&web, person, "pack", body).await
}

pub async fn order_scripts(
    State(web): State<Web>,
    person: SignedIn,
    body: Body<LibraryOrder>,
) -> Result<StatusCode> {
    order(&web, person, "script", body).await
}

/// Puts someone's own files of one kind in this order. Ids that aren't theirs are
/// passed over, and their files that aren't listed, such as one added on another
/// page in the meantime, come first.
async fn order(
    web: &Web,
    person: SignedIn,
    kind: &str,
    body: Body<LibraryOrder>,
) -> Result<StatusCode> {
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let owner = person.account.id;
    let mut conn = web.db.get().await?;
    conn.transaction(async |conn| {
        let theirs: Vec<Uuid> = library::table
            .inner_join(content::table)
            .filter(library::owner_id.eq(owner))
            .filter(content::kind.eq(kind))
            .select(library::id)
            .for_update()
            .load(conn)
            .await?;
        let listed: Vec<Uuid> = asked
            .ids
            .iter()
            .copied()
            .filter(|id| theirs.contains(id))
            .collect();
        let unlisted = theirs.iter().filter(|id| !listed.contains(id));
        diesel::update(library::table.filter(library::id.eq_any(unlisted)))
            .set(library::position.eq(0))
            .execute(conn)
            .await?;
        for (at, id) in listed.iter().enumerate() {
            let position = i32::try_from(at + 1).unwrap_or(i32::MAX);
            diesel::update(library::table.find(id))
                .set(library::position.eq(position))
                .execute(conn)
                .await?;
        }
        Ok::<_, Error>(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
