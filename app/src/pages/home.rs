use leptos::html::Input;
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::{use_location, use_navigate};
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
        <div class="wide home">
            <header class="hero">
                <Square/>
                <div>
                    <h1>"Hello, " {own_name}</h1>
                    <p>"Tell the story, or take a seat."</p>
                </div>
            </header>
            <div class="doors">
                <CreateSession/>
                <EnterSession/>
            </div>
            <section class="sessions">
                <h2>"Your sessions"</h2>
                <Show when=none>
                    <p class="empty">"You have no sessions at the moment."</p>
                </Show>
                <ul class="tickets">
                    <For
                        each=move || sessions.get().unwrap_or_default()
                        key=|session| (session.code.clone(), session.deleted_at.clone())
                        let(session)
                    >
                        <SessionRow session refresh/>
                    </For>
                </ul>
                <p class="note">
                    "A session is deleted 15 minutes after its storyteller leaves, unless it is \
                     in person. Your rules packs and scripts stay in your library."
                </p>
                <Trouble task/>
            </section>
        </div>
    }
}

/// Seats in a circle, lit one after another, and the storyteller watching.
#[component]
pub(crate) fn Square() -> impl IntoView {
    view! {
        <div class="loader" aria-hidden="true">
            {(0..8).map(|_| view! { <span class="dot"></span> }).collect_view()}
            <svg class="art" viewBox="0 0 100 60">
                <g class="eyes">
                    <path class="teller-eye" d="M8 31Q23 13 43 27Q27 41 8 31z"/>
                    <path class="teller-eye" d="M92 31Q77 13 57 27Q73 41 92 31z"/>
                </g>
            </svg>
        </div>
    }
}

/// One press is enough. The code is there already, for whoever doesn't want to
/// think of one.
#[component]
fn CreateSession() -> impl IntoView {
    let task = Task::new();
    let field = NodeRef::<Input>::new();
    let in_person = NodeRef::<Input>::new();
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
        let at_a_table = in_person.get().is_some_and(|box_| box_.checked());
        let request = async move {
            loop {
                match api::create_session(code, at_a_table).await {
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
        <section class="door tell">
            <h2>"Create a session"</h2>
            <p>"Run a game as its storyteller. Everyone else joins with the code."</p>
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
                <label class="check in-person">
                    <input type="checkbox" node_ref=in_person aria-describedby="in-person-help"/>
                    <span>"In person"</span>
                </label>
            </form>
            <Trouble task/>
            <p class="note" id="code-help">
                "4 to 40 letters, digits and hyphens."
            </p>
            <p class="note" id="in-person-help">
                "In person, the game is at a table and only you use "
                {crate::site_name()}
                ": nobody joins, and votes happen there. It is kept until you delete it."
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
        <section class="door join">
            <h2>"Enter a session"</h2>
            <p>"Join a game that someone else runs."</p>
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
    let art = phase_art(&session.phase);
    let (phase, state) = match (session.phase, session.winner) {
        (Phase::Setup, _) => ("setup", "Being set up".into()),
        (Phase::Night { number }, _) => ("night", format!("Night {number}")),
        (Phase::Day { number }, _) => ("day", format!("Day {number}")),
        (Phase::Ended, Some(side)) => ("ended", format!("Ended, {side} won")),
        (Phase::Ended, None) => ("ended", "Ended".into()),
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
    let open = session.deleted_at.is_none() && !session.in_person;
    let until = match session.deleted_at {
        _ if session.in_person => "In person · kept until you delete it".into(),
        None => "Open now".into(),
        Some(at) => format!("Kept until {}", api::time_of_day(&at)),
    };
    view! {
        <li class="ticket">
            <span class="top">
                <strong class="code">{session.code}</strong>
                <span class=format!("phase {phase}")>{art} {state}</span>
            </span>
            <span class="script">{script}</span>
            <span class="note">{format!("{part}{players}")}</span>
            <span class="until" class:open=open>{until}</span>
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

/// The moon by night and the sun by day, as the board shows them.
fn phase_art(phase: &Phase) -> Option<AnyView> {
    Some(match phase {
        Phase::Night { .. } => view! {
            <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M20.5 14.2A8.5 8.5 0 1 1 9.8 3.5a6.8 6.8 0 0 0 10.7 10.7z"/>
            </svg>
        }
        .into_any(),
        Phase::Day { .. } => view! {
            <svg viewBox="0 0 24 24" aria-hidden="true">
                <circle cx="12" cy="12" r="4.6"/>
                <path
                    class="rays"
                    d="M12 2.5v2.4M12 19.1v2.4M2.5 12h2.4M19.1 12h2.4M5.3 5.3 7 7M17 17l1.7 1.7M5.3 18.7 7 17M17 7l1.7-1.7"
                />
            </svg>
        }
        .into_any(),
        Phase::Setup | Phase::Ended => return None,
    })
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

/// Below every page but a session's, where the board needs the whole screen,
/// and signing in, which says it already.
#[component]
pub fn Footer() -> impl IntoView {
    let path = use_location().pathname;
    let shown = move || path.with(|path| !path.starts_with("/sessions/"));
    view! {
        <Show when=shown>
            <footer class="site">
                <a
                    href=super::sign_in::REPOSITORY
                    rel="external"
                    aria-label="LOTS on GitHub"
                    title="LOTS on GitHub"
                >
                    <super::sign_in::GitHubMark/>
                </a>
            </footer>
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
