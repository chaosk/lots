//! The cameras of a chat outside the circle, side by side: a location, a private
//! chat by day, or a night chat. It can be made small, to see the board as well.

use std::collections::BTreeSet;

use leptos::prelude::*;
use leptos::web_sys::Element;
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::devices::OwnPicture;
use super::pictures::{Shown, Still, Theirs, shown};
use super::{Voice, part};
use crate::board::art::{Eyes, Icon, Small};
use crate::board::desk::Desk;
use crate::board::faces::TokenOf;
use crate::board::floating::Floating;
use crate::board::motion;

/// Where this person talks outside the circle, and who else is there.
#[derive(Clone, Debug, Default, PartialEq)]
struct Chat {
    title: String,
    /// With their seats, if they have any.
    people: Vec<(Uuid, String, Option<Uuid>)>,
}

fn chat(voice: Voice) -> Memo<Option<Chat>> {
    let talking = part(voice.link, |talking| Some(talking.clone()));
    Memo::new(move |_| {
        let private = voice.private.get();
        talking.with(|talking| {
            let talking = talking.as_ref()?;
            let me = talking.you.id;
            let named = |who: Uuid| {
                let mut people = talking.people.iter();
                let found = people.find(|one| one.id == who);
                let name = found.map(|one| one.name.clone()).unwrap_or_default();
                (who, name, found.and_then(|one| one.seat))
            };
            if private {
                let mut nights = talking.you.nights.iter();
                let night = nights.find(|chat| chat.has(me))?;
                let mut people = vec![named(night.player)];
                people.extend(night.tellers.iter().map(|who| named(*who)));
                return Some(Chat {
                    title: "Night chat".into(),
                    people,
                });
            }
            let at = talking.you.at?;
            let mut places = talking.places.iter();
            let place = places.find(|place| place.id == at)?;
            let people = talking.people.iter().filter(|one| one.at == Some(at));
            Some(Chat {
                title: place.name.clone().unwrap_or_else(|| "Private chat".into()),
                people: people
                    .map(|one| (one.id, one.name.clone(), one.seat))
                    .collect(),
            })
        })
    })
}

#[component]
pub fn Gallery() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let chat = chat(voice);
    let small = move || voice.kept.with(|kept| kept.small_gallery);
    let turn = move |_: leptos::ev::MouseEvent| {
        motion::transition(move || {
            voice
                .kept
                .update(|kept| kept.small_gallery = !kept.small_gallery);
            voice.kept.with_untracked(super::kept::Kept::write);
        });
    };
    // It stays a moment while it goes, with what it last showed.
    let there = Memo::new(move |_| !desk.link.is_copy && chat.with(Option::is_some));
    let shown = motion::linger(there.into());
    let chat = motion::last(move || chat.get());
    // While they are large, their tokens' details open beside them.
    Effect::new(move |_| {
        let large = there.get() && !small();
        let seats = chat.with(|chat| {
            let people = chat.iter().flat_map(|chat| chat.people.iter());
            people
                .filter_map(|(_, _, seat)| *seat)
                .collect::<BTreeSet<_>>()
        });
        voice
            .in_gallery
            .set(if large { seats } else { BTreeSet::new() });
    });
    on_cleanup(move || {
        voice.in_gallery.try_set(BTreeSet::new());
    });
    let title = move || {
        chat.with(|chat| {
            chat.as_ref()
                .map(|chat| chat.title.clone())
                .unwrap_or_default()
        })
    };
    let people = move || {
        chat.with(|chat| {
            chat.as_ref()
                .map(|chat| chat.people.clone())
                .unwrap_or_default()
        })
    };
    let count = move || chat.with(|chat| chat.as_ref().map_or(0, |chat| chat.people.len()));
    // Small, it can be taken out and put anywhere.
    let float = desk.floats.gallery;
    let out = Memo::new(move |_| small() && float.is_out());
    let tiles = move || {
        view! {
            <ul>
                <For each=people key=Clone::clone let:((who, name, seat))>
                    <Tile voice who name seat/>
                </For>
            </ul>
        }
    };
    let section = NodeRef::<leptos::html::Section>::new();
    let larger = move || {
        motion::transition(move || {
            voice.kept.update(|kept| kept.small_gallery = false);
            voice.kept.with_untracked(super::kept::Kept::write);
        });
    };
    view! {
        <Show when=move || shown.get() && small()>
            <Floating
                float
                title=Signal::derive(title)
                class="gallery-window"
                press=Callback::new(move |()| larger())
            >
                // A press on it makes it large again, as in its place.
                <section
                    class="gallery small floated"
                    aria-label=title
                    style:--count=move || count().to_string()
                    on:click=move |event: leptos::ev::MouseEvent| {
                        if !on_something(&event) {
                            larger();
                        }
                    }
                >
                    {tiles()}
                </section>
            </Floating>
        </Show>
        <Show when=move || shown.get() && !out.get()>
            <div class="gallery-over">
            // A press anywhere on it, other than on what can be pressed, makes it
            // smaller or larger. The button does the same from the keyboard.
            <section
                class:going=move || !there.get()
                class="gallery"
                class:small=small
                aria-label=title
                style:--count=move || count().to_string()
                node_ref=section
                on:click=move |event: leptos::ev::MouseEvent| {
                    if float.was_dragged() {
                        return;
                    }
                    if !on_something(&event) {
                        turn(event);
                    }
                }
            >
                <header on:pointerdown=move |event| {
                    // Only the small one moves.
                    if small() {
                        let from = section.get_untracked().map(|section| {
                            let element: &Element = &section;
                            element.clone()
                        });
                        float.drag_out(&event, from);
                    }
                }>
                    <h2>{title}</h2>
                    <button
                        type="button"
                        class="quiet"
                        aria-expanded=move || (!small()).to_string()
                        on:click=turn
                    >
                        {move || if small() { "Larger" } else { "Smaller" }}
                    </button>
                </header>
                {tiles()}
            </section>
            </div>
        </Show>
    }
}

/// Whether a press is on something that does something of its own.
fn on_something(event: &leptos::ev::MouseEvent) -> bool {
    let target = event
        .target()
        .and_then(|one| one.dyn_into::<Element>().ok());
    let pressable = "button, a, input, textarea, .seat, .popover, .reminders, dialog";
    target
        .and_then(|target| target.closest(pressable).ok().flatten())
        .is_some()
}

#[component]
fn Tile(voice: Voice, who: Uuid, name: String, seat: Option<Uuid>) -> impl IntoView {
    let desk: Desk = expect_context();
    // Players' are by their seat; storytellers have none, and bring their own.
    let pronouns = desk.part(move |board| match seat {
        Some(seat) => board.pronouns.get(&seat).cloned(),
        None => board
            .storytellers
            .iter()
            .find(|one| one.id == who)?
            .pronouns
            .clone(),
    });
    let named = move || match pronouns.get() {
        Some(pronouns) => format!("{name} ({pronouns})"),
        None => name.clone(),
    };
    let someone = Memo::new(move |_| Some(who));
    let shown = shown(voice, someone);
    let speaks = voice.speaks(someone);
    let loud = voice.loudness(someone);
    view! {
        <li class:speaking=move || speaks.get() style:--loud=move || loud.get()>
            {move || match shown.get() {
                Shown::Own => view! { <OwnPicture/> }.into_any(),
                Shown::Theirs(who) => view! { <Theirs who/> }.into_any(),
                Shown::Nobody => {
                    view! { <Still who=someone><Small icon=Icon::Person/></Still> }.into_any()
                }
            }}
            <span class="name">{named}</span>
            {match seat {
                Some(seat) => view! { <TokenOf seat/> }.into_any(),
                // Without a seat, they run the game.
                None => {
                    view! {
                        <span class="teller-badge" role="img" aria-label="Storyteller">
                            <Eyes/>
                        </span>
                    }
                        .into_any()
                }
            }}
        </li>
    }
}
