//! Characters that belong to nobody, and change the game for everyone.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::TypeKind;

use super::desk::Desk;
use super::faces::Picture;

#[component]
pub fn Mutators() -> impl IntoView {
    let desk: Desk = expect_context();
    let none = desk.character_types(TypeKind::Mutator).is_empty();
    let query = RwSignal::new(String::new());
    view! {
        <h2>{desk.terms().mutators().to_string()}</h2>
        {none.then(|| view! { <p class="note">"This script and rules pack have none."</p> })}
        {(!none)
            .then(|| {
                view! {
                    <input
                        type="search"
                        class="find"
                        placeholder="Search"
                        aria-label=format!("Search {}", desk.terms().mutators().to_lowercase())
                        autocomplete="off"
                        prop:value=move || query.get()
                        on:input=move |event| query.set(event_target_value(&event))
                    />
                }
            })}
        <MutatorPicker query/>
    }
}

/// Mutators by type, narrowed down to those whose name or ability has what is
/// searched for. They can come and go at any time.
#[component]
pub fn MutatorPicker(#[prop(into)] query: Signal<String>) -> impl IntoView {
    let desk: Desk = expect_context();
    let here = desk.part(|board| board.mutators.clone());
    let wanted = Memo::new(move |_| query.with(|query| query.trim().to_lowercase()));
    let matches = move |text: &str| wanted.with(|wanted| text.contains(wanted.as_str()));
    let character_types = desk.character_types(TypeKind::Mutator);
    let every: Vec<String> = character_types
        .iter()
        .flat_map(|(_, characters)| characters)
        .map(|one| format!("{}\n{}", one.name, one.ability).to_lowercase())
        .collect();
    let nothing = move || !every.is_empty() && !every.iter().any(|text| matches(text));
    let character_types = character_types
        .into_iter()
        .map(|(character_type, characters)| {
            let texts: Vec<String> = characters
                .iter()
                .map(|one| format!("{}\n{}", one.name, one.ability).to_lowercase())
                .collect();
            let empty = move || !texts.iter().any(|text| matches(text));
            view! {
                <section class="character-type" hidden=empty>
                    <h3>{character_type}</h3>
                    <ul class="characters">
                        {characters
                            .into_iter()
                            .map(|character| {
                                let picture = character
                                    .image
                                    .is_some()
                                    .then(|| Signal::stored(Some((character.clone(), String::new()))));
                                let id = StoredValue::new(character.id);
                                let text = format!("{}\n{}", character.name, character.ability)
                                    .to_lowercase();
                                let hidden = move || !matches(&text);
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
                                    <li hidden=hidden>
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
        .collect_view();
    view! {
        {character_types}
        <Show when=nothing>
            <p class="note">"Nothing has that in its name or ability."</p>
        </Show>
    }
}
