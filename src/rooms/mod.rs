//! Rules packs, scripts, and the rooms that games are played in. See
//! `specs/002-storyteller-board`. The rules themselves are in `core`.

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use lots_core::content::PACK_BYTES;
use lots_core::game::{Game, Phase};
use lots_types::ErrorCode;
use lots_types::rooms::{NewFiles, NewRoom, RoomSummary, clean_room_code, closed};
use uuid::Uuid;

mod library;
mod live;
mod notices;
mod socket;
mod store;
pub mod sweep;

use crate::accounts::limits;
use crate::accounts::sessions::SignedIn;
use crate::error::{Error, Result};
use crate::schema::{accounts, rooms};
use crate::serve::Web;
use crate::store::Connection;

pub use live::Rooms;

/// Rooms go when their storyteller does, so nobody needs many at once.
const MOST_ROOMS: i64 = 3;
/// How many times an hour someone can try to create a room. Trying a code
/// tells whether a room has it, so this stops people from looking for rooms.
const MOST_TRIES: i32 = 20;
/// A file grows when it is written inside JSON: quotes and line breaks take
/// two characters each.
const LARGEST_BODY: usize = 2 * PACK_BYTES + 1024;

pub fn routes() -> Router<Web> {
    Router::new()
        .route("/api/packs", get(library::packs).post(library::add_pack))
        .route(
            "/api/packs/{id}",
            get(library::pack).delete(library::remove_pack),
        )
        .route("/api/packs/{id}/file", get(library::pack_file))
        .route(
            "/api/scripts",
            get(library::scripts).post(library::add_script),
        )
        .route(
            "/api/scripts/{id}",
            get(library::script).delete(library::remove_script),
        )
        .route("/api/scripts/{id}/file", get(library::script_file))
        .layer(DefaultBodyLimit::max(LARGEST_BODY))
        .route("/api/example", post(library::add_example))
        .route("/api/rooms", get(list).post(create))
        .route("/api/rooms/{code}", delete(remove))
        .route("/api/rooms/{code}/content", get(content).put(choose_files))
        .route("/api/rooms/{code}/live", get(socket::open))
}

/// What runs beside the requests. `url` and `schema` are where the database is.
pub async fn start(web: &Web, url: &str, schema: Option<&str>) -> Result<()> {
    sweep::start_countdowns(web).await?;
    let line = notices::connect(url, schema).await?;
    tokio::spawn(notices::listen(
        line,
        web.rooms.clone(),
        url.into(),
        schema.map(str::to_string),
    ));
    tokio::spawn(sweep::forever(web.clone()));
    Ok(())
}

/// Finds one of this person's rooms. Anything else isn't there, and they can't
/// tell why.
async fn own(conn: &mut Connection, person: &SignedIn, code: &str) -> Result<Uuid> {
    let code = clean_room_code(code).map_err(|_| ErrorCode::NotFound)?;
    rooms::table
        .filter(rooms::code.eq(code))
        .filter(rooms::owner_id.eq(person.account.id))
        .select(rooms::id)
        .first(conn)
        .await
        .optional()?
        .ok_or_else(|| ErrorCode::NotFound.into())
}

async fn list(State(web): State<Web>, person: SignedIn) -> Result<Json<Vec<RoomSummary>>> {
    let mut conn = web.db.get().await?;
    Ok(Json(rooms_of(&web, &mut conn, person.account.id).await?))
}

/// The newest first.
async fn rooms_of(web: &Web, conn: &mut Connection, owner: Uuid) -> Result<Vec<RoomSummary>> {
    type Row = (
        String,
        Option<String>,
        String,
        DateTime<Utc>,
        Option<DateTime<Utc>>,
    );
    let rows: Vec<Row> = rooms::table
        .filter(rooms::owner_id.eq(owner))
        .order((rooms::created_at.desc(), rooms::id))
        .select((
            rooms::code,
            rooms::script_name,
            rooms::state,
            rooms::created_at,
            rooms::storyteller_gone_since,
        ))
        .load(conn)
        .await?;
    rows.into_iter()
        .map(|(code, script, state, created_at, gone_since)| {
            let game: Game =
                serde_json::from_str(&state).map_err(|err| Error::Internal(err.to_string()))?;
            let winner = game.reveal.as_ref().map(|reveal| reveal.winner);
            Ok(RoomSummary {
                code,
                script,
                phase: game.phase,
                winner: winner.filter(|_| game.phase == Phase::Ended),
                players: game.seats.into_iter().map(|seat| seat.name).collect(),
                created_at: created_at.to_rfc3339(),
                deleted_at: gone_since.map(|gone| sweep::deleted_at(web, gone).to_rfc3339()),
            })
        })
        .collect()
}

async fn create(
    State(web): State<Web>,
    person: SignedIn,
    body: std::result::Result<Json<NewRoom>, JsonRejection>,
) -> Result<Json<RoomSummary>> {
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let code = clean_room_code(&new.code).map_err(Error::Invalid)?;
    let owner = person.account.id;
    let now = web.clock.now();
    let mut conn = web.db.get().await?;
    limits::hourly(&mut conn, &format!("rooms by {owner}"), MOST_TRIES, now).await?;
    conn.transaction(async |conn| {
        // One at a time for each person, or two could both be the third.
        accounts::table
            .find(owner)
            .select(accounts::id)
            .for_no_key_update()
            .first::<Uuid>(conn)
            .await?;
        let count: i64 = rooms::table
            .filter(rooms::owner_id.eq(owner))
            .count()
            .get_result(conn)
            .await?;
        if count >= MOST_ROOMS {
            return Err(ErrorCode::TooManyRooms.into());
        }
        let files = match store::last_choice(conn, owner).await? {
            None => None,
            Some(files) => match library::to_play_with(conn, owner, files).await {
                Ok(files) => Some(files),
                // This release no longer accepts them, so they can choose again.
                Err(Error::File(_)) => None,
                Err(err) => return Err(err),
            },
        };
        if !store::create(conn, owner, &code, files, now).await? {
            return Err(ErrorCode::CodeTaken.into());
        }
        Ok::<_, Error>(())
    })
    .await?;
    let mut rooms = rooms_of(&web, &mut conn, owner).await?.into_iter();
    let room = rooms.find(|room| room.code == code);
    Ok(Json(room.ok_or(ErrorCode::NotFound)?))
}

/// Everything a board needs to know about its files.
async fn content(
    State(web): State<Web>,
    person: SignedIn,
    Path(code): Path<String>,
) -> Result<Response> {
    let mut conn = web.db.get().await?;
    let id = own(&mut conn, &person, &code).await?;
    let saved = store::load(&mut conn, id)
        .await?
        .ok_or(ErrorCode::NotFound)?;
    let private = [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))];
    Ok((private, Json(&*saved.content)).into_response())
}

/// Chooses a room's files. Its address and its people stay, and the rest of the
/// game goes.
async fn choose_files(
    State(web): State<Web>,
    person: SignedIn,
    Path(code): Path<String>,
    body: std::result::Result<Json<NewFiles>, JsonRejection>,
) -> Result<StatusCode> {
    let mut conn = web.db.get().await?;
    let id = own(&mut conn, &person, &code).await?;
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let owner = person.account.id;
    let files = library::to_play_with(&mut conn, owner, asked.files).await?;
    loop {
        let saved = store::load(&mut conn, id)
            .await?
            .ok_or(ErrorCode::NotFound)?;
        if saved.game.has_begun() && !asked.confirmed {
            return Err(ErrorCode::ConfirmFirst.into());
        }
        let game = saved.game.start_over();
        // Someone may be changing the circle at this moment.
        if store::replace(&mut conn, id, saved.version, &files, &game).await? {
            break;
        }
    }
    web.rooms.stop(id, closed::RECONNECT);
    store::remember_choice(&mut conn, owner, asked.files).await?;
    store::drop_unused_texts(&mut conn).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(
    State(web): State<Web>,
    person: SignedIn,
    Path(code): Path<String>,
) -> Result<StatusCode> {
    let mut conn = web.db.get().await?;
    let id = own(&mut conn, &person, &code).await?;
    diesel::delete(rooms::table.find(id))
        .execute(&mut conn)
        .await?;
    web.rooms.stop(id, closed::GONE);
    store::drop_unused_texts(&mut conn).await?;
    Ok(StatusCode::NO_CONTENT)
}
