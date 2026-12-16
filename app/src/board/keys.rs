//! Keyboard shortcuts. People who play elsewhere online know most of them
//! already.

use leptos::ev::KeyboardEvent;
use leptos::prelude::*;
use leptos::web_sys::{Element, Storage};
use lots_types::rooms::game::Phase;
use wasm_bindgen::JsCast;

use super::desk::{Desk, Picking, Tab, voting};
use super::dialogs::Ask;
use super::sheets::Sheet;
use crate::api;

/// Where a browser remembers that someone doesn't want them.
const STORED: &str = "lots-shortcuts";

const KEYS: [(&str, &str); 9] = [
    ("1", "Arrange the circle. Again to hide the controls"),
    ("2", "The rules pack and script. Again to hide them"),
    ("4", "Mutators. Again to hide them"),
    (
        "5",
        "Choose the characters, and again for the circle. During the game, like C",
    ),
    (
        "C",
        "The script's characters. Again for their text, and again to hide them",
    ),
    (
        "O",
        "The order of tonight or the next night. Again for its text, and again to hide it",
    ),
    ("G", "End the game, once it is under way"),
    ("L", "Leave the room"),
    ("?", "This list"),
];

fn storage() -> Option<Storage> {
    window().local_storage().ok().flatten()
}

/// Whether this browser's person wants shortcuts.
pub fn wanted() -> bool {
    let stored = storage().and_then(|storage| storage.get_item(STORED).ok().flatten());
    stored.as_deref() != Some("off")
}

/// Follows the keyboard for as long as the board is there.
pub fn follow(desk: Desk) {
    let listening = window_event_listener(leptos::ev::keydown, move |event| {
        if desk.shortcuts.get_untracked() && !meant_for_something_else(&event) {
            press(desk, &event);
        }
    });
    on_cleanup(move || listening.remove());
}

/// Typing, the browser's own shortcuts, and open questions come first.
fn meant_for_something_else(event: &KeyboardEvent) -> bool {
    if event.default_prevented()
        || event.repeat()
        || event.is_composing()
        || event.ctrl_key()
        || event.alt_key()
        || event.meta_key()
    {
        return true;
    }
    let found = |element: Option<Element>| element.is_some();
    let fields = "input:not([type=checkbox]), textarea, select, [contenteditable]";
    let target = event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok());
    target.is_some_and(|target| found(target.closest(fields).ok().flatten()))
        || found(document().query_selector("dialog[open]").ok().flatten())
}

fn press(desk: Desk, event: &KeyboardEvent) {
    // Some keyboards need Shift for digits, so the key itself counts too.
    let code = event.code();
    let digit = code.strip_prefix("Digit").filter(|_| !event.shift_key());
    let key = event.key().to_lowercase();
    let board = desk.link.board.get_untracked();
    let Some(board) = board else {
        return;
    };
    match key.as_str() {
        "?" => desk.help.set(true),
        "l" => desk.leaving.set(true),
        // The rest isn't on the screen during the final reveal.
        _ if board.reveal.is_some() => return,
        "g" if !matches!(board.phase, Phase::Setup | Phase::Ended) && !voting(&board) => {
            desk.ending.set(true);
        }
        "c" if !desk.content().is_none() => desk.sheets.press(Sheet::Characters),
        "o" if !desk.content().is_none() => desk.sheets.press(Sheet::of_phase(board.phase)),
        key => match digit.unwrap_or(key) {
            "1" => desk.toggle(Tab::Circle),
            "2" => desk.toggle(Tab::Game),
            "4" => desk.toggle(Tab::Mutators),
            "5" if board.phase == Phase::Setup => {
                if untrack(|| desk.picks()) == Some(Picking::Characters) {
                    desk.hide();
                } else {
                    desk.show(Tab::Characters);
                    desk.picking.set(Some(Picking::Characters));
                }
            }
            "5" => desk.sheets.press(Sheet::Characters),
            _ => return,
        },
    }
    event.prevent_default();
}

/// What every key does, and a way to switch them off.
#[component]
pub fn Help() -> impl IntoView {
    let desk: Desk = expect_context();
    let wanted = desk.shortcuts;
    let switch = move |event| {
        let on = event_target_checked(&event);
        wanted.set(on);
        if let Some(storage) = storage() {
            let _ = storage.set_item(STORED, if on { "on" } else { "off" });
        }
    };
    view! {
        <Ask open=desk.help close=move |()| desk.help.set(false) label="Keyboard shortcuts">
            <h2>"Keyboard shortcuts"</h2>
            <dl class="keys">
                {KEYS
                    .into_iter()
                    .map(|(key, what)| {
                        view! {
                            <dt><kbd>{key}</kbd></dt>
                            <dd>{what}</dd>
                        }
                    })
                    .collect_view()}
            </dl>
            <label class="check">
                <input type="checkbox" prop:checked=wanted on:change=switch/>
                <span>"Use these shortcuts in this browser"</span>
            </label>
            <div class="actions">
                <button type="button" on:click=move |_| desk.help.set(false)>"Done"</button>
            </div>
        </Ask>
    }
}

/// One key shouldn't be enough to walk out.
#[component]
pub fn Leaving() -> impl IntoView {
    let desk: Desk = expect_context();
    view! {
        <Ask open=desk.leaving close=move |()| desk.leaving.set(false) label="Leave the room">
            <h2>"Leave the room?"</h2>
            <p>"It stays for 15 minutes. If you aren't back by then, it is deleted."</p>
            <div class="actions">
                <button type="button" on:click=|_| api::load("/")>"Leave"</button>
                <button type="button" class="quiet" on:click=move |_| desk.leaving.set(false)>
                    "Stay"
                </button>
            </div>
        </Ask>
    }
}
