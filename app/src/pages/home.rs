use leptos::html::Input;
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_navigate;
use lots_types::ErrorCode;
use lots_types::sessions::game::Phase;
use lots_types::sessions::part::Part;
use lots_types::sessions::{SessionSummary, clean_session_code};

use super::{ForMembers, Task, Trouble, typed};
use crate::{Person, api};

/// The front page: signing in, choosing a name, or home.
#[component]
pub fn Front() -> impl IntoView {
    view! {
        <ForMembers>
            <Home/>
        </ForMembers>
    }
}

#[component]
fn Home() -> impl IntoView {
    let task = Task::new();
    let sessions = RwSignal::new(None::<Vec<SessionSummary>>);
    let refresh = RwSignal::new(0);
    Effect::new(move |_| {
        refresh.track();
        task.run_latest(api::sessions(), move |list| sessions.set(Some(list)));
    });
    let none = move || sessions.with(|sessions| sessions.as_ref().is_some_and(Vec::is_empty));
    view! {
        <Title text=crate::titled("Home")/>
        <div class="wide">
            <header class="head">
                <h1>"Hello, " {own_name}</h1>
            </header>
            <div class="halves">
                <CreateSession/>
                <EnterSession/>
            </div>
            <section class="card">
                <h2>"Your sessions"</h2>
                <Show when=none>
                    <p>"You have no sessions at the moment."</p>
                </Show>
                <ul class="rows">
                    <For
                        each=move || sessions.get().unwrap_or_default()
                        key=|session| (session.code.clone(), session.deleted_at.clone())
                        let(session)
                    >
                        <SessionRow session refresh/>
                    </For>
                </ul>
                <p class="note">
                    "A session is deleted 15 minutes after its storyteller leaves. \
                     Your rules packs and scripts stay in your library."
                </p>
                <Trouble task/>
            </section>
        </div>
    }
}

/// One press is enough. The code is there already, for whoever doesn't want to
/// think of one.
#[component]
fn CreateSession() -> impl IntoView {
    let task = Task::new();
    let field = NodeRef::<Input>::new();
    let offered = StoredValue::new(String::new());
    Effect::new(move |_| {
        if let Some(field) = field.get()
            && field.value().is_empty()
        {
            offered.set_value(api::random_session_code());
            field.set_value(&offered.get_value());
        }
    });
    let navigate = use_navigate();
    let create = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let mut code = typed(field);
        let their_own = code != offered.get_value();
        let request = async move {
            loop {
                match api::create_session(code).await {
                    // Nobody chose this one, so another will do.
                    Err(problem) if problem.code == ErrorCode::CodeTaken && !their_own => {
                        code = api::random_session_code();
                    }
                    answer => return answer,
                }
            }
        };
        let navigate = navigate.clone();
        task.run(request, move |session| {
            navigate(&format!("/sessions/{}", session.code), Default::default());
        });
    };
    view! {
        <section class="card">
            <h2>"Create a session"</h2>
            <form class="create" on:submit=create>
                <label for="code">"Session code"</label>
                <input
                    id="code"
                    node_ref=field
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    required
                    aria-describedby="code-help"
                />
                <button type="submit" disabled=move || task.waits()>"Create session"</button>
            </form>
            <Trouble task/>
            <p class="note" id="code-help">
                "4 to 40 letters, digits and hyphens."
            </p>
        </section>
    }
}

/// For whoever got a code rather than a link.
#[component]
fn EnterSession() -> impl IntoView {
    let task = Task::new();
    let field = NodeRef::<Input>::new();
    let navigate = use_navigate();
    let enter = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        match clean_session_code(&typed(field)) {
            // The session says whether there is one.
            Ok(code) => navigate(&format!("/sessions/{code}"), Default::default()),
            Err(problem) => task.refuse(problem),
        }
    };
    view! {
        <section class="card">
            <h2>"Enter a session"</h2>
            <form class="create" on:submit=enter>
                <label for="enter-code">"Code from the storyteller"</label>
                <input
                    id="enter-code"
                    node_ref=field
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    required
                />
                <button type="submit" disabled=move || task.waits()>"Enter"</button>
            </form>
            <Trouble task/>
        </section>
    }
}

#[component]
fn SessionRow(session: SessionSummary, refresh: RwSignal<u32>) -> impl IntoView {
    let task = Task::new();
    let asking = RwSignal::new(false);
    let code = StoredValue::new(session.code.clone());
    let id = session.id;
    let remove = move |_| {
        task.run(api::delete_session(id), move |()| {
            refresh.update(|count| *count += 1)
        })
    };
    let state = match (session.phase, session.winner) {
        (Phase::Setup, _) => "Being set up".into(),
        (Phase::Night { number }, _) => format!("Night {number}"),
        (Phase::Day { number }, _) => format!("Day {number}"),
        (Phase::Ended, Some(side)) => format!("Ended, {side} won"),
        (Phase::Ended, None) => "Ended".into(),
    };
    let players = match session.players.len() {
        0 => "nobody seated".into(),
        1 => "1 player".into(),
        count => format!("{count} players"),
    };
    let part = match session.part {
        Part::Storyteller => "",
        Part::Player { .. } => "You have a seat · ",
        Part::Spectator => "You watch · ",
    };
    let owner = session.owner;
    let script = session.script.unwrap_or_else(|| "No script yet".into());
    let until = session.deleted_at.map_or_else(
        || "Open now".into(),
        |at| format!("Kept until {}", api::time_of_day(&at)),
    );
    view! {
        <li>
            <span>
                <strong class="code">{session.code}</strong>
                <span class="note">{format!("{part}{script} · {state} · {players}")}</span>
                <span class="note">{until}</span>
            </span>
            <Show
                when=move || asking.get()
                fallback=move || {
                    let code = code.get_value();
                    view! {
                        <span class="actions">
                            <a
                                class="button"
                                href=format!("/sessions/{code}")
                                aria-label=format!("Reopen {code}")
                            >
                                "Reopen"
                            </a>
                            {owner
                                .then(|| {
                                    view! {
                                        <button
                                            type="button"
                                            class="danger"
                                            aria-label=format!("Delete {code}")
                                            on:click=move |_| asking.set(true)
                                        >
                                            "Delete"
                                        </button>
                                    }
                                })}
                        </span>
                    }
                }
            >
                <span class="actions">
                    <button
                        type="button"
                        class="danger"
                        disabled=move || task.waits()
                        on:click=remove
                    >
                        "Delete for good"
                    </button>
                    <button type="button" class="quiet" on:click=move |_| asking.set(false)>
                        "Keep it"
                    </button>
                </span>
            </Show>
            <Trouble task/>
        </li>
    }
}

fn own_name() -> Option<String> {
    let Person(person) = expect_context();
    person.with(|me| me.as_ref().and_then(|me| me.display_name.clone()))
}

/// The signed-in corner of the header.
#[component]
pub fn Corner() -> impl IntoView {
    let Person(person) = expect_context();
    let task = Task::new();
    let sign_out = move |_| task.run(api::sign_out(), |()| api::load("/"));
    let named = move || person.with(|me| me.as_ref().is_some_and(|me| me.display_name.is_some()));
    let guest = move || person.with(|me| me.as_ref().is_some_and(|me| me.guest));
    let admin = move || named() && person.with(|me| me.as_ref().is_some_and(|me| me.admin));
    view! {
        <Show when=move || person.with(Option::is_some)>
            <nav class="corner" aria-label="Account">
                <Show when=admin>
                    <a href="/admin">"Admin"</a>
                </Show>
                <Show when=named>
                    <a href="/library">"Library"</a>
                    <a class="name" href="/account" title="Your account">
                        {own_name}
                    </a>
                </Show>
                // A guest is deleted then, which their own page explains first.
                <Show
                    when=guest
                    fallback=move || {
                        view! {
                            <button class="quiet" disabled=move || task.waits() on:click=sign_out>
                                "Sign out"
                            </button>
                        }
                    }
                >
                    <a class="button quiet" href="/account#sign-out">"Sign out"</a>
                </Show>
                <Trouble task/>
            </nav>
        </Show>
    }
}

#[component]
pub fn Goodbye() -> impl IntoView {
    view! {
        <Title text=crate::titled("Account deleted")/>
        <section class="card">
            <h1>"Your account is deleted"</h1>
            <p>"Everything it held is gone. You're welcome to " <a href="/">"sign up again"</a> "."</p>
        </section>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    #[cfg(feature = "ssr")]
    if let Some(response) = use_context::<leptos_axum::ResponseOptions>() {
        response.set_status(axum::http::StatusCode::NOT_FOUND);
    }
    view! {
        <Title text=crate::titled("Not found")/>
        <section class="card">
            <h1>"There's nothing here"</h1>
            <p>"Check the address, or " <a href="/">"go to the front page"</a> "."</p>
        </section>
    }
}
