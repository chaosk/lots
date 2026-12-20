//! Routes and startup.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{any, get};
use diesel_async::SimpleAsyncConnection;
use lots_types::ErrorCode;
use tokio::net::TcpListener;

use crate::accounts::{self, devices, origin};
use crate::clock::Clock;
use crate::config::Config;
use crate::discord::Discord;
use crate::email::Mailer;
use crate::error::Error;
use crate::sessions::{self, Sessions};
use crate::store::{self, Db};
use crate::voice::Voice;

/// What every request can reach.
#[derive(Clone)]
pub struct Web {
    pub config: Arc<Config>,
    pub db: Db,
    pub clock: Clock,
    pub mailer: Mailer,
    /// `None` when it isn't set up.
    pub discord: Option<Discord>,
    /// `None` when it isn't set up.
    pub voice: Option<Voice>,
    pub sessions: Sessions,
}

pub fn router(web: Web, pages: Router) -> Router {
    // The layers cover every route under /api, whichever feature adds it. The
    // last one added runs first.
    let api = Router::new()
        .merge(accounts::routes())
        .merge(sessions::routes())
        .route(
            "/api/{*path}",
            any(|| async { Error::from(ErrorCode::NotFound) }),
        )
        .layer(from_fn_with_state(web.clone(), devices::identify))
        .layer(from_fn_with_state(web.clone(), origin::own_site_only));
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(ready))
        .merge(api)
        .with_state(web)
        .merge(pages)
}

async fn ready(State(web): State<Web>) -> (StatusCode, &'static str) {
    let answered = match web.db.get().await {
        Ok(mut conn) => conn.batch_execute("SELECT 1").await.is_ok(),
        Err(_) => false,
    };
    if answered {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "database unavailable")
    }
}

/// Ctrl-C, or the signal Docker and systemd send.
async fn told_to_stop() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

/// Serves until the process is told to stop.
pub async fn run(pages: impl FnOnce(Web) -> Router) -> anyhow::Result<()> {
    // The error would quote the line, which may hold a secret.
    if dotenvy::dotenv().is_err_and(|err| !err.not_found()) {
        anyhow::bail!(".env can't be read: put values with spaces in quotes");
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    crate::tasks::log_panics();
    let config = Config::from_env()?;
    let clock = Clock::default();
    let web = Web {
        db: store::pool(&config.database_url, None, config.database_connections).await?,
        sessions: Sessions::new(clock.now()),
        clock,
        mailer: Mailer::smtp(&config)?,
        discord: config.discord.clone().map(Discord::new).transpose()?,
        voice: config.voice.clone().map(Voice::new).transpose()?,
        config: Arc::new(config),
    };
    let listener = TcpListener::bind(web.config.listen).await?;
    tracing::info!("{} is at {}", web.config.name, web.config.public_url);
    sessions::start(&web, &web.config.database_url, None).await?;
    let cleaning = web.clone();
    crate::tasks::keep_running("the daily cleanup", move || {
        accounts::cleanup::daily(cleaning.clone())
    });
    let app = router(web.clone(), pages(web));
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(told_to_stop())
    .await?;
    Ok(())
}
