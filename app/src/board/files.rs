//! Choosing what a session plays: saved files, new ones or the example.

use leptos::ev::ClipboardEvent;
use leptos::html::Section;
use leptos::prelude::*;
use leptos::web_sys::Element;
use lots_types::ErrorCode;
use lots_types::sessions::game::Phase;
use lots_types::sessions::{Files, Imported, LibraryEntry};
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::desk::Desk;
use crate::api;
use crate::pages::library::{Import, Kind, Pick, ProblemList};
use crate::pages::{Loading, Task, Trouble};

fn in_a_field(event: &ClipboardEvent) -> bool {
    let target = event.target();
    let target = target.and_then(|target| target.dyn_into::<Element>().ok());
    target.is_some_and(|target| matches!(target.closest("input, textarea"), Ok(Some(_))))
}

/// Chooses a rules pack and a script. That starts another game for the same
/// people, at the same address.
#[component]
pub fn FilesPanel() -> impl IntoView {
    let desk: Desk = expect_context();
    let (lists, choosing) = (Task::new(), Task::new());
    let packs = RwSignal::new(None::<Vec<LibraryEntry>>);
    let scripts = RwSignal::new(None::<Vec<LibraryEntry>>);
    let (chosen_pack, chosen_script) = (RwSignal::new(None::<Uuid>), RwSignal::new(None::<Uuid>));
    let refresh = RwSignal::new(0);
    Effect::new(move |_| {
        refresh.track();
        let both = async { Ok((api::packs().await?, api::scripts().await?)) };
        lists.run_latest(both, move |(new_packs, new_scripts)| {
            packs.set(Some(new_packs));
            scripts.set(Some(new_scripts));
        });
    });
    let content = StoredValue::new(desk.content());
    let find = |list: &Option<Vec<LibraryEntry>>, is: &dyn Fn(&LibraryEntry) -> bool| {
        list.as_ref()?.iter().find(|entry| is(entry)).cloned()
    };
    // What was picked just now, or what the session has, or the newest.
    let script = Memo::new(move |_| {
        let picked = chosen_script.get();
        scripts.with(|list| {
            find(list, &|one| Some(one.id) == picked)
                .or_else(|| {
                    content.with_value(|now| find(list, &|one| one.name == now.script.name))
                })
                .or_else(|| find(list, &|_| true))
        })
    });
    let pack = Memo::new(move |_| {
        let picked = chosen_pack.get();
        let usual = script.get().and_then(|script| script.pack);
        let now = chosen_script.get().is_none();
        packs.with(|list| {
            find(list, &|one| Some(one.id) == picked)
                .or_else(|| {
                    content.with_value(|content| {
                        find(list, &|one| now && one.name == content.pack.name)
                    })
                })
                .or_else(|| find(list, &|one| Some(one.id) == usual))
                .or_else(|| find(list, &|_| true))
                .map(|pack| pack.id)
        })
    });
    // Another script means its own pack again.
    let pick_script = move |id: Option<Uuid>| {
        chosen_script.set(id);
        chosen_pack.set(None);
    };
    let got_pack = move |new: Imported| {
        chosen_pack.set(Some(new.entry.id));
        refresh.update(|count| *count += 1);
    };
    let got_script = move |new: Imported| {
        chosen_script.set(Some(new.entry.id));
        chosen_pack.set(new.entry.pack);
        refresh.update(|count| *count += 1);
    };

    // The server knows whether anything would be lost, and then asks.
    let asking = RwSignal::new(None::<Files>);
    let choose = move |files: Files, confirmed: bool| {
        asking.set(None);
        let session = desk.link.id();
        let request = async move {
            match api::choose_files(session, files, confirmed).await {
                Err(problem) if problem.code == ErrorCode::ConfirmFirst => Ok(Some(files)),
                answer => answer.map(|()| None),
            }
        };
        // Once they are chosen, the whole board is drawn again.
        choosing.run(request, move |ask| {
            asking.try_set(ask);
        });
    };
    let files = move || {
        // In this order, as the pack comes from the script. See `from_centre`.
        let script = script.get()?.id;
        let pack = pack.get()?;
        Some(Files { pack, script })
    };
    let begun = desk.part(|board| !matches!(board.phase, Phase::Setup | Phase::Ended));
    let use_these = move |_| {
        if let Some(files) = untrack(files) {
            // The button already says that this ends the game.
            choose(files, begun.get_untracked());
        }
    };
    // A copied file can also be pasted anywhere on the board.
    let pasting = Task::new();
    let news = RwSignal::new(None::<String>);
    let section = NodeRef::<Section>::new();
    // One that was pasted just now may not be on the list yet.
    let pack_for_paste = move || chosen_pack.get_untracked().or(pack.get_untracked());
    let import = move |text: String| {
        news.set(None);
        if text.trim_start().starts_with('{') {
            pasting.run(api::add_pack(text), move |new| {
                news.set(Some(format!(
                    "Imported “{}”. Now choose or paste a script for it.",
                    new.entry.name
                )));
                got_pack(new);
            });
        } else if let Some(pack) = pack_for_paste() {
            pasting.run(api::add_script(text, pack), move |new| {
                let script = new.entry.id;
                news.set(Some(format!("Imported “{}”.", new.entry.name)));
                got_script(new);
                choose(Files { pack, script }, false);
            });
        } else {
            pasting.refuse("Import a rules pack first. Then paste the script again.");
        }
    };
    // Which pack a script is for is only known once the library is here.
    let copied = RwSignal::new(None::<String>);
    Effect::new(move |_| {
        if packs.with(Option::is_some)
            && let Some(text) = copied.get()
        {
            copied.set(None);
            import(text);
        }
    });
    let pasted = move |event: ClipboardEvent| {
        let panel = section.get_untracked();
        // It may be folded away, and fields take what is pasted into them.
        let hidden = panel.is_none_or(|panel| panel.client_height() == 0);
        if hidden || in_a_field(&event) {
            return;
        }
        let text = event.clipboard_data();
        let text = text.and_then(|data| data.get_data("text").ok());
        let text = text.unwrap_or_default();
        // Anything else isn't one of these files.
        if text.trim_start().starts_with(['{', '[']) {
            event.prevent_default();
            copied.set(Some(text));
        }
    };
    let listening = window_event_listener(leptos::ev::paste, pasted);
    on_cleanup(move || listening.remove());
    let pasted_problems = move || {
        let problem = pasting.trouble.get();
        problem.map(|problem| problem.errors).unwrap_or_default()
    };
    let example = Task::new();
    let use_example = move |_| {
        example.run(api::example(), move |files| choose(files, false));
    };
    let problems = move || {
        let problem = choosing.trouble.get();
        problem.map(|problem| problem.errors).unwrap_or_default()
    };
    let some = |list: RwSignal<Option<Vec<LibraryEntry>>>| {
        move || list.with(|list| list.as_ref().is_some_and(|list| !list.is_empty()))
    };
    let loaded = move || packs.with(Option::is_some);
    let empty = content.with_value(|content| content.is_none());
    let over = desk.part(|board| board.phase == Phase::Ended);
    view! {
        <section class="files" node_ref=section>
            <h2>{if empty { "Choose what to play" } else { "Rules pack and script" }}</h2>
            <p class="note">
                "You bring the files, and are responsible for what is in them. \
                 They stay in your library. You can also copy a script or rules pack, \
                 and paste it here."
            </p>
            <p class="note" role="status">{news}</p>
            <Trouble task=pasting/>
            <ProblemList problems=Signal::derive(pasted_problems)/>
            <Trouble task=lists/>
            <div class="pairs">
                <Show when=some(packs)>
                    <label>
                        <span>"Rules pack"</span>
                        <Pick entries=packs value=pack pick=move |id| chosen_pack.set(id)/>
                    </label>
                </Show>
                <Show when=some(scripts)>
                    <label>
                        <span>"Script"</span>
                        <Pick
                            entries=scripts
                            value=Signal::derive(move || script.get().map(|script| script.id))
                            pick=pick_script
                        />
                    </label>
                </Show>
            </div>
            <Show when=move || begun.get()>
                <p class="note">
                    "Other files take everyone back to setting up. They keep their seats and names, \
                     and everything else of this game goes."
                </p>
            </Show>
            <Show when=move || files().is_some() && asking.get().is_none()>
                <div class="actions">
                    <button type="button" disabled=move || choosing.waits() aria-busy=move || choosing.busy.get().then_some("true") on:click=use_these>
                        {move || {
                            if begun.get() {
                                "End this game and use these"
                            } else if over.get() {
                                "Start a new game with these"
                            } else {
                                "Use these files"
                            }
                        }}
                    </button>
                </div>
            </Show>
            {move || {
                asking
                    .get()
                    .map(|files| {
                        view! {
                            <div class="cause" role="alertdialog" aria-label="Clear the game">
                                <p>
                                    "This clears the game. Everyone keeps their seat and name, \
                                     and everything else goes."
                                </p>
                                <div class="actions">
                                    <button
                                        type="button"
                                        class="danger"
                                        disabled=move || choosing.waits()
                                        aria-busy=move || choosing.busy.get().then_some("true")
                                        on:click=move |_| choose(files, true)
                                    >
                                        "Clear the game"
                                    </button>
                                    <button
                                        type="button"
                                        class="quiet"
                                        on:click=move |_| asking.set(None)
                                    >
                                        "Keep it"
                                    </button>
                                </div>
                            </div>
                        }
                    })
            }}
            <Trouble task=choosing/>
            <ProblemList problems=Signal::derive(problems)/>
            <Show when=move || !loaded()>
                <Loading task=lists what="Loading your library…"/>
            </Show>
            <Show when=loaded>
                // It stays as it is after an import, whose outcome is inside.
                <details open=untrack(files).is_none()>
                    <summary>"Import files"</summary>
                    <Import kind=Kind::Pack pack=pack done=got_pack/>
                    <Show when=some(packs)>
                        <Import kind=Kind::Script pack=pack done=got_script/>
                    </Show>
                </details>
                <Show when=move || empty>
                    <button
                        type="button"
                        class="quiet"
                        disabled=move || example.waits() || choosing.waits()
                        aria-busy=move || (example.busy.get() || choosing.busy.get()).then_some("true")
                        on:click=use_example
                    >
                        "Use the example"
                    </button>
                    <Trouble task=example/>
                </Show>
            </Show>
        </section>
    }
}
