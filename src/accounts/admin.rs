//! What admins can do: find, block and restore members, choose other admins,
//! and pause sign-ups. They never see how anyone signs in.

use std::num::NonZeroU32;

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use diesel::dsl::{count, count_star, max};
use jiff::{SignedDuration, Timestamp};

use diesel::prelude::*;
use diesel_async::{AsyncConnection, RunQueryDsl};
use lots_types::{
    ErrorCode, MEMBERS_PER_PAGE, Member, MemberDetails, Members, Overview, ServerSettings, Show,
    UpdateMember, VoiceTraffic,
};
use serde::Deserialize;
use uuid::Uuid;

use super::devices::{self, SignedIn};
use super::store;
use crate::error::{Error, Result};
use crate::schema::{accounts, devices as devices_table, server_settings, sign_in_methods};
use crate::serve::Web;
use crate::sessions;
use crate::store::Connection;

/// Proof that an admin is asking.
pub struct Admin;

impl FromRequestParts<Web> for Admin {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, web: &Web) -> Result<Self> {
        if SignedIn::from_request_parts(parts, web)
            .await?
            .account
            .admin
        {
            Ok(Self)
        } else {
            Err(ErrorCode::NotAdmin.into())
        }
    }
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = accounts, check_for_backend(diesel::pg::Pg))]
struct Row {
    id: Uuid,
    display_name: Option<String>,
    status: String,
    admin: bool,
    guest: bool,
    created_at: Timestamp,
}

impl From<Row> for Member {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            display_name: row.display_name,
            blocked: row.status == "blocked",
            admin: row.admin,
            guest: row.guest,
            joined_at: row.created_at.to_string(),
        }
    }
}

#[derive(Deserialize)]
pub struct Find {
    #[serde(default)]
    search: String,
    #[serde(default)]
    show: Show,
    page: Option<NonZeroU32>,
}

/// One page of the members whose name contains the search, or whose ID it is.
pub async fn find(
    _: Admin,
    State(web): State<Web>,
    asked: std::result::Result<Query<Find>, QueryRejection>,
) -> Result<Json<Members>> {
    let Query(asked) = asked.map_err(|_| ErrorCode::InvalidRequest)?;
    let matching = || {
        let mut query = accounts::table.into_boxed();
        let search = asked.search.trim();
        if let Ok(id) = search.parse::<Uuid>() {
            query = query.filter(accounts::id.eq(id));
        } else if !search.is_empty() {
            let plain = search
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            query = query.filter(accounts::display_name.ilike(format!("%{plain}%")));
        }
        match asked.show {
            Show::All => query,
            Show::Admins => query
                .filter(accounts::admin)
                .filter(accounts::status.eq("active")),
            Show::Blocked => query.filter(accounts::status.eq("blocked")),
        }
    };
    let before = i64::from(asked.page.map_or(1, NonZeroU32::get) - 1) * MEMBERS_PER_PAGE;
    let mut conn = web.db.get().await?;
    let total = matching().count().get_result(&mut conn).await?;
    let rows: Vec<Row> = matching()
        .select(Row::as_select())
        .order((accounts::created_at.desc(), accounts::id.desc()))
        .offset(before)
        .limit(MEMBERS_PER_PAGE)
        .load(&mut conn)
        .await?;
    Ok(Json(Members {
        members: rows.into_iter().map(Member::from).collect(),
        total,
    }))
}

/// One member, without saying how they can be reached.
pub async fn details(
    _: Admin,
    State(web): State<Web>,
    Path(id): Path<String>,
) -> Result<Json<MemberDetails>> {
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let mut conn = web.db.get().await?;
    let row: Row = accounts::table
        .find(id)
        .select(Row::as_select())
        .first(&mut conn)
        .await
        .optional()?
        .ok_or(ErrorCode::NotFound)?;
    let kinds: Vec<String> = sign_in_methods::table
        .filter(sign_in_methods::account_id.eq(id))
        .order(sign_in_methods::added_at)
        .select(sign_in_methods::kind)
        .load(&mut conn)
        .await?;
    let (devices, last_seen): (i64, Option<Timestamp>) = devices_table::table
        .inner_join(accounts::table)
        .filter(devices_table::account_id.eq(id))
        .filter(devices::in_use(web.clock.now()))
        .select((count_star(), max(devices_table::last_used_at)))
        .first(&mut conn)
        .await?;
    Ok(Json(MemberDetails {
        methods: kinds.iter().filter_map(|kind| store::kind(kind)).collect(),
        member: row.into(),
        devices,
        last_seen_at: last_seen.map(|at| at.to_string()),
    }))
}

/// Signs a member out everywhere. They can sign in again.
pub async fn sign_out(
    _: Admin,
    State(web): State<Web>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let mut conn = web.db.get().await?;
    let known: bool = diesel::select(diesel::dsl::exists(accounts::table.find(id)))
        .get_result(&mut conn)
        .await?;
    if !known {
        return Err(ErrorCode::NotFound.into());
    }
    devices::end_every(&mut conn, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Nothing when there is no voice server, or it doesn't say. Only for admins, as it
/// would tell players when others talk somewhere, such as at night.
pub async fn voice_traffic(_: Admin, State(web): State<Web>) -> Result<Json<Option<VoiceTraffic>>> {
    let voice = web.voice.as_ref();
    let traffic = match voice {
        Some(voice) => voice.traffic().await,
        None => None,
    };
    Ok(Json(traffic))
}

pub async fn overview(_: Admin, State(web): State<Web>) -> Result<Json<Overview>> {
    let mut conn = web.db.get().await?;
    let week_ago = web.clock.now() - SignedDuration::from_hours(24 * 7);
    let (members, joined_this_week, admins, blocked) = accounts::table
        .select((
            count_star(),
            count(accounts::id).aggregate_filter(accounts::created_at.gt(week_ago)),
            count(accounts::id)
                .aggregate_filter(accounts::admin.and(accounts::status.eq("active"))),
            count(accounts::id).aggregate_filter(accounts::status.eq("blocked")),
        ))
        .first(&mut conn)
        .await?;
    let sign_ups_open = server_settings::table
        .select(server_settings::sign_ups_open)
        .first(&mut conn)
        .await?;
    Ok(Json(Overview {
        members,
        joined_this_week,
        admins,
        blocked,
        sign_ups_open,
    }))
}

pub async fn change(
    _: Admin,
    State(web): State<Web>,
    Path(id): Path<String>,
    body: std::result::Result<Json<UpdateMember>, JsonRejection>,
) -> Result<Json<Member>> {
    let id: Uuid = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    let now = web.clock.now();
    let (row, left) = web
        .db
        .get()
        .await?
        .transaction(async |conn| {
            // Sessions first, in the order in which a running session locks
            // things.
            let left = match asked.blocked {
                Some(true) => sessions::leave_every_session(conn, id, now).await?,
                _ => Vec::new(),
            };
            take_turns(conn).await?;
            let mut row = accounts::table
                .find(id)
                .select(Row::as_select())
                .for_update()
                .first(conn)
                .await
                .optional()?
                .ok_or(ErrorCode::NotFound)?;
            let was_admin = row.admin && row.status == "active";
            if let Some(blocked) = asked.blocked {
                row.status = if blocked { "blocked" } else { "active" }.into();
            }
            row.admin = asked.admin.unwrap_or(row.admin);
            if row.admin && row.guest {
                return Err(Error::Invalid("A guest can't be an admin."));
            }
            diesel::update(accounts::table.find(id))
                .set((
                    accounts::status.eq(&row.status),
                    accounts::admin.eq(row.admin),
                ))
                .execute(conn)
                .await?;
            if asked.blocked == Some(true) {
                devices::end_every(conn, id).await?;
            }
            if was_admin {
                keep_one(conn).await?;
            }
            Ok::<_, Error>((row, left))
        })
        .await?;
    sessions::tell_left(&web, &left).await;
    Ok(Json(row.into()))
}

pub async fn settings(_: Admin, State(web): State<Web>) -> Result<Json<ServerSettings>> {
    let sign_ups_open = server_settings::table
        .select(server_settings::sign_ups_open)
        .first(&mut web.db.get().await?)
        .await?;
    Ok(Json(ServerSettings { sign_ups_open }))
}

pub async fn change_settings(
    _: Admin,
    State(web): State<Web>,
    body: std::result::Result<Json<ServerSettings>, JsonRejection>,
) -> Result<Json<ServerSettings>> {
    let Json(asked) = body.map_err(|_| ErrorCode::InvalidRequest)?;
    diesel::update(server_settings::table)
        .set(server_settings::sign_ups_open.eq(asked.sign_ups_open))
        .execute(&mut web.db.get().await?)
        .await?;
    Ok(Json(asked))
}

/// Changes to who is an admin happen one at a time. Otherwise the last two
/// could remove each other.
pub async fn take_turns(conn: &mut Connection) -> Result<()> {
    store::hold(conn, "admins").await
}

/// Whether whoever is signing in now should become an admin: the server has
/// none. Of several people arriving at once, only one does.
pub async fn is_missing(conn: &mut Connection) -> Result<bool> {
    if exists(conn).await? {
        return Ok(false);
    }
    take_turns(conn).await?;
    Ok(!exists(conn).await?)
}

pub async fn exists(conn: &mut Connection) -> Result<bool> {
    let active = accounts::table
        .filter(accounts::admin)
        .filter(accounts::status.eq("active"));
    Ok(diesel::select(diesel::dsl::exists(active))
        .get_result(conn)
        .await?)
}

/// Refuses a change, already made in this transaction, that leaves no admin.
pub async fn keep_one(conn: &mut Connection) -> Result<()> {
    if exists(conn).await? {
        Ok(())
    } else {
        Err(ErrorCode::LastAdmin.into())
    }
}
