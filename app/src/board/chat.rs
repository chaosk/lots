//! What spectators and storytellers write to each other. Players don't have it,
//! and don't know about it.

use leptos::html::{Div, Input};
use leptos::prelude::*;
use lots_types::sessions::{CHAT_MAX, CHAT_SHOWN_MS, ChatMessage};

use super::desk::{Desk, time};
use super::seen::Kind;
use super::sheets::Sheet;
use crate::Person;
use crate::pages::typed;

/// What is still shown. Spectators see the last five minutes, and storytellers
/// the whole game.
pub fn shown(desk: Desk) -> Memo<Vec<ChatMessage>> {
    Memo::new(move |_| {
        let since = match desk.kind {
            Kind::Storyteller => 0,
            _ => desk.link.now.get() - CHAT_SHOWN_MS,
        };
        desk.link.chat.with(|chat| {
            let recent = chat.iter().filter(|message| message.at > since);
            recent.cloned().collect()
        })
    })
}

/// How many messages arrived since this person last looked.
pub fn unread(desk: Desk) -> Memo<usize> {
    let shown = shown(desk);
    let Person(person) = expect_context();
    let read = RwSignal::new(0_i64);
    let looking = move || desk.sheets.is_open(Sheet::Chat);
    Effect::new(move |_| {
        if looking() {
            let newest = shown.with(|shown| shown.last().map(|message| message.at));
            read.set(newest.unwrap_or_default());
        }
    });
    Memo::new(move |_| {
        let me = person.with(|me| me.as_ref().map(|me| me.id));
        let read = read.get();
        shown.with(|shown| {
            let new = |message: &&ChatMessage| message.at > read && Some(message.from) != me;
            shown.iter().filter(new).count()
        })
    })
}

#[component]
pub fn ChatSheet() -> impl IntoView {
    let desk: Desk = expect_context();
    let messages = shown(desk);
    let list = NodeRef::<Div>::new();
    let field = NodeRef::<Input>::new();
    // The newest one is at the bottom.
    Effect::new(move |_| {
        messages.track();
        if let Some(list) = list.get() {
            request_animation_frame(move || list.set_scroll_top(list.scroll_height()));
        }
    });
    let send = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let text = typed(field);
        if text.trim().is_empty() || !desk.link.state.with_untracked(|state| state.is_open()) {
            return;
        }
        desk.link.write(text);
        if let Some(field) = field.get_untracked() {
            field.set_value("");
        }
    };
    // Nobody has to type a refused message again.
    Effect::new(move |_| {
        let refused = desk.link.unsent.get();
        if let (Some((text, _)), Some(field)) = (refused, field.get())
            && field.value().is_empty()
        {
            field.set_value(&text);
        }
    });
    let about = match desk.kind {
        Kind::Storyteller => "Spectators read this, and you. Players don't have it.",
        Kind::Watcher => {
            "Others here can't see the board, so don't give anything away. Storytellers read \
             this too."
        }
        _ => {
            "For spectators. Storytellers read this too, and players don't have it. Messages \
             disappear after 5 minutes."
        }
    };
    view! {
        <div class="chat">
            <p class="note">{about}</p>
            <div class="said" node_ref=list role="log" aria-label="Messages" tabindex="0">
                <For each=move || messages.get() key=|message| message.id let(message)>
                    <p>
                        <strong>{message.name}</strong>
                        " "
                        <small>{time(message.at)}</small>
                        <span>{message.text}</span>
                    </p>
                </For>
            </div>
            <p class="trouble" role="alert">
                {move || desk.link.unsent.get().map(|(_, why)| why)}
            </p>
            <form class="row" on:submit=send>
                <input
                    node_ref=field
                    aria-label="Message"
                    placeholder="Message"
                    autocomplete="off"
                    maxlength=CHAT_MAX.to_string()
                />
                <button type="submit" disabled=move || !desk.live()>
                    "Send"
                </button>
            </form>
        </div>
    }
}
