use leptos::html::Input;
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_navigate;
use lots_types::ErrorCode;
use lots_types::rooms::RoomSummary;
use lots_types::rooms::content::Side;
use lots_types::rooms::game::Phase;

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
    let rooms = RwSignal::new(None::<Vec<RoomSummary>>);
    let refresh = RwSignal::new(0);
    Effect::new(move |_| {
        refresh.track();
        task.run_latest(api::rooms(), move |list| rooms.set(Some(list)));
    });
    let none = move || rooms.with(|rooms| rooms.as_ref().is_some_and(Vec::is_empty));
    view! {
        <Title text="Home · LOTS"/>
        <div class="wide">
            <header class="head">
                <h1>"Hello, " {own_name}</h1>
            </header>
            <CreateRoom/>
            <section class="card">
                <h2>"Your rooms"</h2>
                <Show when=none>
                    <p>"You have no rooms at the moment."</p>
                </Show>
                <ul class="rows">
                    <For
                        each=move || rooms.get().unwrap_or_default()
                        key=|room| (room.code.clone(), room.deleted_at.clone())
                        let(room)
                    >
                        <RoomRow room refresh/>
                    </For>
                </ul>
                <p class="note">
                    "A room is deleted 15 minutes after its storyteller leaves. \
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
fn CreateRoom() -> impl IntoView {
    let task = Task::new();
    let field = NodeRef::<Input>::new();
    let offered = StoredValue::new(String::new());
    Effect::new(move |_| {
        if let Some(field) = field.get()
            && field.value().is_empty()
        {
            offered.set_value(api::random_room_code());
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
                match api::create_room(code).await {
                    // Nobody chose this one, so another will do.
                    Err(problem) if problem.code == ErrorCode::CodeTaken && !their_own => {
                        code = api::random_room_code();
                    }
                    answer => return answer,
                }
            }
        };
        let navigate = navigate.clone();
        task.run(request, move |room| {
            navigate(&format!("/rooms/{}", room.code), Default::default());
        });
    };
    view! {
        <section class="card">
            <h2>"Create a room"</h2>
            <form class="create" on:submit=create>
                <label for="code">"Room code"</label>
                <input
                    id="code"
                    node_ref=field
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    required
                    aria-describedby="code-help"
                />
                <button type="submit" disabled=move || task.waits()>"Create room"</button>
            </form>
            <Trouble task/>
            <p class="note" id="code-help">
                "Keep this code, or type your own: 4 to 40 letters, digits and hyphens."
            </p>
        </section>
    }
}

#[component]
fn RoomRow(room: RoomSummary, refresh: RwSignal<u32>) -> impl IntoView {
    let task = Task::new();
    let asking = RwSignal::new(false);
    let code = StoredValue::new(room.code.clone());
    let remove = move |_| {
        task.run(api::delete_room(code.get_value()), move |()| {
            refresh.update(|count| *count += 1)
        })
    };
    let state = match (room.phase, room.winner) {
        (Phase::Setup, _) => "Being set up".into(),
        (Phase::Night { number }, _) => format!("Night {number}"),
        (Phase::Day { number }, _) => format!("Day {number}"),
        (Phase::Ended, Some(Side::Good)) => "Ended, good won".into(),
        (Phase::Ended, Some(Side::Evil)) => "Ended, evil won".into(),
        (Phase::Ended, None) => "Ended".into(),
    };
    let players = match room.players.len() {
        0 => "nobody seated".into(),
        1 => "1 player".into(),
        count => format!("{count} players"),
    };
    let script = room.script.unwrap_or_else(|| "No script yet".into());
    let until = room.deleted_at.map_or_else(
        || "Open now".into(),
        |at| format!("Kept until {}", api::time_of_day(&at)),
    );
    view! {
        <li>
            <span>
                <strong class="code">{room.code}</strong>
                <span class="note">{format!("{script} · {state} · {players}")}</span>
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
                                href=format!("/rooms/{code}")
                                aria-label=format!("Reopen {code}")
                            >
                                "Reopen"
                            </a>
                            <button
                                type="button"
                                class="danger"
                                aria-label=format!("Delete {code}")
                                on:click=move |_| asking.set(true)
                            >
                                "Delete"
                            </button>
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
                <button class="quiet" disabled=move || task.waits() on:click=sign_out>
                    "Sign out"
                </button>
                <Trouble task/>
            </nav>
        </Show>
    }
}

#[component]
pub fn Goodbye() -> impl IntoView {
    view! {
        <Title text="Account deleted · LOTS"/>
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
        <Title text="Not found · LOTS"/>
        <section class="card">
            <h1>"There's nothing here"</h1>
            <p>"Check the address, or " <a href="/">"go to the front page"</a> "."</p>
        </section>
    }
}
