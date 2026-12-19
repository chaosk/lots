//! Characters that belong to nobody, and change the game for everyone.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::TeamKind;

use super::desk::Desk;
use super::faces::Picture;

#[component]
pub fn Mutators() -> impl IntoView {
    let desk: Desk = expect_context();
    let none = desk.teams(TeamKind::Mutator).is_empty();
    view! {
        <h2>{desk.terms().mutators().to_string()}</h2>
        {none.then(|| view! { <p class="note">"This script and rules pack have none."</p> })}
        <MutatorPicker/>
    }
}

/// Mutators by type. They can come and go at any time.
#[component]
pub fn MutatorPicker() -> impl IntoView {
    let desk: Desk = expect_context();
    let here = desk.part(|board| board.mutators.clone());
    desk.teams(TeamKind::Mutator)
        .into_iter()
        .map(|(team, characters)| {
            view! {
                <section class="team">
                    <h3>{team}</h3>
                    <ul class="characters">
                        {characters
                            .into_iter()
                            .map(|character| {
                                let picture = character
                                    .image
                                    .is_some()
                                    .then(|| Signal::stored(Some((character.clone(), String::new()))));
                                let id = StoredValue::new(character.id);
                                let added = Memo::new(move |_| {
                                    id.with_value(|id| here.with(|here| here.contains(id)))
                                });
                                let toggle = move |_| {
                                    let character = id.get_value();
                                    desk.send(
                                        if added.get_untracked() {
                                            Command::RemoveMutator { character }
                                        } else {
                                            Command::AddMutator { character }
                                        },
                                    );
                                };
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            class="choice"
                                            aria-pressed=move || added.get().to_string()
                                            on:click=toggle
                                        >
                                            {picture
                                                .map(|character| {
                                                    view! {
                                                        <span class="face" aria-hidden="true">
                                                            <Picture character/>
                                                        </span>
                                                    }
                                                })}
                                            <strong>{character.name}</strong>
                                            <small>{character.ability}</small>
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </section>
            }
        })
        .collect_view()
}
