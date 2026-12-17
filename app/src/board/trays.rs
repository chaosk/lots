//! On the left of the circle: this game's bluffs and mutators as tokens, and what
//! people write. Each has a tray with its name on the edge, and they open and close
//! on their own.

use leptos::html::{Div, Section};
use leptos::prelude::*;
use lots_types::sessions::content::TeamKind;

use super::chat;
use super::desk::{Desk, Picking, Tab};
use super::faces::Printed;
use super::night;
use super::seen::Kind;
use super::slide::{Panel, Slides};

/// Only there while this game has something for them.
#[component]
pub fn Trays() -> impl IntoView {
    let desk: Desk = expect_context();
    let sheets = desk.sheets;
    let all = NodeRef::<Div>::new();
    expect_context::<Slides>().watch(all);
    let bluffs = Memo::new(move |_| desk.has_bluffs());
    let mutators = desk.part(|board| !board.mutators.is_empty());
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
    let texts = Memo::new(move |_| chat::is_there(desk));
    let letters = Memo::new(move |_| desk.sees_all() && night::is_there(desk));
    Effect::new(move |_| {
        if !letters.get() {
            desk.letters.open.set(false);
        }
    });
    view! {
        <Show when=move || {
            bluffs.get() || mutators.get() || texts.get() || letters.get()
        }>
            <div class="trays" node_ref=all role="group" aria-label="This game">
                <Show when=move || bluffs.get()>
                    <Tray name="Bluffs" open=sheets.bluffs>
                        <Bluffs/>
                    </Tray>
                </Show>
                <Show when=move || mutators.get()>
                    <Tray name="Mutators" open=sheets.mutators>
                        <Mutators/>
                    </Tray>
                </Show>
                <Show when=move || texts.get()>
                    <Texts/>
                </Show>
                <Show when=move || letters.get()>
                    <Letters/>
                </Show>
            </div>
        </Show>
    }
}

#[component]
fn Texts() -> impl IntoView {
    let desk: Desk = expect_context();
    let waiting = chat::waiting(desk);
    view! {
        <Tray name="Text" open=desk.texts.open class="text" waiting key="T">
            <chat::TextPane/>
        </Tray>
    }
}

#[component]
fn Letters() -> impl IntoView {
    let desk: Desk = expect_context();
    let waiting = night::waiting(desk);
    view! {
        <Tray name="Night messages" open=desk.letters.open class="text letters" waiting key="M">
            <night::NightPane/>
        </Tray>
    }
}

#[component]
fn Tray(
    name: &'static str,
    open: RwSignal<bool>,
    #[prop(optional)] class: &'static str,
    /// How many things in it are new.
    #[prop(optional, into)]
    waiting: Signal<usize>,
    #[prop(optional)] key: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let hint = move || (!key.is_empty() && desk.shortcuts.get()).then_some(key);
    let children = StoredValue::new(children);
    let (whole, inside) = (NodeRef::<Div>::new(), NodeRef::<Section>::new());
    let slides: Slides = expect_context();
    slides.watch(whole);
    view! {
        <div class=format!("tray {class}") class:open=open data-tray=name node_ref=whole>
            <span class="shape"></span>
            <button
                type="button"
                aria-expanded=move || open.get().to_string()
                aria-keyshortcuts=hint
                on:click=move |_| desk.sheets.toggle(open)
            >
                <span>{name}</span>
                <chat::Count count=waiting/>
                {move || hint().map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })}
            </button>
            <Show when=move || open.get()>
                {slides.away(Panel::Tray(name.into()), inside)}
                <section aria-label=name node_ref=inside>{children.with_value(|children| children())}</section>
            </Show>
        </div>
    }
}

/// What a player is told that nobody has. On a player's own screen, they write
/// down what they were told. Choosing happens in place of the circle.
#[component]
fn Bluffs() -> impl IntoView {
    let desk: Desk = expect_context();
    let bluffs = desk.part(|board| board.bluffs.clone());
    let wanted = desk.part(|board| board.bluffs_wanted as usize);
    let fixed = Signal::derive(move || desk.kind == Kind::Watcher || desk.runs() && desk.ended());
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
    let changes = Memo::new(move |_| desk.runs() && !desk.ended());
    let ordered = move || {
        let teams = desk.teams(TeamKind::Mutator).into_iter();
        let characters = teams.flat_map(|(_, characters)| characters);
        here.with(|here| {
            characters
                .map(|character| character.id)
                .filter(|id| here.contains(id))
                .collect::<Vec<_>>()
        })
    };
    let token = move |id: String| {
        let own = id.clone();
        let press = move || {
            if changes.get_untracked() {
                desk.show(Tab::Mutators);
            } else {
                let again = reading.get_untracked().as_ref() == Some(&own);
                reading.set((!again).then(|| own.clone()));
            }
        };
        let does = if changes.get() {
            "change mutators"
        } else {
            "what it does"
        };
        view! { <Token id does press/> }
    };
    let text = move || {
        let id = reading.get()?;
        let content = desk.content();
        let character = content.character(&id)?;
        here.with(|here| here.contains(&id)).then(|| {
            view! {
                <p>
                    <strong>{character.name.clone()}</strong>
                    " "
                    {character.ability.clone()}
                </p>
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
    does: &'static str,
    #[prop(optional)] fixed: Signal<bool>,
    press: impl Fn() + 'static,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let character = content.character(&id)?.clone();
    let team = content.team_of(&id);
    let color = team.map(|team| team.color.clone());
    let about = match team {
        Some(team) if team.kind == TeamKind::Mutator => {
            format!("{}: {}", team.name, character.ability)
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
                style:--team=color
                on:click=move |_| press()
            >
                <Printed character/>
            </button>
        </li>
    })
}
