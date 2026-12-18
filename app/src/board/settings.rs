//! What each person sets for themselves: the board, audio and video, and hotkeys.

use leptos::ev::KeyboardEvent;
use leptos::prelude::*;

use super::desk::Desk;
use super::dialogs::Ask;
use super::keys::{self, Action, Group, SHORTCUTS};
use super::voice::SoundSettings;

/// A tab of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Game,
    Sound,
    Shortcuts,
}

/// Where a browser remembers that a storyteller wants the night order on tokens.
const NIGHT_NUMBERS: &str = "lots-night-numbers";

pub fn night_numbers() -> bool {
    let storage = window().local_storage().ok().flatten();
    let stored = storage.and_then(|storage| storage.get_item(NIGHT_NUMBERS).ok().flatten());
    stored.as_deref() == Some("on")
}

/// Where a browser remembers that a player wants a list of bluffs.
const SHOW_BLUFFS: &str = "lots-show-bluffs";

pub fn show_bluffs() -> bool {
    let storage = window().local_storage().ok().flatten();
    let stored = storage.and_then(|storage| storage.get_item(SHOW_BLUFFS).ok().flatten());
    stored.as_deref() == Some("on")
}

/// How the game looks: for storytellers the board, for players their notes.
#[component]
fn GameSettings() -> impl IntoView {
    let desk: Desk = expect_context();
    let bluffs = move |event| {
        let on = event_target_checked(&event);
        desk.show_bluffs.set(on);
        if let Some(storage) = window().local_storage().ok().flatten() {
            let _ = storage.set_item(SHOW_BLUFFS, if on { "on" } else { "off" });
        }
    };
    let turn = move |event| {
        let on = event_target_checked(&event);
        desk.night_numbers.set(on);
        if let Some(storage) = window().local_storage().ok().flatten() {
            let _ = storage.set_item(NIGHT_NUMBERS, if on { "on" } else { "off" });
        }
    };
    let grimoire = move || {
        desk.sees_all().then(|| {
            view! {
                {desk.runs().then(|| view! { <super::rules::Pace/> })}
                <h3>"The grimoire"</h3>
                <label class="check">
                    <input type="checkbox" prop:checked=desk.night_numbers on:change=turn/>
                    <span>"Night order beside each token"</span>
                </label>
                <p class="note">
                    "When each character in play wakes: on the left for the first night, on the right for the others."
                </p>
            }
        })
    };
    let notes = move || {
        desk.plays().then(|| {
            view! {
                <h3>"Your notes"</h3>
                <label class="check">
                    <input type="checkbox" prop:checked=desk.show_bluffs on:change=bluffs/>
                    <span>"Show the bluffs tray"</span>
                </label>
                <p class="note">"A place to note bluffs you are told, in any game."</p>
            }
        })
    };
    view! {
        {grimoire}
        {notes}
    }
}

#[component]
pub fn Settings() -> impl IntoView {
    let desk: Desk = expect_context();
    let open = desk.settings;
    let tab = move |pane: Pane, name: &'static str| {
        view! {
            <button
                type="button"
                role="tab"
                aria-selected=move || (open.get() == Some(pane)).to_string()
                on:click=move |_| open.set(Some(pane))
            >
                {name}
            </button>
        }
    };
    view! {
        <Ask
            open=Signal::derive(move || open.get().is_some())
            close=move |()| open.set(None)
            label="Settings"
            plain=true
        >
            <div class="settings">
                <h2>"Settings"</h2>
                <div class="tabs" role="tablist" aria-label="Settings">
                    {(desk.sees_all() || desk.plays()).then(|| tab(Pane::Game, "Game"))}
                    {tab(Pane::Sound, "Audio/Video")}
                    {tab(Pane::Shortcuts, "Hotkeys")}
                </div>
                <div role="tabpanel">
                    {move || match open.get() {
                        Some(Pane::Shortcuts) => view! { <Shortcuts/> }.into_any(),
                        Some(Pane::Sound) => view! { <SoundSettings/> }.into_any(),
                        Some(Pane::Game) => view! { <GameSettings/> }.into_any(),
                        None => ().into_any(),
                    }}
                </div>
            </div>
        </Ask>
    }
}

/// Every key by where it is used, a way to give each another one, to put it
/// back, and to switch it off.
#[component]
fn Shortcuts() -> impl IntoView {
    let desk: Desk = expect_context();
    let wanted = desk.shortcuts;
    // Which action waits for its new key.
    let listening = RwSignal::new(None::<Action>);
    let row = move |action: Action, what: &'static str| {
        let key = move || keys::key(desk, action);
        let usual = keys::usual(action);
        let is_usual = {
            let usual = usual.clone();
            move || key() == usual
        };
        let waits = move || listening.get() == Some(action);
        // Safari doesn't focus a button that is clicked, and the key comes to it.
        let button = NodeRef::<leptos::html::Button>::new();
        let take = move |event: KeyboardEvent| {
            if !waits() {
                return;
            }
            match event.key().as_str() {
                "Tab" => return listening.set(None),
                "Escape" => listening.set(None),
                _ => {
                    if let Some(name) = keys::name_of(&event) {
                        keys::choose(desk, action, Some(name));
                        listening.set(None);
                    } else {
                        return;
                    }
                }
            }
            event.prevent_default();
            event.stop_propagation();
        };
        view! {
            <li>
                <span class="what">{what}</span>
                <button
                    type="button"
                    class="quiet key"
                    class:waits=waits
                    node_ref=button
                    aria-label=move || match key() {
                        _ if waits() => format!("Press a key for: {what}"),
                        Some(key) => format!("{key}: change the key for: {what}"),
                        None => format!("No key: choose one for: {what}"),
                    }
                    on:click=move |_| {
                        if let Some(button) = button.get_untracked() {
                            drop(button.focus());
                        }
                        listening.set(if waits() { None } else { Some(action) });
                    }
                    on:keydown=take
                    on:blur=move |_| {
                        if waits() {
                            listening.set(None);
                        }
                    }
                >
                    {move || match key() {
                        _ if waits() => view! { <span>"Press a key"</span> }.into_any(),
                        Some(key) => view! { <kbd>{key}</kbd> }.into_any(),
                        None => view! { <span class="none">"No key"</span> }.into_any(),
                    }}
                </button>
                <button
                    type="button"
                    class="link"
                    aria-label=format!("Default key for: {what}")
                    title=usual.clone().map(|usual| format!("Back to {usual}"))
                    disabled=is_usual
                    on:click=move |_| keys::choose(desk, action, keys::usual(action))
                >
                    "Default"
                </button>
                <button
                    type="button"
                    class="link"
                    aria-label=format!("None: no key for: {what}")
                    disabled=move || key().is_none()
                    on:click=move |_| keys::choose(desk, action, None)
                >
                    "None"
                </button>
            </li>
        }
    };
    let groups = Group::ALL.into_iter().filter_map(move |group| {
        let rows: Vec<_> = SHORTCUTS
            .iter()
            .filter(|one| one.group == group && (one.has)(desk))
            .map(|one| row(one.action, one.what))
            .collect();
        (!rows.is_empty()).then(|| {
            view! {
                <h3>{group.name()}</h3>
                <ul class="keys">{rows}</ul>
            }
        })
    });
    view! {
        <label class="check">
            <input
                type="checkbox"
                prop:checked=wanted
                on:change=move |event| keys::want(desk, event_target_checked(&event))
            />
            <span>"Use hotkeys in this browser"</span>
        </label>
        <p class="note">"Press a key to change it, Escape to cancel."</p>
        {groups.collect_view()}
        <button type="button" class="quiet" on:click=move |_| keys::reset(desk)>
            "Every key back to default"
        </button>
    }
}
