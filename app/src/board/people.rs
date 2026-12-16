//! Changing who sits in the circle.

use leptos::prelude::*;
use lots_types::sessions::command::Command;

use super::desk::{Desk, voting};

#[component]
pub fn People() -> impl IntoView {
    let desk: Desk = expect_context();
    let voting = desk.part(voting);
    let empty = desk.part(|board| board.seats.is_empty());
    view! {
        <h2>"The circle"</h2>
        <Show
            when=move || !voting.get()
            fallback=|| view! { <p class="note">"The circle can't change while a vote is open."</p> }
        >
            <p class="note">"Select a seat to name, move or remove it."</p>
            <div class="actions">
                <button type="button" on:click=move |_| desk.send(Command::AddEmptySeat)>
                    "Add a seat"
                </button>
                <button
                    type="button"
                    class="quiet"
                    disabled=empty
                    on:click=move |_| desk.send(Command::ShuffleSeats)
                >
                    "Shuffle the seats"
                </button>
                <button
                    type="button"
                    class="danger"
                    disabled=empty
                    on:click=move |_| desk.send(Command::ClearSeats)
                >
                    "Clear all seats"
                </button>
            </div>
        </Show>
    }
}
