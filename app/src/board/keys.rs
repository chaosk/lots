//! Keyboard shortcuts. People who play elsewhere online know most of them
//! already.

use leptos::ev::KeyboardEvent;
use leptos::prelude::*;
use leptos::web_sys::{Element, EventTarget, Storage};
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use lots_types::sessions::view::Board;
use wasm_bindgen::JsCast;

use super::desk::{Desk, Picking, Tab, open_vote, revealing, voting};
use super::dialogs::Ask;
use super::sheets::Sheet;

/// Where a browser remembers that someone doesn't want them.
const STORED: &str = "lots-shortcuts";

/// A key, what it does, and who has it.
type Key = (&'static str, &'static str, fn(Desk) -> bool);

const KEYS: [Key; 14] = [
    (
        "1",
        "Arrange the circle. Again to hide the controls",
        Desk::runs,
    ),
    (
        "2",
        "The rules pack and script. Again to hide them",
        Desk::runs,
    ),
    ("4", "Mutators. Again to hide them", Desk::runs),
    (
        "5",
        "Choose the characters, and again for the circle. During the game, like C",
        Desk::runs,
    ),
    (
        "C",
        "The script's characters. Again for their text, and again to hide them",
        |_| true,
    ),
    (
        "O",
        "The order of tonight or the next night. Again for its text, and again to hide it",
        Desk::sees_all,
    ),
    (
        "Space",
        "Raise or lower your hand, in a vote or at any other time",
        Desk::plays,
    ),
    (
        "Enter",
        "Choose someone for a private chat. Again, or Escape, to stop",
        |desk| desk.plays() || desk.runs(),
    ),
    ("T", "Text messages. Again to hide them", |_| true),
    ("N", "Go to night, or to day", Desk::runs),
    ("M", "Night messages. Again to hide them", |desk| {
        desk.sees_all() || desk.plays()
    }),
    ("G", "End the game, once it is under way", Desk::runs),
    ("L", "The session: its code, and leaving it", |_| true),
    ("/", "This list", |_| true),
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
    // The button that was clicked last, until the keyboard moves on from it.
    let clicked = StoredValue::new_local(None::<Element>);
    let pointing = window_event_listener(leptos::ev::pointerdown, move |event| {
        clicked.set_value(event.target().and_then(button_at));
    });
    let listening = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Tab" {
            clicked.set_value(None);
        }
        let clicked = clicked.get_value();
        if desk.shortcuts.get_untracked() && !meant_for_something_else(&event, clicked) {
            press(desk, &event);
        }
    });
    on_cleanup(move || {
        pointing.remove();
        listening.remove();
    });
}

fn button_at(target: EventTarget) -> Option<Element> {
    let target = target.dyn_into::<Element>().ok()?;
    target.closest("button, a, summary, input").ok().flatten()
}

/// Typing, the browser's own shortcuts, and open questions come first.
fn meant_for_something_else(event: &KeyboardEvent, clicked: Option<Element>) -> bool {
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
    let on_it = event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok());
    // Someone who goes from button to button with the keyboard presses them with
    // it. After a click, a button only still has the focus. `:focus-visible` can't
    // tell, because any key makes it match.
    let button = event.target().and_then(button_at);
    if matches!(event.key().as_str(), " " | "Enter") && button.is_some() && button != clicked {
        return true;
    }
    let fields = "input:not([type=checkbox]), textarea, select, [contenteditable]";
    on_it.is_some_and(|target| found(target.closest(fields).ok().flatten()))
        || found(document().query_selector("dialog[open]").ok().flatten())
}

fn press(desk: Desk, event: &KeyboardEvent) {
    // Some keyboards need Shift for digits, so the key itself counts too.
    let code = event.code();
    let digit = code.strip_prefix("Digit").filter(|_| !event.shift_key());
    let key = event.key().to_lowercase();
    if desk.link.seen.with_untracked(Option::is_none) {
        return;
    }
    let board = untrack(|| desk.board());
    let (runs, files) = (desk.runs(), !desk.content().is_none());
    match key.as_str() {
        // With Shift it is a question mark, which other places use for this.
        "/" | "?" => desk.help.set(true),
        "l" => desk.about.set(true),
        "t" if untrack(|| super::chat::is_there(desk)) => desk.sheets.toggle(desk.texts.open),
        // The rest isn't on the screen during the final reveal.
        _ if revealing(&board) => return,
        " " if desk.plays() => raise(desk, &board),
        "enter" if desk.plays() || runs => desk.talking.update(|talking| *talking = !*talking),
        "n" if runs && files && board.phase != Phase::Ended && !voting(&board) => {
            if untrack(|| desk.live()) {
                untrack(|| super::turn(desk));
            }
        }
        "m" if untrack(|| super::night::is_there(desk)) => super::night::toggle(desk),
        "g" if runs && !matches!(board.phase, Phase::Setup | Phase::Ended) && !voting(&board) => {
            desk.ending.set(true);
        }
        "c" if files => desk.sheets.press(Sheet::Characters),
        "o" if files && desk.sees_all() => desk.sheets.press(Sheet::of_phase(board.phase)),
        key => match digit.unwrap_or(key) {
            "5" if files && !runs => desk.sheets.press(Sheet::Characters),
            _ if !runs => return,
            "2" => desk.toggle(Tab::Game),
            "1" | "4" if board.phase == Phase::Ended => return,
            "1" => desk.toggle(Tab::Circle),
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

/// Puts this player's hand up or down. The server knows whether that still
/// counts.
fn raise(desk: Desk, board: &Board) {
    let own = untrack(|| desk.you().own.as_ref().map(|own| own.seat));
    let Some(seat) = own else {
        return;
    };
    // Outside a vote, it asks for attention.
    let vote = open_vote(board);
    let up = vote.map_or(&board.hands, |vote| &vote.voters);
    let raised = !up.contains(&seat);
    if untrack(|| desk.live()) && !untrack(|| desk.ended()) {
        desk.send(Command::RaiseHand { raised });
    }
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
        <Ask open=desk.help close=move |()| desk.help.set(false) label="Keyboard shortcuts" plain=true>
            <h2>"Keyboard shortcuts"</h2>
            <dl class="keys">
                {KEYS
                    .into_iter()
                    .filter(|(_, _, has)| has(desk))
                    .map(|(key, what, _)| {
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
        </Ask>
    }
}
