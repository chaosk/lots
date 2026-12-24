//! What each person sets for themselves: the board, audio and video, and hotkeys.
//! Everyone has the same ones, whatever their part, and their account keeps them,
//! but for sound and devices, which stay with each browser.

use std::collections::BTreeMap;

use leptos::ev::KeyboardEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;
use lots_types::sessions::Preferences;

use crate::Person;
use crate::api;
use crate::pages::account::{PictureChooser, ProfileForm};

use super::desk::Desk;
use super::dialogs::Ask;
use super::keys::{self, Action, Group, SHORTCUTS};
use super::voice::SoundSettings;

/// A tab of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Profile,
    Game,
    Display,
    Storyteller,
    Sound,
    Shortcuts,
}

impl Pane {
    fn name(self) -> &'static str {
        match self {
            Pane::Profile => "Profile",
            Pane::Game => "Game",
            Pane::Display => "Display",
            Pane::Storyteller => "Storyteller",
            Pane::Sound => "Audio/Video",
            Pane::Shortcuts => "Hotkeys",
        }
    }
}

thread_local! {
    /// The tab that was open last, which the settings open on again.
    static LAST: std::cell::Cell<Pane> = const { std::cell::Cell::new(Pane::Sound) };
}

/// Opens the settings where they were left.
pub fn open(desk: Desk) {
    desk.settings.set(Some(LAST.get()));
}

/// Where a browser remembers the preferences, so that they are there at once,
/// before the account's arrive.
const STORED: &str = "lots-preferences";
/// There while a change may not have reached the account.
const UNSAVED: &str = "lots-preferences-unsaved";
/// Where it remembered each of them before accounts kept them.
const OLD: [&str; 4] = [
    "lots-night-numbers",
    "lots-show-bluffs",
    "lots-shortcuts",
    "lots-shortcut-keys",
];

/// What this browser remembers, until the account says.
pub fn remembered() -> Preferences {
    let storage = window().local_storage().ok().flatten();
    let read = |key: &str| {
        let storage = storage.as_ref()?;
        storage.get_item(key).ok().flatten()
    };
    if let Some(kept) = read(STORED).and_then(|text| serde_json::from_str(&text).ok()) {
        return kept;
    }
    let [numbers, bluffs, hotkeys, keys] = OLD.map(read);
    Preferences {
        night_numbers: numbers.as_deref() == Some("on"),
        duplicate_reminders: false,
        show_bluffs: bluffs.as_deref() == Some("on"),
        hotkeys: hotkeys.as_deref() != Some("off"),
        key_hints: true,
        keys: keys
            .and_then(|text| serde_json::from_str::<BTreeMap<_, _>>(&text).ok())
            .unwrap_or_default(),
    }
}

/// Whether this browser has a change that the account may not have yet.
fn unsaved() -> bool {
    let storage = window().local_storage().ok().flatten();
    storage.is_some_and(|storage| storage.get_item(UNSAVED).ok().flatten().is_some())
}

fn set_unsaved(unsaved: bool) {
    if let Some(storage) = window().local_storage().ok().flatten() {
        let _ = if unsaved {
            storage.set_item(UNSAVED, "1")
        } else {
            storage.remove_item(UNSAVED)
        };
    }
}

fn remember(chosen: &Preferences) {
    let Some(storage) = window().local_storage().ok().flatten() else {
        return;
    };
    if let Ok(text) = serde_json::to_string(chosen) {
        let _ = storage.set_item(STORED, &text);
    }
    for old in OLD {
        let _ = storage.remove_item(old);
    }
}

fn gathered(desk: Desk) -> Option<Preferences> {
    Some(Preferences {
        night_numbers: desk.night_numbers.try_get_untracked()?,
        duplicate_reminders: desk.duplicate_reminders.try_get_untracked()?,
        show_bluffs: desk.show_bluffs.try_get_untracked()?,
        hotkeys: desk.shortcuts.try_get_untracked()?,
        key_hints: desk.key_hints.try_get_untracked()?,
        keys: desk.keys.try_with_untracked(|chosen| chosen.0.clone())?,
    })
}

fn apply(desk: Desk, chosen: Preferences) {
    desk.night_numbers.try_set(chosen.night_numbers);
    desk.duplicate_reminders.try_set(chosen.duplicate_reminders);
    desk.show_bluffs.try_set(chosen.show_bluffs);
    desk.shortcuts.try_set(chosen.hotkeys);
    desk.key_hints.try_set(chosen.key_hints);
    desk.keys.try_set(super::keys::Chosen(chosen.keys));
}

/// Takes what the account keeps, or gives it what this browser had if it keeps
/// nothing yet.
pub fn fetch(desk: Desk) {
    spawn_local(async move {
        match api::preferences().await {
            // A change that this browser didn't finish sending, such as before a
            // reload, is newer than what the account has.
            Ok(Some(_)) if unsaved() => save(desk),
            Ok(Some(kept)) => {
                remember(&kept);
                apply(desk, kept);
            }
            Ok(None) => save(desk),
            Err(_) => {}
        }
    });
}

/// Keeps what is chosen now, here and with the account. One request at a time,
/// so that the last one wins.
pub fn save(desk: Desk) {
    let Some(chosen) = gathered(desk) else {
        return;
    };
    remember(&chosen);
    set_unsaved(true);
    let busy = desk.saving.get_value();
    desk.saving.set_value((true, busy.0));
    if busy.0 {
        return;
    }
    spawn_local(async move {
        let mut chosen = chosen;
        loop {
            let sent = api::change_preferences(chosen).await.is_ok();
            let again = desk.saving.try_update_value(|(busy, again)| {
                let more = *again;
                *again = false;
                *busy = more;
                more
            });
            if sent && again == Some(false) {
                set_unsaved(false);
            }
            match (again, gathered(desk)) {
                (Some(true), Some(now)) => chosen = now,
                _ => break,
            }
        }
    });
}

/// What others see of this person, changed without leaving the game. How they
/// sign in is on their account page, which opens beside it.
#[component]
fn ProfileSettings() -> impl IntoView {
    let Person(person) = expect_context();
    let guest = move || person.with(|me| me.as_ref().is_some_and(|me| me.guest));
    let account = || {
        view! {
            <a href="/account" target="_blank" rel="noopener">
                "your account page"
            </a>
        }
    };
    view! {
        <h3 class="heading">"Name and pronouns"</h3>
        <div class="profile">
            <ProfileForm/>
        </div>
        <h3 class="heading">"Picture"</h3>
        <div class="profile">
            <PictureChooser/>
        </div>
        <p class="note">
            {move || {
                if guest() {
                    "Signing out, which deletes a guest, is on "
                } else {
                    "Ways to sign in, signed-in devices and deleting your account are on "
                }
            }}
            {account}
            "."
        </p>
    }
}

/// How a storyteller runs the game: votes and the board.
#[component]
fn StorytellerSettings() -> impl IntoView {
    let desk: Desk = expect_context();
    let turn = move |event| {
        desk.night_numbers.set(event_target_checked(&event));
        save(desk);
    };
    let circle = desk.terms().circle().to_string();
    view! {
        <super::rules::Pace/>
        <h3 class="heading">{format!("The {}", super::desk::in_sentence(&circle))}</h3>
        <div class="group">
            <label class="setting">
                <span>"Night order beside each token"</span>
                <input type="checkbox" prop:checked=desk.night_numbers on:change=turn/>
            </label>
        </div>
        <p class="note">
            "When each character in play wakes: on the left for the first night, on the right for the others."
        </p>
    }
}

/// How large the parts of the board are on this screen, and in which colours.
#[component]
fn DisplaySettings() -> impl IntoView {
    use super::look::{Colors, LARGEST, Look, SMALLEST};
    let desk: Desk = expect_context();
    let change = move |how: &dyn Fn(&mut Look)| {
        desk.look.update(|look| how(look));
        desk.look.with_untracked(Look::write);
    };
    let size = move |name: &'static str, of: fn(&mut Look) -> &mut u32| {
        let now = move || desk.look.with(|look| *of(&mut look.clone()));
        let percent = move || format!("{}%", now());
        view! {
            <label class="setting speed">
                <span>{name}</span>
                <input
                    type="range"
                    min=SMALLEST.to_string()
                    max=LARGEST.to_string()
                    step="5"
                    aria-valuetext=percent
                    prop:value=move || now().to_string()
                    on:input=move |event| {
                        if let Ok(chosen) = event_target_value(&event).parse::<u32>() {
                            change(&|look| *of(look) = chosen.clamp(SMALLEST, LARGEST));
                        }
                    }
                />
                <output>{percent}</output>
            </label>
        }
    };
    let usual = move || {
        desk.look.with(|look| {
            *look
                == Look {
                    colors: look.colors,
                    ..Look::default()
                }
        })
    };
    let colors = move |event| {
        let chosen = event_target_value(&event);
        if let Some(chosen) = Colors::ALL.into_iter().find(|one| one.id() == chosen) {
            change(&|look| look.colors = chosen);
        }
    };
    view! {
        <h3 class="heading">"Sizes"</h3>
        <div class="group">
            {size("Tokens in the circle", |look| &mut look.tokens)}
            {size("Pictures behind them", |look| &mut look.pictures)}
            {size("Reminder tokens", |look| &mut look.reminders)}
        </div>
        <div class="footer-row">
            <button
                type="button"
                disabled=usual
                on:click=move |_| change(&|look| *look = Look { colors: look.colors, ..Look::default() })
            >
                "Usual sizes"
            </button>
        </div>
        <h3 class="heading">"Colours"</h3>
        <div class="group">
            <label class="setting">
                <span>"Teams and sides"</span>
                <select on:change=colors>
                    {Colors::ALL
                        .into_iter()
                        .map(|one| {
                            view! {
                                <option
                                    value=one.id()
                                    selected=move || desk.look.with(|look| look.colors == one)
                                >
                                    {one.name()}
                                </option>
                            }
                        })
                        .collect_view()}
                </select>
            </label>
        </div>
        <p class="note">
            "Teams, good and evil take colours that are easier to tell apart for those who \
             see red and green, or blue and yellow, less well. Each team keeps one of its own."
        </p>
        <p class="note">"These stay with this browser."</p>
    }
}

/// How the game looks for everyone: reminder tokens, and a player's notes.
#[component]
fn GameSettings() -> impl IntoView {
    let desk: Desk = expect_context();
    let bluffs = move |event| {
        desk.show_bluffs.set(event_target_checked(&event));
        save(desk);
    };
    let duplicates = move |event| {
        desk.duplicate_reminders.set(event_target_checked(&event));
        save(desk);
    };
    // Storytellers and players place them the same way.
    let tokens = move || {
        view! {
            <h3 class="heading">"Reminder tokens"</h3>
            <div class="group">
                <label class="setting">
                    <span>"Allow duplicate reminder tokens"</span>
                    <input
                        type="checkbox"

                        prop:checked=desk.duplicate_reminders
                        on:change=duplicates
                    />
                </label>
            </div>
            <p class="note">
                "Otherwise placing a character's token again moves it, unless the pack lists it more than once."
            </p>
        }
    };
    let notes = move || {
        view! {
            <h3 class="heading">"Your notes as a player"</h3>
            <div class="group">
                <label class="setting">
                    <span>"Show the bluffs tray"</span>
                    <input type="checkbox" prop:checked=desk.show_bluffs on:change=bluffs/>
                </label>
            </div>
            <p class="note">"A place to note bluffs you are told, in any game."</p>
        }
    };
    view! {
        {tokens}
        {notes}
    }
}

#[component]
pub fn Settings() -> impl IntoView {
    let desk: Desk = expect_context();
    let open = desk.settings;
    Effect::new(move |_| {
        if let Some(pane) = open.get() {
            LAST.set(pane);
        }
    });
    let tab = move |pane: Pane| {
        view! {
            <button
                type="button"
                role="tab"
                aria-selected=move || (open.get() == Some(pane)).to_string()
                on:click=move |_| open.set(Some(pane))
            >
                {pane.name()}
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
                <nav>
                    <h2>"Settings"</h2>
                    <div class="tabs" role="tablist" aria-label="Settings">
                        {tab(Pane::Profile)}
                        {tab(Pane::Game)}
                        {tab(Pane::Display)}
                        {tab(Pane::Storyteller)}
                        {tab(Pane::Sound)}
                        {tab(Pane::Shortcuts)}
                    </div>
                </nav>
                <div role="tabpanel" class="settings-pane">
                    <h3 class="pane-title">{move || open.get().map(Pane::name)}</h3>
                    {move || match open.get() {
                        Some(Pane::Shortcuts) => view! { <Shortcuts/> }.into_any(),
                        Some(Pane::Sound) => {
                            view! {
                                <SoundSettings/>
                                <super::sounds::EffectSettings/>
                            }
                                .into_any()
                        }
                        Some(Pane::Profile) => view! { <ProfileSettings/> }.into_any(),
                        Some(Pane::Game) => view! { <GameSettings/> }.into_any(),
                        Some(Pane::Display) => view! { <DisplaySettings/> }.into_any(),
                        Some(Pane::Storyteller) => view! { <StorytellerSettings/> }.into_any(),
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
    let row = move |action: Action, what: String| {
        let said = what.clone();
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
            <li class="setting">
                <span class="what">{what.clone()}</span>
                <button
                    type="button"
                    class="quiet key"
                    class:waits=waits
                    node_ref=button
                    aria-label=move || match key() {
                        _ if waits() => format!("Press a key for: {said}"),
                        Some(key) => format!("{key}: change the key for: {said}"),
                        None => format!("No key: choose one for: {said}"),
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
            .filter(|one| one.group == group)
            .map(|one| row(one.action, keys::what(desk, one)))
            .collect();
        (!rows.is_empty()).then(|| {
            view! {
                <h3 class="heading">{group.name()}</h3>
                <ul class="keys group">{rows}</ul>
            }
        })
    });
    view! {
        <div class="group">
            <label class="setting">
                <span>"Use hotkeys"</span>
                <input
                    type="checkbox"

                    prop:checked=wanted
                    on:change=move |event| keys::want(desk, event_target_checked(&event))
                />
            </label>
            <label class="setting">
                <span>"Show keys on buttons"</span>
                <input
                    type="checkbox"
                    // Without hotkeys there are none to show, whatever was chosen.
                    prop:checked=move || wanted.get() && desk.key_hints.get()
                    disabled=move || !wanted.get()
                    on:change=move |event| {
                        desk.key_hints.set(event_target_checked(&event));
                        save(desk);
                    }
                />
            </label>
        </div>
        <p class="note">"Press a key to change it, Escape to cancel."</p>
        {groups.collect_view()}
        <div class="footer-row">
            <button type="button" class="quiet" on:click=move |_| keys::reset(desk)>
                "Every key back to default"
            </button>
        </div>
    }
}
