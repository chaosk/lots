//! Routes and startup.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::extract::{MatchedPath, State};
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{any, get, post};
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

mod report;

/// What every request can reach.
#[derive(Clone)]
pub struct Web {
    pub config: Arc<Config>,
    pub db: Db,
    pub clock: Clock,
    /// `None` when it isn't set up.
    pub mailer: Option<Mailer>,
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
    // A browser that panics may belong to someone who hasn't picked a name yet,
    // so reports skip the check for one.
    let reports = Router::new()
        .route(report::PATH, post(report::client_error))
        .layer(from_fn_with_state(web.clone(), origin::own_site_only));
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(ready))
        .merge(reports)
        .merge(api)
        .with_state(web)
        .merge(pages)
        .layer(http_trace())
}

/// A span for each request, named after its route rather than its path, so
/// that session codes and ids stay out of traces. Health checks and the site's
/// files are left out: they would bury everything else.
#[derive(Clone, Copy)]
struct HttpSpan;

impl<B> tower_http::trace::MakeSpan<B> for HttpSpan {
    fn make_span(&mut self, request: &axum::http::Request<B>) -> tracing::Span {
        if quiet_path(request.uri().path()) {
            return tracing::Span::none();
        }
        let route = request
            .extensions()
            .get::<MatchedPath>()
            .map_or("unmatched", MatchedPath::as_str);
        let name = format!("{} {route}", request.method());
        let span = tracing::info_span!(
            parent: None,
            "http",
            otel.name = name.as_str(),
            otel.kind = "server",
            "http.method" = %request.method(),
            "http.route" = route,
            "http.status_code" = tracing::field::Empty,
            "http.user_agent" = tracing::field::Empty,
            duration_ms = tracing::field::Empty,
        );
        if let Some(agent) = user_agent(request.headers()) {
            span.record("http.user_agent", agent.as_str());
        }
        span
    }
}

#[derive(Clone, Copy)]
struct HttpStatus;

impl<B> tower_http::trace::OnResponse<B> for HttpStatus {
    fn on_response(
        self,
        response: &axum::response::Response<B>,
        latency: std::time::Duration,
        span: &tracing::Span,
    ) {
        span.record("http.status_code", response.status().as_u16());
        span.record("duration_ms", latency.as_secs_f64() * 1000.0);
    }
}

type HttpTrace = tower_http::trace::TraceLayer<
    tower_http::classify::SharedClassifier<tower_http::classify::ServerErrorsAsFailures>,
    HttpSpan,
    (),
    HttpStatus,
    tower_http::trace::DefaultOnBodyChunk,
    tower_http::trace::DefaultOnEos,
    (),
>;

fn http_trace() -> HttpTrace {
    tower_http::trace::TraceLayer::new_for_http()
        .make_span_with(HttpSpan)
        .on_request(())
        .on_response(HttpStatus)
        .on_failure(())
}

fn user_agent(headers: &axum::http::HeaderMap) -> Option<String> {
    let value = headers
        .get(axum::http::header::USER_AGENT)?
        .to_str()
        .ok()?
        .trim();
    (!value.is_empty()).then(|| value.chars().take(256).collect())
}

fn quiet_path(path: &str) -> bool {
    path == "/healthz"
        || path == "/readyz"
        || path.starts_with("/pkg/")
        || path.starts_with("/favicon")
        || path.ends_with(".js")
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
    // Kept to the end, so that what is left gets sent on the way out.
    let _telemetry = crate::observe::init();
    crate::tasks::log_panics();
    let config = Config::from_env()?;
    let clock = Clock::default();
    let web = Web {
        db: store::pool(&config.database_url, None, config.database_connections).await?,
        sessions: Sessions::new(clock.now()),
        clock,
        mailer: config.email.as_ref().map(Mailer::smtp).transpose()?,
        discord: config.discord.clone().map(Discord::new).transpose()?,
        voice: config.voice.clone().map(Voice::new).transpose()?,
        config: Arc::new(config),
    };
    let sessions = web.sessions.clone();
    crate::observe::metrics::watch_sessions(move || sessions.count());
    let db = web.db.clone();
    crate::observe::metrics::watch_pool(move || {
        let status = db.status();
        crate::observe::metrics::Pool {
            busy: status.size.saturating_sub(status.available),
            idle: status.available,
            waiting: status.waiting,
        }
    });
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
