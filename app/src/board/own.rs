//! A player's own screen: what they were sent, and what they think of others.
//! Nobody else ever sees it.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::TeamKind;
use uuid::Uuid;

use super::desk::{Desk, side, side_value, sides};
use super::fields::{Select, with_none};
use super::markers::Markers;

/// What a player believes about one seat, perhaps their own.
#[component]
pub fn Beliefs(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let own = desk.own_seat();
    let mine = Memo::new(move |_| own.get() == Some(id));
    let seat = desk.seat(id);
    let character =
        Memo::new(move |_| seat.with(|seat| seat.as_ref().and_then(|seat| seat.character.clone())));
    let alignment =
        Memo::new(move |_| seat.with(|seat| seat.as_ref().and_then(|seat| seat.alignment)));
    // Everyone knows what a traveller is.
    let known =
        Memo::new(move |_| seat.with(|seat| seat.as_ref().is_some_and(|seat| seat.traveller)));
    let think = move |character: Option<String>, alignment| {
        desk.send(Command::Suspect {
            seat: id,
            character,
            alignment,
        });
    };
    let set_character = move |value: String| {
        let character = (!value.is_empty()).then_some(value);
        if mine.get_untracked() {
            desk.send(Command::SetOwnCharacter { character });
        } else {
            think(character, alignment.get_untracked());
        }
    };
    let set_side = move |value: String| {
        let alignment = side(&value);
        if mine.get_untracked() {
            desk.send(Command::SetOwnAlignment { alignment });
        } else {
            let guess = character.get_untracked().filter(|_| !known.get_untracked());
            think(guess, alignment);
        }
    };
    let characters = move || {
        let now = character.get();
        let teams = desk.teams(TeamKind::Player).into_iter();
        teams
            .map(|(team, characters)| {
                let characters = characters
                    .into_iter()
                    .filter(|one| one.on_script || Some(&one.id) == now.as_ref())
                    .map(|character| (character.id, character.name));
                (team, characters.collect::<Vec<_>>())
            })
            .collect::<Vec<_>>()
    };
    let about = move || match (mine.get(), character.with(Option::is_some)) {
        (true, false) => {
            "Your character appears here once the storyteller sends it. Only you see it."
        }
        (true, true) => "Only you see this. You can change it when you learn something new.",
        (false, _) => "What do you think? Only you see it.",
    };
    view! {
        <p class="note">{about}</p>
        <div class="pairs">
            <Show when=move || !known.get()>
                <label>
                    <span>"Character"</span>
                    <Select
                        value=Signal::derive(move || character.get().unwrap_or_default())
                        change=set_character
                        options=Signal::derive(|| with_none("Not known", Vec::new()))
                        groups=Signal::derive(characters)
                    />
                </label>
            </Show>
            <label>
                <span>"Side"</span>
                <Select
                    value=Signal::derive(move || side_value(alignment.get()).to_string())
                    change=set_side
                    options=Signal::derive(sides)
                />
            </label>
        </div>
        <Markers seat=id/>
        <Show when=move || mine.get()>
            <LeaveSeat/>
        </Show>
    }
}

#[component]
pub fn LeaveSeat() -> impl IntoView {
    let desk: Desk = expect_context();
    view! {
        <button type="button" class="danger" on:click=move |_| desk.send(Command::LeaveSeat)>
            "Leave your seat"
        </button>
    }
}
