//! Rules packs, scripts, and the sessions that games are played in. See
//! `specs/002-storyteller-board`. The rules themselves are in `core`.

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use jiff::Timestamp;
use lots_core::content::PACK_BYTES;
use lots_core::game::Phase;
use lots_core::part::Part;
use lots_types::ErrorCode;
use lots_types::sessions::{
    Entered, NewFiles, NewSession, SessionSummary, clean_session_code, closed,
};
use uuid::Uuid;

mod chat;
mod formats;
mod library;
mod links;
mod live;
mod notices;
mod preview;
mod settings;
mod socket;
mod store;
pub mod sweep;
mod voices;

use crate::accounts::devices::SignedIn;
use crate::accounts::limits;
use crate::error::{Error, Result};
use crate::schema::{accounts, session_members, sessions};
use crate::serve::Web;
use crate::store::Connection;
use notices::{Nudge, nudge};

pub use live::Sessions;
pub use preview::preview;

/// Sessions go when their storyteller does, so nobody needs many at once.
const MOST_SESSIONS: i64 = 3;
/// How often choosing files tries again while others change the session.
const CHOOSING_TRIES: u32 = 10;
/// How many times an hour someone can try to create a session. Trying a code
/// tells whether a session has it, so this stops people from looking for
/// sessions.
const MOST_TRIES: i32 = 20;
/// How many times an hour someone can try to enter sessions they aren't in.
const MOST_ENTRIES: i32 = 30;
/// A file grows when it is written inside JSON: quotes and line breaks take
/// two characters each.
const LARGEST_BODY: usize = 2 * PACK_BYTES + 1024;

pub fn routes() -> Router<Web> {
    Router::new()
        .route("/api/packs", get(library::packs).post(library::add_pack))
        .route(
            "/api/packs/{id}",
            get(library::pack)
                .put(library::replace_pack)
                .delete(library::remove_pack),
        )
        .route("/api/packs/{id}/file", get(library::pack_file))
        .route("/api/packs/{id}/public", put(library::pack_publicity))
        .route(
            "/api/scripts",
            get(library::scripts).post(library::add_script),
        )
        .route(
            "/api/scripts/{id}",
            get(library::script)
                .put(library::replace_script)
                .delete(library::remove_script),
        )
        .route("/api/scripts/{id}/file", get(library::script_file))
        .route("/api/scripts/{id}/public", put(library::script_publicity))
        .layer(DefaultBodyLimit::max(LARGEST_BODY))
        .route("/api/example", post(library::add_example))
        .route(
            "/api/me/vote-settings",
            get(settings::show).patch(settings::change),
        )
        .route(
            "/api/me/preferences",
            get(settings::preferences).patch(settings::change_preferences),
        )
        .route("/api/sessions", get(list).post(create))
        // `session` is a code here, and everywhere else an ID, which stays the
        // same when the code changes.
        .route("/api/sessions/{session}/enter", post(enter))
        .route("/api/sessions/{session}", delete(remove).patch(change_code))
        .route(
            "/api/sessions/{session}/content",
            get(content).put(choose_files),
        )
        .route("/api/sessions/{session}/messages", get(earlier_messages))
        .route("/api/sessions/{session}/here", get(here))
        .route("/api/sessions/{session}/live", get(socket::open))
}

/// What runs beside the requests. `url` and `schema` are where the database is.
pub async fn start(web: &Web, url: &str, schema: Option<&str>) -> Result<()> {
    sweep::start_countdowns(web).await?;
    let line = notices::connect(url, schema).await?;
    tokio::spawn(notices::listen(
        line,
        web.sessions.clone(),
        url.into(),
        schema.map(str::to_string),
    ));
    let sweeping = web.clone();
    crate::tasks::keep_running("the sweep of old sessions", move || {
        sweep::forever(sweeping.clone())
    });
    Ok(())
}

/// Finds a session this person is in, and what they are there. Anything else
/// isn't there, and they can't tell why.
async fn find(conn: &mut Connection, person: &SignedIn, session: &str) -> Result<(Uuid, String)> {
    let id: Uuid = session.parse().map_err(|_| ErrorCode::NotFound)?;
    session_members::table
        .find((id, person.account.id))
        .select((session_members::session_id, session_members::part))
        .first(conn)
        .await
        .optional()?
        .ok_or_else(|| ErrorCode::NotFound.into())
}

/// The same, if they are a storyteller in it.
async fn run_by(conn: &mut Connection, person: &SignedIn, session: &str) -> Result<Uuid> {
    match find(conn, person, session).await? {
        (id, part) if part == "storyteller" => Ok(id),
        _ => Err(ErrorCode::NotFound.into()),
    }
}

/// Opens a session by its code. Newcomers watch first.
async fn enter(
    State(web): State<Web>,
    person: SignedIn,
    Path(code): Path<String>,
) -> Result<Json<Entered>> {
    let me = person.account.id;
    let code = clean_session_code(&code);
    let mut conn = web.db.get().await?;
    let found: Option<(Uuid, bool, bool)> = match code {
        Err(_) => None,
        Ok(code) => {
            let member = session_members::table
                .filter(session_members::session_id.eq(sessions::id))
                .filter(session_members::account_id.eq(me));
            sessions::table
                .filter(sessions::code.eq(code))
                .select((
                    sessions::id,
                    diesel::dsl::exists(member),
                    sessions::in_person,
                ))
                .first(&mut conn)
                .await
                .optional()?
        }
    };
    if let Some((id, true, _)) = found {
        return Ok(Json(Entered { id }));
    }
    // Only its storyteller uses a game at a table, so to others it isn't there.
    let found = found.filter(|(_, _, in_person)| !in_person);
    limits::hourly(
        &mut conn,
        &format!("entering by {me}"),
        MOST_ENTRIES,
        web.clock.now(),
    )
    .await?;
    drop(conn);
    let (id, _, _) = found.ok_or(ErrorCode::NotFound)?;
    web.sessions.enter(&web, id, me).await?;
    Ok(Json(Entered { id }))
}

async fn list(State(web): State<Web>, person: SignedIn) -> Result<Json<Vec<SessionSummary>>> {
    let mut conn = web.db.get().await?;
    Ok(Json(sessions_of(&web, &mut conn, person.account.id).await?))
}

/// The sessions someone is in, the newest first.
async fn sessions_of(web: &Web, conn: &mut Connection, me: Uuid) -> Result<Vec<SessionSummary>> {
    type Row = (
        Uuid,
        String,
        Option<String>,
        i32,
        String,
        Option<Vec<u8>>,
        Timestamp,
        Option<Timestamp>,
        bool,
    );
    let theirs = session_members::table
        .filter(session_members::account_id.eq(me))
        .select(session_members::session_id);
    let rows: Vec<Row> = sessions::table
        .filter(sessions::id.eq_any(theirs))
        .order((sessions::created_at.desc(), sessions::id))
        .select((
            sessions::id,
            sessions::code,
            sessions::script_name,
            sessions::format_version,
            sessions::state,
            sessions::pack_hash,
            sessions::created_at,
            sessions::storyteller_gone_since,
            sessions::in_person,
        ))
        .load(conn)
        .await?;
    let mut summaries = Vec::with_capacity(rows.len());
    for (id, code, script, format, state, pack, created_at, gone_since, in_person) in rows {
        // Without the night messages and the votes, which a list doesn't need.
        let session = store::read(id, format, &state, "[]", "{}")?;
        let game = &session.game;
        let reveal = game.reveal.as_ref();
        let winner = reveal.filter(|_| game.phase == Phase::Ended);
        let winner = match winner {
            Some(reveal) => {
                let sides = store::sides(conn, pack.as_deref()).await?;
                Some(sides.name(reveal.winner).to_string())
            }
            None => None,
        };
        summaries.push(SessionSummary {
            id,
            code,
            script,
            phase: game.phase,
            winner,
            players: game.seats.iter().map(|seat| seat.name.clone()).collect(),
            part: session.part_of(me).unwrap_or(Part::Spectator),
            owner: session.owner == me,
            created_at: created_at.to_string(),
            deleted_at: gone_since.map(|gone| sweep::deleted_at(web, gone).to_string()),
            in_person,
        });
    }
    Ok(summaries)
}

/// Gives a session another code, after which the old one opens nothing.
async fn change_code(
    State(web): State<Web>,
    person: SignedIn,
    Path(session): Path<String>,
    body: std::result::Result<Json<NewSession>, JsonRejection>,
) -> Result<StatusCode> {
    let mut conn = web.db.get().await?;
    let id = run_by(&mut conn, &person, &session).await?;
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let code = clean_session_code(&new.code).map_err(Error::Invalid)?;
    let key = format!("sessions by {}", person.account.id);
    limits::hourly(&mut conn, &key, MOST_TRIES, web.clock.now()).await?;
    let changed = diesel::update(sessions::table.find(id))
        .set(sessions::code.eq(code))
        .execute(&mut conn)
        .await;
    match changed {
        Err(diesel::result::Error::DatabaseError(
            diesel::result::DatabaseErrorKind::UniqueViolation,
            _,
        )) => return Err(ErrorCode::CodeTaken.into()),
        done => done?,
    };
    nudge(&web, id, Nudge::Look).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn create(
    State(web): State<Web>,
    person: SignedIn,
    body: std::result::Result<Json<NewSession>, JsonRejection>,
) -> Result<Json<SessionSummary>> {
    let Json(new) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let code = clean_session_code(&new.code).map_err(Error::Invalid)?;
    let owner = person.account.id;
    let now = web.clock.now();
    let mut conn = web.db.get().await?;
    limits::hourly(&mut conn, &format!("sessions by {owner}"), MOST_TRIES, now).await?;
    conn.transaction(async |conn| {
        // One at a time for each person, or two could both be the third.
        accounts::table
            .find(owner)
            .select(accounts::id)
            .for_no_key_update()
            .first::<Uuid>(conn)
            .await?;
        let count: i64 = sessions::table
            .filter(sessions::owner_id.eq(owner))
            .count()
            .get_result(conn)
            .await?;
        if count >= MOST_SESSIONS {
            return Err(ErrorCode::TooManySessions.into());
        }
        let files = match store::last_choice(conn, owner).await? {
            None => None,
            Some(files) => match library::to_play_with(conn, owner, files).await {
                Ok(files) => Some(files),
                // This release no longer accepts them, or a public one is private
                // again, so they can choose again.
                Err(Error::File(_) | Error::Code(ErrorCode::NotFound)) => None,
                Err(err) => return Err(err),
            },
        };
        if !store::create(conn, owner, &code, files, new.in_person, now).await? {
            return Err(ErrorCode::CodeTaken.into());
        }
        Ok::<_, Error>(())
    })
    .await?;
    let mut sessions = sessions_of(&web, &mut conn, owner).await?.into_iter();
    let session = sessions.find(|session| session.code == code);
    Ok(Json(session.ok_or(ErrorCode::NotFound)?))
}

/// Everything a board needs to know about its files.
async fn content(
    State(web): State<Web>,
    person: SignedIn,
    Path(session): Path<String>,
) -> Result<Response> {
    let mut conn = web.db.get().await?;
    let (id, _) = find(&mut conn, &person, &session).await?;
    let content = store::files_of(&mut conn, id)
        .await?
        .ok_or(ErrorCode::NotFound)?;
    let private = [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))];
    Ok((private, Json(&*content)).into_response())
}

/// Whether a session is still there for this person. A board that lost its
/// connection asks, until it can connect again.
async fn here(
    State(web): State<Web>,
    person: SignedIn,
    Path(session): Path<String>,
) -> Result<StatusCode> {
    let mut conn = web.db.get().await?;
    find(&mut conn, &person, &session).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Night messages from before the newest night with any. Views leave them out, so
/// that they stay small.
async fn earlier_messages(
    State(web): State<Web>,
    person: SignedIn,
    Path(session): Path<String>,
) -> Result<Response> {
    let mut conn = web.db.get().await?;
    let (id, _) = find(&mut conn, &person, &session).await?;
    let saved = store::load(&mut conn, id)
        .await?
        .ok_or(ErrorCode::NotFound)?;
    let messages = saved.session.earlier_messages(person.account.id);
    let messages = messages.ok_or(ErrorCode::NotFound)?;
    let private = [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))];
    Ok((private, Json(messages)).into_response())
}

/// Chooses a session's files. Its address and its people stay, and the rest of
/// the game goes.
async fn choose_files(
    State(web): State<Web>,
    person: SignedIn,
    Path(session): Path<String>,
    body: std::result::Result<Json<NewFiles>, JsonRejection>,
) -> Result<StatusCode> {
    let mut conn = web.db.get().await?;
    let id = run_by(&mut conn, &person, &session).await?;
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let owner = person.account.id;
    let files = library::to_play_with(&mut conn, owner, asked.files).await?;
    let mut tries = 0;
    loop {
        let saved = store::load(&mut conn, id)
            .await?
            .ok_or(ErrorCode::NotFound)?;
        if saved.session.game.has_anything() && !asked.confirmed {
            return Err(ErrorCode::ConfirmFirst.into());
        }
        let mut session = saved.session.start_over();
        session.use_locations(&files.locations);
        // Someone may be changing the circle at this moment.
        if store::replace(&mut conn, id, saved.version, &files, &mut session).await? {
            break;
        }
        tries += 1;
        if tries == CHOOSING_TRIES {
            return Err(Error::Internal(format!("session {id} kept changing")));
        }
    }
    nudge(&web, id, Nudge::Stop(closed::RECONNECT)).await;
    store::remember_choice(&mut conn, owner, asked.files).await?;
    store::drop_unused_texts(&mut conn).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes a session. Only its owner can.
async fn remove(
    State(web): State<Web>,
    person: SignedIn,
    Path(session): Path<String>,
) -> Result<StatusCode> {
    let mut conn = web.db.get().await?;
    let (id, _) = find(&mut conn, &person, &session).await?;
    let owned = sessions::table
        .find(id)
        .filter(sessions::owner_id.eq(person.account.id));
    let removed = diesel::delete(owned).execute(&mut conn).await?;
    if removed == 0 {
        return Err(ErrorCode::NotFound.into());
    }
    nudge(&web, id, Nudge::Stop(closed::GONE)).await;
    store::drop_unused_texts(&mut conn).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Takes someone out of their sessions, inside the transaction that blocks or
/// deletes their account. [`tell_left`] comes after it.
pub async fn leave_every_session(
    conn: &mut Connection,
    account: Uuid,
    now: Timestamp,
) -> Result<Vec<Uuid>> {
    store::leave_every_session(conn, account, now).await
}

/// Makes these sessions read again who is in them.
pub async fn tell_left(web: &Web, sessions: &[Uuid]) {
    for session in sessions {
        nudge(web, *session, Nudge::Look).await;
    }
}
