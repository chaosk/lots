//! Changing who sits in the circle.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;

use super::desk::{Desk, voting};

#[component]
pub fn People() -> impl IntoView {
    let desk: Desk = expect_context();
    let voting = desk.part(voting);
    let empty = desk.part(|board| board.seats.is_empty());
    // For a moment after the first night began by mistake.
    let can_set_up = Memo::new(move |_| !voting.get() && desk.way_back() == Some(Phase::Setup));
    let few = desk.part(|board| board.seats.iter().filter(|seat| seat.is_named()).count() < 2);
    view! {
        <h2>"The circle"</h2>
        <Show
            when=move || !voting.get()
            fallback=|| view! { <p class="note">"The circle can't change while a vote is open."</p> }
        >
            <p class="note">"Select a seat to name or move it, and drag seats to move them."</p>
            <div class="actions">
                <button type="button" on:click=move |_| desk.send(Command::AddEmptySeat)>
                    "Add a seat"
                </button>
                <button
                    type="button"
                    class="quiet"
                    disabled=few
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
        <h3>"The game"</h3>
        <p class="note">
            "Clearing the board goes back to before the game: no characters, deaths, reminder tokens or \
             votes. Everyone keeps their seat."
        </p>
        <div class="actions">
            <Show when=move || can_set_up.get()>
                <button
                    type="button"
                    class="quiet"
                    on:click=move |_| desk.send(Command::GoBack)
                >
                    "Back to setting up"
                </button>
            </Show>
            <button
                type="button"
                class="danger"
                on:click=move |_| desk.send(Command::StartAnotherGame)
            >
                "Clear the board"
            </button>
        </div>
    }
}
