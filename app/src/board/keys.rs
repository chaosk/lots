//! Hotkeys. People who play elsewhere online know most of them
//! already. Each browser can give any of them another key, or none.

use std::collections::BTreeMap;
use std::time::Duration;

use leptos::ev::KeyboardEvent;
use leptos::prelude::*;
use leptos::web_sys::{Element, EventTarget, HtmlElement, Storage};
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use lots_types::sessions::view::Board;
use wasm_bindgen::JsCast;

use super::desk::{Desk, Picking, Tab, open_vote, revealing, voting};
use super::sheets::Sheet;

/// Where a browser remembers that someone doesn't want them.
const STORED: &str = "lots-shortcuts";
/// Where it remembers the keys that someone chose instead.
const STORED_KEYS: &str = "lots-shortcut-keys";

/// What a key can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Circle,
    Rules,
    Mutators,
    Characters,
    Script,
    Town,
    NightOrder,
    Hand,
    PrivateChat,
    Back,
    Camera,
    Microphone,
    Deafen,
    Night,
    End,
    Session,
    Shortcuts,
}

/// An action, how browsers remember it, its key unless someone chose another,
/// what it does, and who has it.
pub struct Shortcut {
    pub action: Action,
    id: &'static str,
    key: Option<&'static str>,
    pub what: &'static str,
    pub group: Group,
    pub has: fn(Desk) -> bool,
}

/// Where a key belongs in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Teller,
    Player,
    Everyone,
    Voice,
}

impl Group {
    pub const ALL: [Self; 4] = [Self::Teller, Self::Player, Self::Everyone, Self::Voice];

    pub fn name(self) -> &'static str {
        match self {
            Self::Teller => "Storyteller",
            Self::Player => "Player",
            Self::Everyone => "Everyone",
            Self::Voice => "Voice",
        }
    }
}

pub const SHORTCUTS: [Shortcut; 17] = [
    Shortcut {
        action: Action::Circle,
        id: "circle",
        key: Some("1"),
        what: "Arrange the circle",
        group: Group::Teller,
        has: Desk::runs,
    },
    Shortcut {
        action: Action::Rules,
        id: "rules",
        key: Some("2"),
        what: "Rules pack and script",
        group: Group::Teller,
        has: Desk::runs,
    },
    Shortcut {
        action: Action::Mutators,
        id: "mutators",
        key: Some("4"),
        what: "Mutators",
        group: Group::Teller,
        has: Desk::runs,
    },
    Shortcut {
        action: Action::Characters,
        id: "characters",
        key: Some("5"),
        what: "Choose characters",
        group: Group::Teller,
        has: Desk::runs,
    },
    Shortcut {
        action: Action::Night,
        id: "night",
        key: Some("N"),
        what: "Next day phase",
        group: Group::Teller,
        has: Desk::runs,
    },
    Shortcut {
        action: Action::End,
        id: "end",
        key: Some("G"),
        what: "Reveal result",
        group: Group::Teller,
        has: Desk::runs,
    },
    Shortcut {
        action: Action::Hand,
        id: "hand",
        key: Some("Space"),
        what: "Raise or lower your hand",
        group: Group::Player,
        has: |desk| desk.plays() || desk.runs(),
    },
    Shortcut {
        action: Action::Script,
        id: "script",
        key: Some("C"),
        what: "Character list",
        group: Group::Everyone,
        has: |_| true,
    },
    Shortcut {
        action: Action::Town,
        id: "town",
        key: Some("T"),
        what: "Town square view",
        group: Group::Everyone,
        has: |_| true,
    },
    Shortcut {
        action: Action::NightOrder,
        id: "night-order",
        key: Some("O"),
        what: "Night order",
        group: Group::Everyone,
        has: Desk::sees_all,
    },
    Shortcut {
        action: Action::PrivateChat,
        id: "private-chat",
        key: Some("Enter"),
        what: "Request chat",
        group: Group::Everyone,
        has: |desk| desk.plays() || desk.runs(),
    },
    Shortcut {
        action: Action::Back,
        id: "back",
        key: Some("Backspace"),
        what: "Back to the circle",
        group: Group::Voice,
        has: has_voice,
    },
    Shortcut {
        action: Action::Camera,
        id: "camera",
        key: Some(","),
        what: "Toggle camera",
        group: Group::Voice,
        has: speaks,
    },
    Shortcut {
        action: Action::Microphone,
        id: "microphone",
        key: Some("."),
        what: "Toggle mic",
        group: Group::Voice,
        has: speaks,
    },
    Shortcut {
        action: Action::Deafen,
        id: "deafen",
        key: Some("D"),
        what: "Toggle deafen",
        group: Group::Voice,
        has: has_voice,
    },
    Shortcut {
        action: Action::Session,
        id: "session",
        key: Some("L"),
        what: "Leave the session",
        group: Group::Everyone,
        has: |_| true,
    },
    Shortcut {
        action: Action::Shortcuts,
        id: "shortcuts",
        key: Some("/"),
        what: "Hotkeys",
        group: Group::Everyone,
        has: |_| true,
    },
];

impl Action {
    fn shortcut(self) -> &'static Shortcut {
        let mut all = SHORTCUTS.iter();
        all.find(|one| one.action == self).unwrap_or(&SHORTCUTS[0])
    }
}

/// The keys someone chose in this browser, by action. `None` is no key at all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen(BTreeMap<String, Option<String>>);

impl Chosen {
    pub fn read() -> Self {
        let stored = storage().and_then(|storage| storage.get_item(STORED_KEYS).ok().flatten());
        let read = stored.and_then(|stored| serde_json::from_str(&stored).ok());
        Self(read.unwrap_or_default())
    }

    fn write(&self) {
        if let (Some(storage), Ok(text)) = (storage(), serde_json::to_string(&self.0)) {
            let _ = storage.set_item(STORED_KEYS, &text);
        }
    }

    fn key(&self, action: Action) -> Option<String> {
        let shortcut = action.shortcut();
        match self.0.get(shortcut.id) {
            Some(chosen) => chosen.clone(),
            None => shortcut.key.map(String::from),
        }
    }
}

/// The key for an action in this browser.
pub fn key(desk: Desk, action: Action) -> Option<String> {
    desk.keys.with(|chosen| chosen.key(action))
}

/// The key to show on a button, while shortcuts are on.
pub fn hint(desk: Desk, action: Action) -> Option<String> {
    desk.shortcuts.get().then(|| key(desk, action)).flatten()
}

/// Gives an action another key, or none. Whatever had that key before loses it.
pub fn choose(desk: Desk, action: Action, wanted: Option<String>) {
    desk.keys.update(|chosen| {
        if let Some(wanted) = &wanted {
            for other in &SHORTCUTS {
                if other.action != action && chosen.key(other.action).as_ref() == Some(wanted) {
                    chosen.0.insert(other.id.into(), None);
                }
            }
        }
        let shortcut = action.shortcut();
        if wanted.as_deref() == shortcut.key {
            chosen.0.remove(shortcut.id);
        } else {
            chosen.0.insert(shortcut.id.into(), wanted);
        }
        chosen.write();
    });
}

/// The key an action has unless someone chose another.
pub fn usual(action: Action) -> Option<String> {
    action.shortcut().key.map(String::from)
}

/// Every key as it was.
pub fn reset(desk: Desk) {
    desk.keys.update(|chosen| {
        chosen.0.clear();
        chosen.write();
    });
}

/// What a key is called here, or nothing for keys that only change others.
pub fn name_of(event: &KeyboardEvent) -> Option<String> {
    // Some keyboards need Shift for digits, so the key itself counts too.
    let code = event.code();
    if let Some(digit) = code.strip_prefix("Digit").filter(|_| !event.shift_key()) {
        return Some(digit.into());
    }
    let key = event.key();
    match key.as_str() {
        " " => Some("Space".into()),
        // With Shift it is a question mark, which other places use for the list.
        "?" => Some("/".into()),
        "Shift" | "Control" | "Alt" | "Meta" | "AltGraph" | "CapsLock" | "Tab" | "Escape"
        | "Dead" | "Unidentified" | "Process" | "Fn" => None,
        one if one.chars().count() == 1 => Some(one.to_uppercase()),
        other => Some(other.into()),
    }
}

/// Followed where something reacts to it, and read once when a key is pressed.
fn has_voice(desk: Desk) -> bool {
    let there = desk.voice.is_there();
    if leptos::reactive::graph::Observer::get().is_some() {
        there.get()
    } else {
        there.get_untracked()
    }
}

fn speaks(desk: Desk) -> bool {
    has_voice(desk) && (desk.plays() || desk.runs())
}

fn storage() -> Option<Storage> {
    window().local_storage().ok().flatten()
}

/// Whether this browser's person wants shortcuts.
pub fn wanted() -> bool {
    let stored = storage().and_then(|storage| storage.get_item(STORED).ok().flatten());
    stored.as_deref() != Some("off")
}

/// Remembers whether this browser's person wants shortcuts.
pub fn want(desk: Desk, on: bool) {
    desk.shortcuts.set(on);
    if let Some(storage) = storage() {
        let _ = storage.set_item(STORED, if on { "on" } else { "off" });
    }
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
            // Not also pressing the button that has the keyboard.
            let bound = name_of(&event).is_some_and(|name| {
                SHORTCUTS
                    .iter()
                    .any(|one| untrack(|| key(desk, one.action)).as_deref() == Some(name.as_str()))
            });
            if bound && event.key() == " " {
                event.prevent_default();
            }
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
    // Space is the hand, wherever the keyboard is.
    if event.key() == "Enter" && button.is_some() && button != clicked {
        return true;
    }
    let fields = "input:not([type=checkbox]), textarea, select, [contenteditable]";
    on_it.is_some_and(|target| found(target.closest(fields).ok().flatten()))
        || found(document().query_selector("dialog[open]").ok().flatten())
}

fn press(desk: Desk, event: &KeyboardEvent) {
    if desk.link.seen.with_untracked(Option::is_none) {
        return;
    }
    let Some(name) = name_of(event) else {
        return;
    };
    let action = untrack(|| {
        let mut all = SHORTCUTS.iter();
        all.find(|one| key(desk, one.action).as_deref() == Some(name.as_str()))
            .map(|one| one.action)
    });
    let Some(action) = action else {
        return;
    };
    let board = untrack(|| desk.board());
    let (runs, files) = (desk.runs(), !desk.content().is_none());
    match action {
        Action::Shortcuts => desk.settings.set(Some(super::settings::Pane::Shortcuts)),
        Action::Session => {
            desk.about.set(true);
            // After the dialog has put the keyboard on its first button.
            set_timeout(
                || {
                    let leave = document().query_selector("dialog[open] .leave-session");
                    if let Some(leave) = leave
                        .ok()
                        .flatten()
                        .and_then(|one| one.dyn_into::<HtmlElement>().ok())
                    {
                        let _ = leave.focus();
                    }
                },
                Duration::from_millis(50),
            );
        }
        Action::Camera if untrack(|| speaks(desk)) => desk.voice.toggle_camera(),
        Action::Microphone if untrack(|| speaks(desk)) => desk.voice.toggle_microphone(),
        Action::Deafen if untrack(|| has_voice(desk)) => desk.voice.toggle_deaf(),
        Action::Back if untrack(|| has_voice(desk)) => {
            if !desk.voice.back_to_circle() {
                return;
            }
        }
        // The rest isn't on the screen during the final reveal.
        _ if revealing(&board) => return,
        Action::Hand if desk.plays() || runs => raise(desk, &board),
        Action::PrivateChat if desk.plays() || runs => {
            desk.talking.update(|talking| *talking = !*talking);
        }
        Action::Night if runs && files && board.phase != Phase::Ended && !voting(&board) => {
            if untrack(|| desk.live()) {
                untrack(|| super::turn(desk));
            }
        }
        Action::End
            if runs && !matches!(board.phase, Phase::Setup | Phase::Ended) && !voting(&board) =>
        {
            desk.ending.set(true);
        }
        Action::Script if files => desk.sheets.press(Sheet::Characters),
        Action::Town => desk.town.update(|town| *town = !*town),
        Action::NightOrder if files && desk.sees_all() => {
            desk.sheets.press(Sheet::of_phase(board.phase))
        }
        Action::Characters if files && !runs => desk.sheets.press(Sheet::Characters),
        _ if !runs => return,
        Action::Rules => desk.toggle(Tab::Game),
        // A game that has ended stays as it is, until another is set up.
        Action::Circle | Action::Mutators | Action::Characters
            if board.phase == Phase::Ended && !desk.again.get_untracked() =>
        {
            return;
        }
        Action::Circle => desk.toggle(Tab::Circle),
        Action::Mutators => desk.toggle(Tab::Mutators),
        // Choosing them, in any phase. C is for the list of them.
        Action::Characters => {
            if untrack(|| desk.picks()) == Some(Picking::Characters) {
                desk.hide();
            } else {
                desk.show(Tab::Characters);
                desk.picking.set(Some(Picking::Characters));
            }
        }
        _ => return,
    }
    event.prevent_default();
}

/// Puts this player's hand up or down. The server knows whether that still
/// counts.
fn raise(desk: Desk, board: &Board) {
    let Some(seat) = untrack(|| desk.own_hand()) else {
        return;
    };
    // Outside a vote, it asks for attention. Storytellers don't vote.
    let vote = open_vote(board);
    if vote.is_some() && desk.runs() {
        return;
    }
    let up = vote.map_or(&board.hands, |vote| &vote.voters);
    let raised = !up.contains(&seat);
    if untrack(|| desk.live()) && !untrack(|| desk.ended()) {
        desk.send(Command::RaiseHand { raised });
    }
}
