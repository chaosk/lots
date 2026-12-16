//! Someone's rules packs and scripts. Sessions offer them too, so nobody has to
//! come here to play.

use leptos::html::Textarea;
use leptos::prelude::*;
use leptos_meta::Title;
use lots_types::sessions::content::Problem;
use lots_types::sessions::{Imported, LibraryEntry};
use uuid::Uuid;

use super::{ForMembers, Task, Trouble};
use crate::api;

#[component]
pub fn LibraryPage() -> impl IntoView {
    view! {
        <Title text="Library · LOTS"/>
        <ForMembers>
            <Library/>
        </ForMembers>
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Pack,
    Script,
}

#[component]
fn Library() -> impl IntoView {
    let task = Task::new();
    let packs = RwSignal::new(None::<Vec<LibraryEntry>>);
    let scripts = RwSignal::new(None::<Vec<LibraryEntry>>);
    let refresh = RwSignal::new(0);
    Effect::new(move |_| {
        refresh.track();
        let both = async { Ok((api::packs().await?, api::scripts().await?)) };
        task.run_latest(both, move |(new_packs, new_scripts)| {
            packs.set(Some(new_packs));
            scripts.set(Some(new_scripts));
        });
    });
    let chosen = RwSignal::new(None::<Uuid>);
    // The newest pack is the likeliest.
    let pack = Memo::new(move |_| {
        packs.with(|packs| {
            let packs = packs.as_ref()?;
            let picked = packs.iter().find(|pack| Some(pack.id) == chosen.get());
            picked.or(packs.first()).map(|pack| pack.id)
        })
    });
    let again = move |_: Imported| refresh.update(|count| *count += 1);
    view! {
        <div class="wide">
            <header class="head">
                <h1>"Library"</h1>
                <p>
                    "LOTS comes without any games. You bring the files, and are responsible for \
                     what is in them. Only you can see them."
                </p>
            </header>
            <Trouble task/>
            <div class="halves">
                <section class="card">
                    <h2>"Rules packs"</h2>
                    <p>"A rules pack describes a game: its teams, numbers and characters."</p>
                    <List kind=Kind::Pack entries=packs packs refresh/>
                    // Not before the page works, or a picked file would go nowhere.
                    <Show when=move || packs.with(Option::is_some)>
                        <Import kind=Kind::Pack pack done=again/>
                    </Show>
                </section>
                <section class="card">
                    <h2>"Scripts"</h2>
                    <p>"A script picks the characters for one game. It is checked with a rules pack."</p>
                    <List kind=Kind::Script entries=scripts packs refresh/>
                    <Show
                        when=move || packs.with(|packs| packs.as_ref().is_some_and(|p| !p.is_empty()))
                        fallback=|| view! { <p class="note">"Import a rules pack first."</p> }
                    >
                        <label>
                            <span>"Rules pack for the new script"</span>
                            <Pick entries=packs value=pack pick=move |id| chosen.set(id)/>
                        </label>
                        <Import kind=Kind::Script pack done=again/>
                    </Show>
                </section>
            </div>
        </div>
    }
}

#[component]
fn List(
    kind: Kind,
    entries: RwSignal<Option<Vec<LibraryEntry>>>,
    packs: RwSignal<Option<Vec<LibraryEntry>>>,
    refresh: RwSignal<u32>,
) -> impl IntoView {
    let task = Task::new();
    let remove = move |id: Uuid| {
        let done = move |()| refresh.update(|count| *count += 1);
        match kind {
            Kind::Pack => task.run(api::remove_pack(id), done),
            Kind::Script => task.run(api::remove_script(id), done),
        }
    };
    let path = match kind {
        Kind::Pack => "packs",
        Kind::Script => "scripts",
    };
    let pack_name = move |id: Uuid| {
        packs.with(|packs| {
            let pack = packs.as_ref()?.iter().find(|pack| pack.id == id)?;
            Some(format!(" · for {}", pack.name))
        })
    };
    view! {
        <ul class="rows">
            <For
                each=move || entries.get().unwrap_or_default()
                key=|entry| (entry.id, entry.pack)
                let(entry)
            >
                <li>
                    <span>
                        <a href=format!("/library/{path}/{}", entry.id)>{entry.name.clone()}</a>
                        <span class="note">
                            {format!("Added {}", api::date(&entry.added_at))}
                            {move || entry.pack.and_then(pack_name)}
                        </span>
                    </span>
                    <button
                        type="button"
                        class="danger"
                        aria-label=format!("Delete {}", entry.name)
                        disabled=move || task.waits()
                        on:click=move |_| remove(entry.id)
                    >
                        "Delete"
                    </button>
                </li>
            </For>
        </ul>
        <Show when=move || entries.with(|entries| entries.as_ref().is_some_and(Vec::is_empty))>
            <p class="note">"Nothing here yet."</p>
        </Show>
        <Trouble task/>
    }
}

/// Takes a file from this device, or its text.
#[component]
pub fn Import(
    kind: Kind,
    /// Which pack a script is checked with.
    #[prop(into)]
    pack: Signal<Option<Uuid>>,
    #[prop(into)] done: Callback<Imported>,
) -> impl IntoView {
    let task = Task::new();
    let text = NodeRef::<Textarea>::new();
    let imported = RwSignal::new(None::<Imported>);
    let problems = move || {
        let problem = task.trouble.get();
        problem.map(|problem| problem.errors).unwrap_or_default()
    };
    let send = move |file: String| {
        imported.set(None);
        let finish = move |new: Imported| {
            if let Some(text) = text.get_untracked() {
                text.set_value("");
            }
            imported.set(Some(new.clone()));
            done.run(new);
        };
        match (kind, pack.get_untracked()) {
            (Kind::Pack, _) => task.run(api::add_pack(file), finish),
            (Kind::Script, Some(pack)) => task.run(api::add_script(file, pack), finish),
            (Kind::Script, None) => task.refuse("Choose a rules pack for this script."),
        }
    };
    let picked = move |event: leptos::ev::Event| {
        #[cfg(feature = "hydrate")]
        {
            use leptos::web_sys::HtmlInputElement;
            let field: HtmlInputElement = event_target(&event);
            let Some(file) = field.files().and_then(|files| files.get(0)) else {
                return;
            };
            leptos::task::spawn_local(async move {
                let text = wasm_bindgen_futures::JsFuture::from(file.text()).await;
                // So that picking the same file again, once it is fixed, counts.
                field.set_value("");
                match text.ok().and_then(|text| text.as_string()) {
                    Some(text) => send(text),
                    None => task.refuse("That file can't be read."),
                }
            });
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = (event, send);
    };
    let paste = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let text = text.get_untracked().map(|text| text.value());
        send(text.unwrap_or_default());
    };
    let what = match kind {
        Kind::Pack => "rules pack",
        Kind::Script => "script",
    };
    view! {
        <div class="import">
            <label class="button quiet file" class:waits=move || task.waits()>
                {format!("Import a {what} from this device")}
                <input
                    type="file"
                    accept=".json,application/json"
                    disabled=move || task.waits()
                    on:change=picked
                />
            </label>
            <details>
                <summary>"Paste it as text instead"</summary>
                <form on:submit=paste>
                    <textarea
                        node_ref=text
                        rows="6"
                        required
                        spellcheck="false"
                        aria-label=format!("Text of the {what}")
                    ></textarea>
                    <button type="submit" disabled=move || task.waits()>
                        {format!("Import this {what}")}
                    </button>
                </form>
            </details>
            <Trouble task/>
            <ProblemList problems=Signal::derive(problems)/>
            <div role="status">
                {move || {
                    imported
                        .get()
                        .map(|imported| {
                            let notes = imported.unsupported;
                            view! {
                                <p>{format!("Imported “{}”.", imported.entry.name)}</p>
                                {(!notes.is_empty())
                                    .then(|| {
                                        view! {
                                            <p>"LOTS can't do these yet, and leaves them out:"</p>
                                            <ul>
                                                {notes
                                                    .into_iter()
                                                    .map(|note| view! { <li>{note}</li> })
                                                    .collect_view()}
                                            </ul>
                                        }
                                    })}
                            }
                        })
                }}
            </div>
        </div>
    }
}

/// Everything wrong with a file, with where it is.
#[component]
pub fn ProblemList(#[prop(into)] problems: Signal<Vec<Problem>>) -> impl IntoView {
    view! {
        <ul class="problems">
            {move || {
                problems
                    .get()
                    .into_iter()
                    .map(|problem| {
                        let path = (!problem.path.is_empty())
                            .then(|| view! { <code>{problem.path}</code> " " });
                        view! { <li>{path} {problem.message}</li> }
                    })
                    .collect_view()
            }}
        </ul>
    }
}

/// One of the saved files.
#[component]
pub fn Pick(
    entries: RwSignal<Option<Vec<LibraryEntry>>>,
    #[prop(into)] value: Signal<Option<Uuid>>,
    #[prop(into)] pick: Callback<Option<Uuid>>,
) -> impl IntoView {
    view! {
        <select
            prop:value=move || {
                entries.track();
                value.get().map(|id| id.to_string()).unwrap_or_default()
            }
            on:change=move |event| pick.run(event_target_value(&event).parse().ok())
        >
            {move || {
                entries
                    .get()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|entry| {
                        let selected = value.get_untracked() == Some(entry.id);
                        view! {
                            <option value=entry.id.to_string() selected=selected>
                                {entry.name}
                            </option>
                        }
                    })
                    .collect_view()
            }}
        </select>
    }
}
