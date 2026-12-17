//! The blocks that night messages and replies are made of. Storytellers see a
//! message drawn by the same code as whoever it is for.

use leptos::prelude::*;
use lots_types::sessions::content::TeamKind;
use lots_types::sessions::messages::Block;
use uuid::Uuid;

use super::copy::Drawn;
use super::desk::{Desk, side_name, side_value};
use super::faces::Printed;
use super::fields::{Choose, Options};

#[component]
pub fn Blocks(blocks: Vec<Block>) -> impl IntoView {
    let desk: Desk = expect_context();
    let blocks = blocks.into_iter().map(|block| draw(desk, block));
    view! { <div class="blocks">{blocks.collect_view()}</div> }
}

fn draw(desk: Desk, block: Block) -> AnyView {
    match block {
        Block::Text { text } => view! { <p>{text}</p> }.into_any(),
        Block::Side { side } => {
            let class = format!("big {}", side_value(Some(side)));
            view! { <strong class=class>{side_name(side)}</strong> }.into_any()
        }
        Block::YesNo { yes } => {
            view! { <strong class="big">{if yes { "Yes" } else { "No" }}</strong> }.into_any()
        }
        Block::Understood => view! { <strong class="big">"Understood"</strong> }.into_any(),
        Block::Number { number } => view! { <strong class="big">{number}</strong> }.into_any(),
        Block::Players { seats } => {
            let seats = seats.into_iter();
            let names = seats.map(|seat| view! { <li>{move || desk.name(seat)}</li> });
            view! { <ul class="names">{names.collect_view()}</ul> }.into_any()
        }
        Block::Characters { characters } => {
            let tokens = characters.into_iter().map(|id| {
                view! {
                    <li>
                        <Token id/>
                    </li>
                }
            });
            view! { <ul class="tokens">{tokens.collect_view()}</ul> }.into_any()
        }
        Block::Board { board } => view! { <Drawn board/> }.into_any(),
    }
}

/// A character to look at.
#[component]
pub fn Token(id: String) -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let character = content.character(&id)?.clone();
    let color = content.team_of(&id).map(|team| team.color.clone());
    Some(view! {
        <span class="disc" style:--team=color>
            <Printed character/>
        </span>
    })
}

/// Any number of these can be on.
#[component]
pub fn Chips(
    label: &'static str,
    #[prop(into)] all: Signal<Options>,
    #[prop(into)] on: Signal<Vec<String>>,
    #[prop(into)] change: Callback<Vec<String>>,
) -> impl IntoView {
    let chip = move |(id, name): (String, String)| {
        let own = id.clone();
        let is_on = move || on.with(|on| on.contains(&own)).to_string();
        let press = move |_| {
            let mut now = on.get_untracked();
            match now.iter().position(|other| *other == id) {
                Some(at) => drop(now.remove(at)),
                None => now.push(id.clone()),
            }
            change.run(now);
        };
        view! {
            <button type="button" aria-pressed=is_on on:click=press>
                {name}
            </button>
        }
    };
    view! {
        <div class="chips" role="group" aria-label=label>
            <For each=move || all.get() key=Clone::clone children=chip/>
        </div>
    }
}

/// Players of this game, as many as fit the answer.
#[component]
pub fn PlayerChips(
    #[prop(into)] chosen: Signal<Vec<Uuid>>,
    #[prop(into)] change: Callback<Vec<Uuid>>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let people = desk.people();
    let pick = move |on: Vec<String>| change.run(ids(&on));
    view! {
        <Chips
            label="Players"
            all=Signal::derive(move || super::fields::options(people.get()))
            on=Signal::derive(move || names(&chosen.get()))
            change=pick
        />
    }
}

pub fn names(seats: &[Uuid]) -> Vec<String> {
    seats.iter().map(Uuid::to_string).collect()
}

pub fn ids(seats: &[String]) -> Vec<Uuid> {
    seats.iter().filter_map(|seat| seat.parse().ok()).collect()
}

/// Characters of this script, one after the other.
#[component]
pub fn CharacterPicks(
    #[prop(into)] chosen: Signal<Vec<String>>,
    #[prop(into)] change: Callback<Vec<String>>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let others = move || {
        let chosen = chosen.get();
        let mut all = on_script(desk);
        all.retain(|(id, _)| !chosen.contains(id));
        all
    };
    let add = move |id: String| {
        let mut now = chosen.get_untracked();
        now.push(id);
        change.run(now);
    };
    let remove = move |id: &str| {
        let mut now = chosen.get_untracked();
        now.retain(|other| other != id);
        change.run(now);
    };
    view! {
        <div class="chips" role="group" aria-label="Characters">
            <For each=move || chosen.get() key=Clone::clone let(id)>
                {
                    let name = desk.character_name(&id);
                    view! {
                        <button
                            type="button"
                            class="on"
                            aria-label=format!("Remove {name}")
                            on:click=move |_| remove(&id)
                        >
                            {name.clone()}
                            " ×"
                        </button>
                    }
                }
            </For>
        </div>
        <Choose
            prompt="Add a character"
            label="Add a character"
            options=Signal::derive(others)
            choose=add
        />
    }
}

/// The characters that people can have here, a team at a time.
fn on_script(desk: Desk) -> Options {
    let board = desk.board();
    let in_play = |id: &String| {
        let mut seats = board.seats.iter();
        seats.any(|seat| seat.character.as_ref() == Some(id))
    };
    let players = desk.teams(TeamKind::Player).into_iter();
    let teams = players.chain(desk.teams(TeamKind::Traveller));
    let characters = teams.flat_map(|(_, characters)| characters);
    characters
        .filter(|character| character.on_script || in_play(&character.id))
        .map(|character| (character.id, character.name))
        .collect()
}

/// One of two or more words, or none.
#[component]
pub fn Either<T: Copy + PartialEq + Send + Sync + 'static>(
    label: &'static str,
    all: &'static [(T, &'static str)],
    #[prop(into)] on: Signal<Option<T>>,
    #[prop(into)] change: Callback<Option<T>>,
) -> impl IntoView {
    let word = move |(value, name): &(T, &'static str)| {
        let value = *value;
        let is_on = move || on.get() == Some(value);
        view! {
            <button
                type="button"
                aria-pressed=move || is_on().to_string()
                on:click=move |_| change.run((!untrack(is_on)).then_some(value))
            >
                {*name}
            </button>
        }
    };
    view! {
        <div class="chips" role="group" aria-label=label>
            {all.iter().map(word).collect_view()}
        </div>
    }
}
