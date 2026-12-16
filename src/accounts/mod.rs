//! Sign-in, sessions, profiles and looking after members. See `specs/001-accounts`.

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
mod discord_sign_in;
mod email_links;
pub mod limits;
mod methods;
pub mod origin;
mod profile;
pub mod sessions;
pub mod store;

pub fn routes() -> Router<Web> {
    Router::new()
        .route("/api/auth/email", post(email_links::ask))
        .route("/api/auth/email/confirm", post(email_links::confirm))
        .route("/api/auth/sign-out", post(sessions::sign_out))
        .route("/auth/discord", get(discord_sign_in::start))
        .route("/auth/discord/link", get(discord_sign_in::start_linking))
        .route("/auth/discord/callback", get(discord_sign_in::finish))
        .route(
            "/api/me",
            get(profile::read)
                .patch(profile::update)
                .delete(delete_account::delete),
        )
        .route("/api/me/methods/email", post(email_links::ask_to_add))
        .route("/api/me/methods/{id}", delete(methods::remove))
        .route(
            "/api/me/sessions",
            get(sessions::list).delete(sessions::end_all),
        )
        .route("/api/me/sessions/{id}", delete(sessions::end_one))
        .route("/api/admin/accounts", get(admin::find))
        .route(
            "/api/admin/accounts/{id}",
            get(admin::details).patch(admin::change),
        )
        .route(
            "/api/admin/accounts/{id}/sessions",
            delete(admin::end_sessions),
        )
        .route("/api/admin/overview", get(admin::overview))
        .route(
            "/api/admin/settings",
            get(admin::settings).patch(admin::change_settings),
        )
}

/// Who a page is being drawn for, if they are signed in.
pub async fn visitor(web: &Web, headers: &HeaderMap) -> Result<Option<Me>> {
    let mut conn = web.db.get().await?;
    match sessions::find(&mut conn, headers, &web.config, web.clock.now()).await? {
        Some(person) => Ok(Some(store::me(&mut conn, person.account).await?)),
        None => Ok(None),
    }
}
