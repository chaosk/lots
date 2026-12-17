//! Night messages on a player's screen. One that comes is there at once, with a way
//! to answer. Tonight's can be read again until the night ends.

use std::collections::BTreeSet;

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::messages::{Block, Received};

use super::compose::{Compose, PickCharacter, Step, send};
use super::desk::Desk;
use super::dialogs::Ask;
use super::night::{Leave, Line, Lines, Title};

/// Tonight's messages to this player.
fn received(desk: Desk) -> Memo<Vec<Received>> {
    Memo::new(move |_| desk.you().messages.clone())
}

/// In the bar, to read tonight's messages again.
#[component]
pub fn Again() -> impl IntoView {
    let desk: Desk = expect_context();
    let received = received(desk);
    view! {
        <Show when=move || received.with(|all| !all.is_empty())>
            <button
                type="button"
                class="quiet"
                on:click=move |_| super::night::read(desk)
            >
                "Night messages"
            </button>
        </Show>
    }
}

#[component]
pub fn Reading() -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let received = received(desk);
    let own = desk.own_seat();
    let unopened = Memo::new(move |_| {
        let unopened = received.get().into_iter().filter(|one| !one.opened);
        unopened.map(|one| one.id).collect::<Vec<_>>()
    });
    // It makes no sound, which others in the room could hear.
    Effect::new(move |_| {
        let new = unopened.with(|unopened| !unopened.is_empty());
        if let Some(own) = own.get().filter(|_| new)
            && writing.about.get_untracked().is_none()
        {
            desk.chosen.set(None);
            writing.open(own);
        }
    });
    // They go when the night ends, and this with them.
    Effect::new(move |_| {
        if received.with(Vec::is_empty) {
            writing.close();
        }
    });
    // Having it on the screen is opening it.
    let told = StoredValue::new(BTreeSet::new());
    Effect::new(move |_| {
        let shown = writing.shows() && desk.live();
        for message in unopened.get().into_iter().filter(|_| shown) {
            if told.try_update_value(|told| told.insert(message)) == Some(true) {
                desk.send(Command::OpenMessage { message });
            }
        }
    });
    // Those sent while there was no connection weren't said.
    Effect::new(move |_| {
        if !desk.live() {
            told.update_value(BTreeSet::clear);
        }
    });
    view! {
        <Ask
            open=Signal::derive(move || writing.shows())
            close=move |()| writing.close()
            label="Night messages"
        >
            <Messages received/>
        </Ask>
    }
}

#[component]
fn Messages(received: Memo<Vec<Received>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    // They come in order, each with its answers.
    let lines = Memo::new(move |_| {
        let mut lines = Vec::new();
        for message in received.get() {
            let replies = message.replies.into_iter().map(|blocks| (false, blocks));
            let all = std::iter::once((true, message.blocks)).chain(replies);
            for (at, (received, blocks)) in all.enumerate() {
                lines.push(Line {
                    id: (message.id, at),
                    at: lines.len() as i64,
                    night: None,
                    received,
                    blocks,
                    notes: Vec::new(),
                });
            }
        }
        lines
    });
    // An answer goes with the newest message, whatever it is about.
    let reply = Callback::new(move |mut blocks: Vec<Block>| {
        let newest = received.with_untracked(|all| all.last().map(|message| message.id));
        if blocks.is_empty() {
            blocks.push(Block::Understood);
        }
        if let Some(message) = newest {
            send(desk, Command::ReplyToMessage { message, blocks });
        }
    });
    move || match writing.step.get() {
        Step::Character => view! { <PickCharacter/> }.into_any(),
        _ => view! {
            <div class="wake mine">
                <header>
                    <Title>"Night messages"</Title>
                    <Leave/>
                </header>
                <Lines lines/>
                <Compose send=reply/>
                <p class="trouble" role="alert">{move || desk.link.refused.get()}</p>
            </div>
        }
        .into_any(),
    }
}
