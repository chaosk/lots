//! The cameras of a chat outside the circle, side by side: a location, a private
//! chat by day, or a night chat. It can be made small, to see the board as well.

use std::collections::BTreeSet;

use leptos::prelude::*;
use uuid::Uuid;

use super::devices::OwnPicture;
use super::pictures::{Shown, Theirs, shown};
use super::{Voice, part};
use crate::board::art::{Eyes, Icon, Small};
use crate::board::desk::Desk;
use crate::board::faces::TokenOf;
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
    let turn = move |_| {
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
    view! {
        <Show when=move || shown.get()>
            <div class="gallery-over">
            <section class:going=move || !there.get() class="gallery" class:small=small aria-label=title style:--count=move || count().to_string()>
                <header>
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
                <ul>
                    <For each=people key=Clone::clone let:((who, name, seat))>
                        <Tile voice who name seat/>
                    </For>
                </ul>
            </section>
            </div>
        </Show>
    }
}

#[component]
fn Tile(voice: Voice, who: Uuid, name: String, seat: Option<Uuid>) -> impl IntoView {
    let desk: Desk = expect_context();
    let pronouns = desk.part(move |board| board.pronouns.get(&seat?).cloned());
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
                Shown::Nobody => view! { <Small icon=Icon::Person/> }.into_any(),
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
