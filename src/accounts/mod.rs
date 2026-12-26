//! Sign-in, devices, profiles and looking after members. See
//! `specs/001-accounts`.

use axum::Router;
use axum::http::HeaderMap;
use axum::routing::{delete, get, post};

use crate::error::Result;
use crate::serve::Web;
use lots_types::Me;

mod admin;
pub mod cleanup;
pub mod codes;
mod cookies;
mod delete_account;
pub mod devices;
mod discord_sign_in;
mod email_links;
pub mod guests;
pub mod limits;
mod methods;
pub mod origin;
mod pictures;
mod profile;
pub mod store;

pub fn routes() -> Router<Web> {
    Router::new()
        .route("/api/auth/email", post(email_links::ask))
        .route("/api/auth/email/confirm", post(email_links::confirm))
        .route("/api/auth/email/look", post(email_links::look))
        .route("/api/auth/guest", post(guests::start))
        .route("/api/auth/sign-out", post(devices::sign_out))
        .route("/auth/discord", get(discord_sign_in::start))
        .route("/auth/discord/link", get(discord_sign_in::start_linking))
        .route("/auth/discord/callback", get(discord_sign_in::finish))
        .route(
            "/api/me",
            get(profile::read)
                .patch(profile::update)
                .delete(delete_account::delete),
        )
        .route(
            "/api/me/picture",
            axum::routing::put(pictures::change)
                .delete(pictures::remove)
                .layer(axum::extract::DefaultBodyLimit::max(pictures::LARGEST + 1)),
        )
        .route("/api/people/{id}/picture", get(pictures::show))
        .route("/api/me/methods/email", post(email_links::ask_to_add))
        .route("/api/me/methods/{id}", delete(methods::remove))
        .route(
            "/api/me/devices",
            get(devices::list).delete(devices::end_all),
        )
        .route("/api/me/devices/{id}", delete(devices::end_one))
        .route("/api/admin/accounts", get(admin::find))
        .route(
            "/api/admin/accounts/{id}",
            get(admin::details).patch(admin::change),
        )
        .route("/api/admin/accounts/{id}/devices", delete(admin::sign_out))
        .route("/api/admin/overview", get(admin::overview))
        .route("/api/admin/voice-traffic", get(admin::voice_traffic))
        .route(
            "/api/admin/settings",
            get(admin::settings).patch(admin::change_settings),
        )
}

/// Who a page is being drawn for, if they are signed in.
/// Whether an admin has paused sign-ups, for the page where people sign in.
pub async fn sign_ups_paused(web: &Web) -> Result<bool> {
    use diesel::prelude::*;
    use diesel_async::RunQueryDsl;

    use crate::schema::server_settings;

    let mut conn = web.db.get().await?;
    let open: bool = server_settings::table
        .select(server_settings::sign_ups_open)
        .first(&mut conn)
        .await?;
    Ok(!open)
}

pub async fn visitor(web: &Web, headers: &HeaderMap) -> Result<Option<Me>> {
    let mut conn = web.db.get().await?;
    match devices::find(&mut conn, headers, &web.config, web.clock.now()).await? {
        Some(person) => Ok(Some(store::me(&mut conn, person.account).await?)),
        None => Ok(None),
    }
}
