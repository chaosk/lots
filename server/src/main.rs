use axum::RequestExt;
use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state, map_response};
use axum::response::{IntoResponse, Response};
use leptos::config::LeptosOptions;
use leptos_axum::{
    LeptosRoutes, generate_route_list, site_pkg_dir_service, site_pkg_dir_service_route_path,
};
use lots::serve::Web;
use lots::{accounts, sessions};
use lots_app::{App, PageState, VoiceAddress, WaysIn, shell};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let options = leptos::config::get_configuration(None)?.leptos_options;
    lots::serve::run(|web| {
        Router::new()
            .leptos_routes(&options, generate_route_list(App), {
                let options = options.clone();
                move || shell(options.clone())
            })
            .fallback(leptos_axum::file_and_error_handler(shell))
            .layer(from_fn_with_state(web, know_the_visitor))
            .merge(app_files(&options))
            .with_state(options)
    })
    .await
}

/// The script, WebAssembly and styles. Browsers ask each time whether they
/// changed, because files from different builds don't work together.
fn app_files(options: &LeptosOptions) -> Router<LeptosOptions> {
    Router::new()
        .route_service(
            &site_pkg_dir_service_route_path(options),
            site_pkg_dir_service(options),
        )
        .layer(map_response(|mut response: Response| async {
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            response
        }))
}

/// Finds out who is asking before the page is drawn, since drawing can't wait
/// for the database.
async fn know_the_visitor(State(web): State<Web>, mut request: Request, next: Next) -> Response {
    let path = request.uri().path();
    if path == "/favicon.svg" {
        return next.run(request).await;
    }
    // What plays sound is the same for everyone, and large.
    if matches!(path, "/voice.js" | "/voice-gate.js") {
        let mut response = next.run(request).await;
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
        return response;
    }
    // Only someone signed out sees the page that says sign-ups are paused.
    let known = match accounts::visitor(&web, request.headers()).await {
        Ok(None) => accounts::sign_ups_paused(&web)
            .await
            .map(|paused| (None, paused)),
        Ok(me) => Ok((me, false)),
        Err(error) => Err(error),
    };
    // Chat apps read a session's page signed out, when its link is posted.
    let preview = match (&known, path.strip_prefix("/sessions/")) {
        (Ok((None, _)), Some(code)) if !code.contains('/') => {
            let code = code.to_owned();
            let caller = request
                .extract_parts_with_state::<accounts::limits::Caller, _>(&web)
                .await
                .unwrap_or_else(|never| match never {});
            sessions::preview(&web, &caller, &code).await.ok().flatten()
        }
        _ => None,
    };
    match known {
        Ok((me, sign_ups_paused)) => {
            request.extensions_mut().insert(PageState {
                me,
                ways: WaysIn {
                    email: web.config.email.is_some(),
                    discord: web.config.discord.is_some(),
                    guests: web.config.guests,
                    sign_ups_paused,
                },
                name: web.config.name.clone(),
                trace: lots::observe::traceparent(),
                preview,
            });
            let voice = web.voice.as_ref().map(|voice| voice.url());
            request.extensions_mut().insert(VoiceAddress(voice));
            let mut response = next.run(request).await;
            // Pages name the person they were drawn for.
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            format!(
                "{} is having trouble. Try again in a moment.",
                web.config.name
            ),
        )
            .into_response(),
    }
}
