//! What is open on the board, kept for this browser tab so that reloading the page
//! brings it back. Only for this session's page: another one starts closed.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use super::desk::{Desk, Picking, Tab};
use super::sheets::Sheet;

#[derive(Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Open {
    town: bool,
    tab: Option<Tab>,
    sheet: Option<Sheet>,
    wide: bool,
    bluffs: bool,
    mutators: bool,
    voices: bool,
    texts: bool,
    history: bool,
    /// Another game is being set up over one that has ended.
    again: bool,
}

thread_local! {
    /// The pages whose board was opened since this page was loaded. The board is
    /// built again when files arrive, and then shows what suits them instead.
    static OPENED: std::cell::RefCell<std::collections::BTreeSet<String>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

fn key() -> String {
    let page = window().location().pathname().unwrap_or_default();
    format!("lots.open:{page}")
}

fn storage() -> Option<leptos::web_sys::Storage> {
    window().session_storage().ok().flatten()
}

/// Opens what was open before, and from then on keeps what is. Says whether
/// that is what a reload should show, rather than what suits the board.
pub fn keep(desk: Desk) -> bool {
    let reloaded = OPENED.with_borrow_mut(|opened| opened.insert(key()));
    let kept = storage().and_then(|storage| storage.get_item(&key()).ok().flatten());
    let open = kept.and_then(|kept| serde_json::from_str::<Open>(&kept).ok());
    let restored = open.is_some();
    if let Some(open) = open {
        let sheets = desk.sheets;
        desk.town.set(open.town);
        desk.tab.set(open.tab);
        if open.tab == Some(Tab::Characters) {
            desk.picking.set(Some(Picking::Characters));
        }
        sheets.right.set(open.sheet);
        sheets.wide.set(open.wide && open.sheet.is_some());
        sheets.bluffs.set(open.bluffs);
        sheets.mutators.set(open.mutators);
        sheets.voices.set(open.voices);
        sheets.texts.set(open.texts);
        desk.history.set(open.history);
        desk.again.set(open.again);
    }
    Effect::new(move |_| {
        let sheets = desk.sheets;
        let open = Open {
            town: desk.town.get(),
            tab: desk.tab.get(),
            sheet: sheets.right.get(),
            wide: sheets.wide.get(),
            bluffs: sheets.bluffs.get(),
            mutators: sheets.mutators.get(),
            voices: sheets.voices.get(),
            texts: sheets.texts.get(),
            history: desk.history.get(),
            again: desk.again.get(),
        };
        if let (Some(storage), Ok(open)) = (storage(), serde_json::to_string(&open)) {
            let _ = storage.set_item(&key(), &open);
        }
    });
    restored && reloaded
}
