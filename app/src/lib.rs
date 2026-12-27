//! LOTS's pages, drawn on the server and then taken over by the browser.

#![recursion_limit = "256"]

use leptos::prelude::*;
use leptos_meta::{HashedStylesheet, Link, MetaTags, Title, provide_meta_context};
use leptos_router::components::{ParentRoute, Route, Router, Routes};
use leptos_router::path;
use lots_types::Me;

mod api;
#[cfg(feature = "hydrate")]
mod board;
mod pages;
mod state;

pub use state::{PageState, VoiceAddress, WaysIn};

/// The whole HTML document.
pub fn shell(options: LeptosOptions) -> impl IntoView {
    #[cfg(feature = "ssr")]
    policy::send();
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                {state::read().trace.map(|trace| view! { <meta name="traceparent" content=trace/> })}
                {state::read().preview.map(preview_tags)}
                <script id=state::ELEMENT type="application/json" inner_html=state::written()></script>
                <AutoReload options=options.clone()/>
                <HashedStylesheet options=options.clone() id="lots"/>
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

/// What chat apps show for a session's link. Their `property` isn't an
/// attribute that `view!` knows.
fn preview_tags(preview: lots_types::sessions::LinkPreview) -> impl IntoView {
    use leptos::attr::custom::custom_attribute;
    use leptos::html::meta;
    let open = |property: &'static str, content: String| {
        meta()
            .add_any_attr(custom_attribute("property", property))
            .content(content)
    };
    (
        open("og:site_name", site_name().to_owned()),
        open("og:title", preview.title),
        open("og:description", preview.description),
        open("og:type", "website".to_owned()),
        meta().name("theme-color").content("#5eead4"),
    )
}

/// What this site calls itself, the same for every page and person.
static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// What this site calls itself.
pub fn site_name() -> &'static str {
    NAME.get().map_or("LOTS", String::as_str)
}

/// A page's title, with the site's name after it.
pub(crate) fn titled(page: &str) -> String {
    format!("{page} · {}", site_name())
}

/// Who is signed in, for every page.
#[derive(Clone, Copy)]
pub(crate) struct Person(pub RwSignal<Option<Me>>);

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    let state = state::read();
    if !state.name.is_empty() {
        let _ = NAME.set(state.name.clone());
    }
    provide_context(Person(RwSignal::new(state.me)));
    provide_context(state.ways);
    view! {
        <Title text=site_name()/>
        <Link rel="icon" href="/favicon.svg" type_="image/svg+xml"/>
        <Router>
            <header class="site">
                <a class="mark" href="/">{site_name()}</a>
                <pages::home::Corner/>
            </header>
            <main>
                <Routes fallback=pages::home::NotFound>
                    <Route path=path!("/") view=pages::home::Front/>
                    <Route path=path!("/sign-in/link") view=pages::open_link::SignInLink/>
                    <Route path=path!("/library") view=pages::library::LibraryPage/>
                    <Route path=path!("/library/packs/:id") view=pages::file::PackPage/>
                    <Route path=path!("/library/scripts/:id") view=pages::file::ScriptPage/>
                    <Route path=path!("/sessions/:code") view=pages::session::SessionPage/>
                    <Route path=path!("/account") view=pages::account::AccountPage/>
                    <Route path=path!("/account/email") view=pages::open_link::AddressLink/>
                    <ParentRoute path=path!("/admin") view=pages::admin::AdminFrame>
                        <Route path=path!("") view=pages::admin::OverviewPage/>
                        <Route path=path!("members") view=pages::admin::MembersPage/>
                        <Route path=path!("members/:id") view=pages::admin::MemberPage/>
                        <Route path=path!("settings") view=pages::admin::SettingsPage/>
                    </ParentRoute>
                    <Route path=path!("/goodbye") view=pages::home::Goodbye/>
                </Routes>
            </main>
            <pages::home::Footer/>
        </Router>
    }
}

#[cfg(feature = "ssr")]
mod policy {
    use axum::http::HeaderValue;
    use axum::http::header::{CONTENT_SECURITY_POLICY, REFERRER_POLICY};
    use leptos::prelude::use_context;

    /// What the server leaves on each request about where sound comes from.
    fn voice() -> Option<String> {
        let parts = use_context::<axum::http::request::Parts>()?;
        parts.extensions.get::<crate::VoiceAddress>()?.0.clone()
    }

    /// Sends what this page may load, and that other sites never hear its
    /// address, which can hold a session's code. Scripts run only with the nonce
    /// Leptos puts on its own.
    pub fn send() {
        let (Some(nonce), Some(response)) = (
            leptos::nonce::use_nonce(),
            use_context::<leptos_axum::ResponseOptions>(),
        ) else {
            return;
        };
        let watching = std::env::var("LEPTOS_WATCH").is_ok();
        if let Ok(value) = HeaderValue::from_str(&text(&nonce, watching, voice().as_deref())) {
            response.insert_header(CONTENT_SECURITY_POLICY, value);
        }
        response.insert_header(REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    }

    /// Scripts and rules packs may name pictures anywhere, over HTTPS.
    /// `cargo leptos watch` reloads pages over a socket on its own port, and
    /// swaps styles in place.
    /// Sound comes over a socket of its own, and asks over HTTP what went wrong
    /// when that doesn't open.
    fn text(nonce: &str, watching: bool, voice: Option<&str>) -> String {
        let (styles, sockets) = if watching {
            (" 'unsafe-inline'", " ws: wss:")
        } else {
            ("", "")
        };
        let voice = voice.map_or_else(String::new, |address| {
            let address = address.trim_end_matches('/');
            format!(" {address} {}", address.replacen("ws", "http", 1))
        });
        format!(
            "default-src 'self'; \
             script-src 'nonce-{nonce}' 'strict-dynamic' 'wasm-unsafe-eval'; \
             style-src 'self'{styles}; connect-src 'self'{voice}{sockets}; img-src 'self' data: https:; \
             object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
        )
    }

    #[cfg(test)]
    mod tests {
        use super::text;

        #[test]
        fn only_the_pages_own_scripts_run() {
            let policy = text("abc", false, None);
            assert!(policy.contains("script-src 'nonce-abc' 'strict-dynamic' 'wasm-unsafe-eval';"));
            assert!(!policy.contains("unsafe-inline"), "{policy}");
            assert!(!policy.contains("ws:"), "{policy}");
        }

        #[test]
        fn pages_reach_the_voice_server_and_no_other() {
            let policy = text("abc", false, Some("wss://voice.example.org/"));
            let reached = "connect-src 'self' wss://voice.example.org https://voice.example.org;";
            assert!(policy.contains(reached), "{policy}");
        }
    }
}
