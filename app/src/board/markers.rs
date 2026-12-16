//! A seat's markers, and choosing new ones.

use leptos::html::Input;
use leptos::prelude::*;
use lots_types::sessions::command::{Command, Says};
use lots_types::sessions::content::Character;
use lots_types::sessions::game::Marker;
use uuid::Uuid;

use super::desk::Desk;
use super::faces::Pin;
use super::fields::{Choose, options};
use crate::pages::typed;

#[component]
pub fn Markers(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let markers = desk.part(move |board| {
        super::desk::find(board, seat)
            .map(|seat| seat.markers.clone())
            .unwrap_or_default()
    });
    let in_play = desk.part(|board| {
        let seats = board.seats.iter().filter_map(|seat| seat.character.clone());
        seats
            .chain(board.mutators.iter().cloned())
            .collect::<Vec<_>>()
    });
    let says_it = move |says| {
        if desk.runs() {
            Command::AddMarker { seat, says }
        } else {
            Command::AddNote { seat, says }
        }
    };
    let groups = move |here: bool| {
        let (content, in_play) = (desk.content(), in_play.get());
        let characters = content.characters.iter().filter(|character| {
            !character.labels.is_empty() && character.on_script | in_play.contains(&character.id)
        });
        characters
            .filter(|character| in_play.contains(&character.id) == here)
            .map(|character| view! { <Labels says_it character=character.clone()/> })
            .collect_view()
    };
    let text = NodeRef::<Input>::new();
    let write = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let says = Says::Custom { text: typed(text) };
        desk.send(says_it(says));
        if let Some(field) = text.get_untracked() {
            field.set_value("");
        }
    };
    view! {
        <section>
            <h3>"Markers"</h3>
            <ul class="placed">
                <For each=move || markers.get() key=|marker| marker.id let(marker)>
                    <Placed seat marker/>
                </For>
            </ul>
            <div class="labels">{move || groups(true)}</div>
            <form class="row" on:submit=write>
                <input
                    node_ref=text
                    aria-label="A marker of your own"
                    placeholder="A marker of your own"
                    maxlength="100"
                    required
                />
                <button type="submit" class="quiet">"Add"</button>
            </form>
            <details>
                <summary>
                    {if desk.runs() {
                        "Markers of characters not in play"
                    } else {
                        "Markers of other characters"
                    }}
                </summary>
                <div class="labels">{move || groups(false)}</div>
            </details>
        </section>
    }
}

/// One button for everything a character's markers can say.
#[component]
fn Labels(
    says_it: impl Fn(Says) -> Command + Copy + Send + Sync + 'static,
    character: Character,
) -> impl IntoView {
    let desk: Desk = expect_context();
    character
        .labels
        .into_iter()
        .map(|label| {
            let says = Says::Character {
                character: character.id.clone(),
                label,
            };
            let shown = says.clone();
            let add = move |_| {
                desk.send(says_it(says.clone()));
            };
            view! {
                <button type="button" class="label" on:click=add>
                    <Pin says=shown/>
                </button>
            }
        })
        .collect_view()
}

#[component]
fn Placed(seat: Uuid, marker: Marker) -> impl IntoView {
    let desk: Desk = expect_context();
    let people = desk.people();
    let id = marker.id;
    let text = match &marker.says {
        Says::Character { label, .. } => label.clone(),
        Says::Custom { text } => text.clone(),
    };
    let to = move |seat: String| {
        if let Ok(seat) = seat.parse() {
            desk.send(Command::MoveMarker { marker: id, seat });
        }
    };
    let others = move || {
        let others = people.get().into_iter().filter(|(other, _)| *other != seat);
        options(others.collect())
    };
    view! {
        <li>
            <Pin says=marker.says/>
            {desk
                .runs()
                .then(|| {
                    view! {
                        <Choose
                            prompt="Move to…"
                            label=format!("Move {text} to")
                            options=Signal::derive(others)
                            choose=to
                        />
                    }
                })}
            <button
                type="button"
                class="quiet"
                aria-label=format!("Remove {text}")
                on:click=move |_| {
                    desk.send(
                        if desk.runs() {
                            Command::RemoveMarker { marker: id }
                        } else {
                            Command::RemoveNote { note: id }
                        },
                    )
                }
            >
                "Remove"
            </button>
        </li>
    }
}

/// Offered after a death at night: which character's doing was it? Skipping it is
/// fine.
#[component]
pub fn Cause(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let reminders = move || {
        let content = desk.content();
        let of = |character: &Character| {
            let labels = character.labels.iter();
            labels
                .filter(|label| content.death_reminders.contains(label))
                .map(|label| Says::Character {
                    character: character.id.clone(),
                    label: label.clone(),
                })
                .collect::<Vec<_>>()
        };
        let characters = content
            .characters
            .iter()
            .filter(|character| character.on_script);
        characters.flat_map(of).collect::<Vec<_>>()
    };
    view! {
        <Show when=move || desk.cause.get() == Some(seat) && !reminders().is_empty()>
            <section class="cause" aria-label="Cause of death">
                <h3>"What was the cause?"</h3>
                <div class="labels">
                    {move || {
                        reminders()
                            .into_iter()
                            .map(|says| {
                                let shown = says.clone();
                                let add = move |_| {
                                    desk.cause.set(None);
                                    let says = says.clone();
                                    desk.send(Command::AddMarker { seat, says });
                                };
                                view! {
                                    <button type="button" class="label" on:click=add>
                                        <Pin says=shown/>
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                    <button type="button" class="quiet" on:click=move |_| desk.cause.set(None)>
                        "Skip"
                    </button>
                </div>
            </section>
        </Show>
    }
}
