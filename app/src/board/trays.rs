//! On the left of the circle: this game's bluffs and mutators as tokens, and what
//! people write. Each has a tray with its name on the edge, and they open and close
//! on their own.

use leptos::html::{Div, Section};
use leptos::prelude::*;
use lots_types::sessions::content::TypeKind;

use super::actions::{Abilities, has_abilities};
use super::desk::{Desk, Picking, Tab, in_sentence};
use super::faces::Printed;
use super::floating::Floating;
use super::keys::{self, Action};
use super::motion::linger;
use super::seen::Kind;
use super::slide::{Panel, Slides};
use super::{chat, voice};

/// Only there while this game has something for them.
#[component]
pub fn Trays() -> impl IntoView {
    let desk: Desk = expect_context();
    let sheets = desk.sheets;
    let all = NodeRef::<Div>::new();
    expect_context::<Slides>().watch(all);
    let bluffs = Memo::new(move |_| desk.has_bluffs());
    let mutators = desk.part(|board| !board.mutators.is_empty());
    let how_many = desk.part(|board| board.mutators.len());
    // The first one comes in and the last one goes, rather than at once.
    let mutators_shown = linger(mutators.into());
    let going = Signal::derive(move || !mutators.get());
    Effect::new(move |before: Option<bool>| {
        let now = bluffs.get();
        // They are the next thing to choose once everyone has a character.
        if now && before == Some(false) && desk.runs() {
            sheets.offer(sheets.bluffs);
        }
        now
    });
    // Later ones start out closed again.
    Effect::new(move |_| {
        if !bluffs.get() {
            sheets.bluffs.set(false);
        }
        if !mutators.get() {
            sheets.mutators.set(false);
        }
    });
    let voices = desk.voice.is_there();
    view! {
            <div class="trays" node_ref=all role="group" aria-label="This game">
                <Show when=move || bluffs.get()>
                    <Tray name="Bluffs" open=sheets.bluffs>
                        <Bluffs/>
                    </Tray>
                </Show>
                <Show when=move || mutators_shown.get()>
                    <Tray
                        name="Mutators"
                        label=desk.terms().mutators().to_string()
                        open=sheets.mutators
                        class="arrives"
                        count=how_many
                        going
                    >
                        <Mutators/>
                    </Tray>
                </Show>
                <Show when=move || voices.get()>
                    <Voices/>
                </Show>
                // Always there, so that it doesn't come and go with the people. At
                // a table, people talk there.
                <Show when=move || !desk.in_person()>
                    <Texts/>
                </Show>
            </div>
    }
}

#[component]
fn Voices() -> impl IntoView {
    let desk: Desk = expect_context();
    let waiting = voice::waiting(desk);
    view! {
        <Tray name="Rooms" open=desk.sheets.voices class="text voice" waiting>
            <voice::VoicePane/>
        </Tray>
    }
}

#[component]
fn Texts() -> impl IntoView {
    let desk: Desk = expect_context();
    let waiting = chat::waiting(desk);
    view! {
        <Tray name="Text" open=desk.texts.open class="text" waiting>
            <chat::TextPane/>
        </Tray>
    }
}

#[component]
fn Tray(
    name: &'static str,
    /// What it is called, if the pack calls it something else.
    #[prop(optional, into)]
    label: Option<String>,
    open: RwSignal<bool>,
    #[prop(optional)] class: &'static str,
    /// How many things in it are new.
    #[prop(optional, into)]
    waiting: Signal<usize>,
    #[prop(optional)] key: Option<Action>,
    /// How many there are, beside its name.
    #[prop(optional, into)]
    count: Option<Signal<usize>>,
    /// Whether it is on its way out.
    #[prop(optional, into)]
    going: Signal<bool>,
    children: ChildrenFn,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let hint = move || key.and_then(|key| keys::hint(desk, key));
    let children = StoredValue::new(children);
    let label = label.unwrap_or_else(|| name.to_string());
    let (whole, inside) = (NodeRef::<Div>::new(), NodeRef::<Section>::new());
    let slides: Slides = expect_context();
    slides.watch(whole);
    // Dragging its name takes it out of its place, open.
    let float = desk.floats.tray(name);
    let out = Memo::new(move |_| float.is_out());
    Effect::new(move |before: Option<bool>| {
        let now = out.get();
        if now && before == Some(false) {
            open.set(true);
        }
        now
    });
    let take_out = move |event: leptos::ev::PointerEvent| {
        let from = whole.get_untracked().map(|whole| {
            let element: &leptos::web_sys::Element = &whole;
            element.clone()
        });
        float.drag_out(&event, from);
    };
    let in_place = {
        let label = label.clone();
        move || {
            let label = label.clone();
            view! {
                <div
                    class=format!("tray {class}")
                    class:open=open
                    class:going=move || going.get()
                    data-tray=name
                    node_ref=whole
                >
                    <span class="shape"></span>
                    <button
                        type="button"
                        aria-expanded=move || open.get().to_string()
                        aria-keyshortcuts=hint
                        on:pointerdown=take_out
                        on:click=move |_| {
                            if !float.was_dragged() {
                                desk.sheets.toggle(open);
                            }
                        }
                    >
                        <span>
                            {label.clone()}
                            {count.map(|count| view! { <small class="count" aria-hidden="true">{count}</small> })}
                        </span>
                        <chat::Count count=waiting/>
                        {move || hint().map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })}
                    </button>
                    <Show when=move || open.get()>
                        {slides.away(Panel::Tray(name.into()), inside)}
                        <section aria-label=label.clone() node_ref=inside>{children.with_value(|children| children())}</section>
                    </Show>
                </div>
            }
        }
    };
    let title = label.clone();
    view! {
        <Show when=move || !out.get()>{in_place.clone()}</Show>
        <Floating
            float
            title=title.clone()
            class=format!("tray tray-window {class}")
            press=Callback::new(move |()| open.update(|open| *open = !*open))
            open=open
        >
            <section aria-label=label.clone()>{children.with_value(|children| children())}</section>
        </Floating>
    }
}

/// What a player is told that nobody has. On a player's own screen, they write
/// down what they were told. Choosing happens in place of the circle.
#[component]
fn Bluffs() -> impl IntoView {
    let desk: Desk = expect_context();
    let bluffs = desk.part(|board| board.bluffs.clone());
    // A player notes as many as any game can have.
    let wanted = Memo::new(move |_| {
        if desk.kind() == Kind::Player {
            desk.content().most_bluffs() as usize
        } else {
            desk.board().bluffs_wanted as usize
        }
    });
    let fixed = Signal::derive(move || desk.kind() == Kind::Watcher || desk.runs() && desk.ended());
    // Each token is one bluff, and choosing it changes only that one.
    let select = move |place: usize| {
        desk.chosen.set(None);
        desk.picking.set(Some(Picking::Bluff(place)));
    };
    let token = move |(place, id)| {
        view! { <Token id does="change this bluff" fixed press=move || select(place)/> }
    };
    let tokens = move || {
        let bluffs = bluffs.get().into_iter().enumerate();
        bluffs.map(token).collect_view()
    };
    let missing = move || {
        let missing = wanted.get().saturating_sub(bluffs.with(Vec::len));
        let first = bluffs.with(Vec::len);
        let empty = move |place: usize| {
            view! {
                <button
                    type="button"
                    class="disc empty"
                    disabled=fixed
                    aria-label="Choose a bluff"
                    on:click=move |_| select(first + place)
                >
                    <span aria-hidden="true">{move || (!fixed.get()).then_some("+")}</span>
                </button>
            }
        };
        (0..missing).map(empty).collect_view()
    };
    view! {
        <ul>{tokens}</ul>
        {missing}
    }
}

/// The mutators in play, by type. A storyteller changes them in the controls,
/// which have their text. Everyone else reads it here.
#[component]
fn Mutators() -> impl IntoView {
    let desk: Desk = expect_context();
    let here = desk.part(|board| board.mutators.clone());
    let reading = RwSignal::new(None::<String>);
    let changes = Memo::new(move |_| desk.runs());
    let ordered = move || {
        let character_types = desk.character_types(TypeKind::Mutator).into_iter();
        let characters = character_types.flat_map(|(_, characters)| characters);
        here.with(|here| {
            characters
                .map(|character| character.id)
                .filter(|id| here.contains(id))
                .collect::<Vec<_>>()
        })
    };
    let token = move |id: String| {
        let own = id.clone();
        let points = has_abilities(desk, &id);
        let press = move || {
            // One that does something from here offers it, beside changing them.
            if changes.get_untracked() && !points {
                desk.show(Tab::Mutators);
            } else {
                let again = reading.get_untracked().as_ref() == Some(&own);
                reading.set((!again).then(|| own.clone()));
            }
        };
        let does = if changes.get() && !points {
            format!("change {}", in_sentence(desk.terms().mutators()))
        } else {
            "what it does".to_string()
        };
        view! { <Token id does press/> }
    };
    let text = move || {
        let id = reading.get()?;
        let content = desk.content();
        let character = content.character(&id)?;
        let runs = changes.get();
        here.with(|here| here.contains(&id)).then(|| {
            view! {
                <p>
                    <strong>{character.name.clone()}</strong>
                    " "
                    {character.ability.clone()}
                </p>
                {runs
                    .then(|| {
                        let done = move |()| reading.set(None);
                        view! {
                            <div class="actions">
                                <Abilities character=Some(id.clone()) done/>
                                <button
                                    type="button"
                                    class="quiet"
                                    on:click=move |_| {
                                        reading.set(None);
                                        desk.show(Tab::Mutators);
                                    }
                                >
                                    {format!("Change {}", in_sentence(desk.terms().mutators()))}
                                </button>
                            </div>
                        }
                    })}
            }
        })
    };
    view! {
        <ul>{move || ordered().into_iter().map(token).collect_view()}</ul>
        <div role="status">{text}</div>
    }
}

/// A character that is in nobody's seat.
#[component]
fn Token(
    id: String,
    /// What pressing it is for.
    #[prop(into)]
    does: String,
    #[prop(optional)] fixed: Signal<bool>,
    press: impl Fn() + 'static,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let character = content.character(&id)?.clone();
    let character_type = content.type_of(&id);
    let color = character_type.map(|character_type| character_type.color.clone());
    let about = match character_type {
        Some(character_type) if character_type.kind == TypeKind::Mutator => {
            format!("{}: {}", character_type.name, character.ability)
        }
        _ => character.ability.clone(),
    };
    let name = character.name.clone();
    Some(view! {
        <li>
            <button
                type="button"
                class="disc"
                disabled=fixed
                title=about
                aria-label=format!("{name}, {does}")
                style:--type=super::look::tint(color)
                on:click=move |_| press()
            >
                <Printed character/>
            </button>
        </li>
    })
}
