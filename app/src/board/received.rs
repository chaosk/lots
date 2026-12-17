//! Night messages on a player's screen: a button in the middle of the circle when
//! one comes, and all of tonight's in a dialog, with a way to answer. By day they
//! are gone.

use std::collections::BTreeSet;

use leptos::html::{H2, Input};
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::messages::{Block, LONGEST_TEXT, Received};
use uuid::Uuid;

use super::blocks::{Blocks, CharacterPicks, Either, PlayerChips};
use super::chat::Count;
use super::desk::Desk;
use super::dialogs::Ask;
use super::link::Sending;
use crate::pages::typed;

/// Tonight's messages to this player.
fn received(desk: Desk) -> Memo<Vec<Received>> {
    Memo::new(move |_| desk.you().messages.clone())
}

fn unopened(desk: Desk) -> Memo<usize> {
    let received = received(desk);
    Memo::new(move |_| received.with(|all| all.iter().filter(|message| !message.opened).count()))
}

/// In the middle of the circle, for as long as a message is unopened. It makes no
/// sound, which others in the room could hear.
#[component]
pub fn Notice() -> impl IntoView {
    let desk: Desk = expect_context();
    let unopened = unopened(desk);
    let words = move || match unopened.get() {
        0 => None,
        1 => Some("Message from the storyteller".to_string()),
        count => Some(format!("{count} messages from the storyteller")),
    };
    view! {
        <Show when=move || { unopened.get() > 0 }>
            <button type="button" class="raise" on:click=move |_| desk.letters.reading.set(true)>
                {words}
            </button>
        </Show>
        <span class="unseen" role="status">{words}</span>
    }
}

/// In the bar, to read tonight's messages again.
#[component]
pub fn Again() -> impl IntoView {
    let desk: Desk = expect_context();
    let received = received(desk);
    let count = unopened(desk);
    view! {
        <Show when=move || received.with(|all| !all.is_empty())>
            <button
                type="button"
                class="quiet"
                aria-keyshortcuts=move || desk.shortcuts.get().then_some("M")
                on:click=move |_| desk.letters.reading.set(true)
            >
                "Night messages"
                <Count count/>
                <Show when=move || desk.shortcuts.get()>
                    <kbd aria-hidden="true">"M"</kbd>
                </Show>
            </button>
        </Show>
    }
}

/// Every message of tonight, the newest first.
#[component]
pub fn Reading() -> impl IntoView {
    let desk: Desk = expect_context();
    let open = desk.letters.reading;
    let received = received(desk);
    // They go when the night ends, and this with them.
    Effect::new(move |_| {
        if received.with(Vec::is_empty) {
            open.set(false);
        }
    });
    // Having it on the screen is opening it.
    let told = StoredValue::new(BTreeSet::new());
    Effect::new(move |_| {
        let shown = open.get() && desk.live();
        let unopened = received.get().into_iter().filter(|one| !one.opened);
        for message in unopened.filter(|_| shown) {
            if told.try_update_value(|told| told.insert(message.id)) == Some(true) {
                desk.send(Command::OpenMessage {
                    message: message.id,
                });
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
        <Ask open close=move |()| open.set(false) label="Night messages" plain=true>
            <Messages received/>
        </Ask>
    }
}

#[component]
fn Messages(received: Memo<Vec<Received>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let title = NodeRef::<H2>::new();
    Effect::new(move |_| {
        if let Some(title) = title.get() {
            let _ = title.focus();
        }
    });
    let newest = Memo::new(move |_| received.with(|all| all.last().map(|message| message.id)));
    let all = move || received.get().into_iter().rev().collect::<Vec<_>>();
    view! {
        <div class="received">
            <h2 node_ref=title tabindex="-1">"Night messages"</h2>
            <p class="trouble" role="alert">{move || desk.link.refused.get()}</p>
                <For each=all key=|message| message.id let(message)>
                    {
                        let id = message.id;
                        let last = newest.get_untracked() == Some(id);
                        let replies = Memo::new(move |_| {
                            received.with(|all| {
                                let own = all.iter().find(|one| one.id == id);
                                own.map(|one| one.replies.clone()).unwrap_or_default()
                            })
                        });
                        view! {
                            <article>
                                <Blocks blocks=message.blocks/>
                                {move || {
                                    let replies = replies.get().into_iter();
                                    replies
                                        .map(|blocks| {
                                            view! {
                                                <div class="reply">
                                                    <span class="note">"You replied"</span>
                                                    <Blocks blocks/>
                                                </div>
                                            }
                                        })
                                        .collect_view()
                                }}
                                <details open=last>
                                    <summary>"Reply"</summary>
                                    <Reply message=id/>
                                </details>
                            </article>
                        }
                    }
                </For>
        </div>
    }
}

/// Everything a player can answer with, alone or together. Nothing says what fits.
#[component]
fn Reply(message: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let understood = RwSignal::new(None::<()>);
    let yes = RwSignal::new(None::<bool>);
    let seats = RwSignal::new(Vec::<Uuid>::new());
    let characters = RwSignal::new(Vec::<String>::new());
    let written = RwSignal::new(false);
    let text = NodeRef::<Input>::new();
    let sending = Sending::new(desk.link, move || {
        understood.set(None);
        yes.set(None);
        seats.set(Vec::new());
        characters.set(Vec::new());
        written.set(false);
        if let Some(field) = text.get_untracked() {
            field.set_value("");
        }
    });
    let nothing = move || {
        understood.get().is_none()
            && yes.get().is_none()
            && seats.with(Vec::is_empty)
            && characters.with(Vec::is_empty)
            && !written.get()
    };
    let send = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if untrack(nothing) || untrack(move || sending.is_waiting()) {
            return;
        }
        let mut blocks = Vec::new();
        blocks.extend(understood.get_untracked().map(|()| Block::Understood));
        blocks.extend(yes.get_untracked().map(|yes| Block::YesNo { yes }));
        let players = seats.get_untracked();
        if !players.is_empty() {
            blocks.push(Block::Players { seats: players });
        }
        let named = characters.get_untracked();
        if !named.is_empty() {
            blocks.push(Block::Characters { characters: named });
        }
        let text = typed(text).trim().to_string();
        if !text.is_empty() {
            blocks.push(Block::Text { text });
        }
        sending.send(Command::ReplyToMessage { message, blocks });
    };
    view! {
        <form on:submit=send>
            <div class="words">
                <Either label="Acknowledge" all=&[((), "Understood")] on=understood change=move |on| understood.set(on)/>
                <Either label="Yes or no" all=&[(true, "Yes"), (false, "No")] on=yes change=move |on| yes.set(on)/>
            </div>
            <PlayerChips chosen=seats change=move |now| seats.set(now)/>
            <CharacterPicks chosen=characters change=move |now| characters.set(now)/>
            <div class="row">
                <input
                    node_ref=text
                    aria-label="Reply"
                    placeholder="Something else"
                    autocomplete="off"
                    maxlength=LONGEST_TEXT.to_string()
                    on:input=move |_| written.set(!typed(text).trim().is_empty())
                />
                <button type="submit" disabled=move || nothing() || sending.is_waiting() || !desk.live()>
                    "Send"
                </button>
            </div>
        </form>
    }
}
