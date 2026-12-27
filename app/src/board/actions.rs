//! What a character's traits let a storyteller do from it: start a pointing vote,
//! or give the dead their final votes back. They are offered where the character
//! is: on its seat, its mutator token, or a storyteller's own character.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::Trait;

use super::arrows::{StartPointingFor, time};
use super::desk::Desk;

/// Whether this character has a trait that does something from here, at any time.
pub fn has_abilities(desk: Desk, character: &str) -> bool {
    let content = desk.content();
    let found = content.character(character);
    found.is_some_and(|found| {
        found.has(|one| matches!(one, Trait::Pointing { .. } | Trait::FinalVotesBack { .. }))
    })
}

/// Everything this character offers now. `done` follows a press.
#[component]
pub fn Abilities(
    #[prop(into)] character: Signal<Option<String>>,
    #[prop(optional, into)] done: Option<Callback<()>>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    view! {
        // At a table, nobody points through the board.
        <Show when=move || !desk.in_person()>
            <StartPointingFor character done=done.unwrap_or(Callback::new(|()| ()))/>
        </Show>
        <GiveFinalVotesBack character done=done.unwrap_or(Callback::new(|()| ()))/>
    }
}

/// For storytellers, at the trait's time: every dead player has their final vote
/// again.
#[component]
fn GiveFinalVotesBack(character: Signal<Option<String>>, done: Callback<()>) -> impl IntoView {
    let desk: Desk = expect_context();
    let phase = desk.part(|board| board.phase);
    let offered = Memo::new(move |_| {
        let character = character.get()?;
        let content = desk.content();
        let found = content.character(&character)?;
        let now = time(phase.get());
        let allows =
            |one: &Trait| matches!(one, Trait::FinalVotesBack { time } if time.allows(now));
        found.has(allows).then_some(character)
    });
    let give = move |_| {
        if let Some(character) = offered.get_untracked() {
            desk.send(Command::GiveFinalVotesBack { character });
            done.run(());
        }
    };
    view! {
        <Show when=move || desk.runs() && offered.get().is_some()>
            <button type="button" class="quiet" disabled=move || !desk.live() on:click=give>
                "Give the dead their final votes back"
            </button>
        </Show>
    }
}
