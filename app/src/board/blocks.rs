//! The parts that night messages and replies are made of. Storytellers see a
//! message drawn by the same code as whoever it is for.

use leptos::prelude::*;
use lots_types::sessions::content::{Character, Side};
use lots_types::sessions::messages::{Block, Look};

use super::art::{Die, Icon, Small};
use super::copy::Drawn;
use super::desk::{Desk, find, side_value};
use super::faces::Picture;

/// Everything in a message. What was prepared starts a line, and what follows it
/// stays with it. While it is being written, pressing a part takes it out.
#[component]
pub fn Blocks(
    blocks: Vec<Block>,
    #[prop(optional, into)] take_out: Option<Callback<usize>>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let mut lines: Vec<Vec<AnyView>> = Vec::new();
    let blocks = blocks.into_iter().enumerate();
    let blocks = blocks.flat_map(|(at, block)| singly(block).into_iter().map(move |one| (at, one)));
    for (at, block) in blocks {
        let starts = matches!(block, Block::Phrase { .. } | Block::Board { .. });
        let drawn = part(desk, block, take_out.map(|take_out| (at, take_out)));
        match lines.last_mut().filter(|_| !starts) {
            Some(line) => line.push(drawn),
            None => lines.push(vec![drawn]),
        }
    }
    let lines = lines.into_iter().map(|line| {
        view! { <div class="parts">{line}</div> }
    });
    view! { <div class="blocks">{lines.collect_view()}</div> }
}

/// Every player and character has a tile of their own, however they were sent.
fn singly(block: Block) -> Vec<Block> {
    match block {
        Block::Players { seats } => {
            let seats = seats.into_iter();
            seats
                .map(|seat| Block::Players { seats: vec![seat] })
                .collect()
        }
        Block::Characters { characters } => {
            let characters = characters.into_iter();
            let one = |id| Block::Characters {
                characters: vec![id],
            };
            characters.map(one).collect()
        }
        other => vec![other],
    }
}

fn part(desk: Desk, block: Block, take_out: Option<(usize, Callback<usize>)>) -> AnyView {
    let small = |icon| view! { <Small icon/> }.into_any();
    let (class, color, picture, text) = match block {
        Block::Text { text } => ("", None, small(Icon::Bubble), said(text)),
        Block::Phrase { text, look } => {
            let picture = look.picture.map(|picture| small(Icon::Shown(picture)));
            let picture = picture.unwrap_or_else(|| ().into_any());
            ("phrase", look.color, picture, said(text))
        }
        Block::Side { side } => {
            let icon = match side {
                Side::Good => Icon::ThumbUp,
                Side::Evil => Icon::ThumbDown,
            };
            let name = said(desk.side_name(side));
            (side_value(Some(side)), None, small(icon), name)
        }
        Block::YesNo { yes: true } => ("", None, small(Icon::Yes), said("Yes".into())),
        Block::YesNo { yes: false } => ("", None, small(Icon::No), said("No".into())),
        Block::Understood => ("", None, small(Icon::ThumbUp), said("Understood".into())),
        Block::Direction { clockwise: true } => {
            ("", None, small(Icon::Clockwise), said("Clockwise".into()))
        }
        Block::Direction { clockwise: false } => (
            "",
            None,
            small(Icon::Anticlockwise),
            said("Anticlockwise".into()),
        ),
        Block::Number { number } => {
            let die = view! { <Die number/> }.into_any();
            ("", None, die, said(number.to_string()))
        }
        Block::Players { seats } => {
            // Storytellers know whose side each is on. Players only think so.
            let side = seats.first().filter(|_| desk.sees_all()).and_then(|seat| {
                let board = untrack(|| desk.board());
                let seat = find(&board, *seat)?;
                let character = seat.character.as_ref();
                let usual = || desk.content().side_of(character?);
                seat.alignment.or_else(usual)
            });
            let names = move || {
                let names: Vec<String> = seats.iter().map(|seat| desk.name(*seat)).collect();
                names.join(", ")
            };
            let names = Signal::derive(names);
            (side_value(side), None, small(Icon::Person), names)
        }
        Block::Characters { characters } => {
            let content = desk.content();
            let first = characters.first();
            let character_type = first.and_then(|id| content.type_of(id));
            let color = character_type.map(|character_type| character_type.color.clone());
            let first = first.and_then(|id| content.character(id)).cloned();
            let picture = match first.filter(|first| first.image.is_some()) {
                Some(character) => pictured(character),
                None => small(Icon::Mask),
            };
            let names: Vec<String> = characters
                .iter()
                .map(|id| desk.character_name(id))
                .collect();
            ("named", color, picture, said(names.join(", ")))
        }
        Block::Board { board } => {
            if take_out.is_none() {
                return view! { <Drawn board/> }.into_any();
            }
            let words = said("Copy of the board".into());
            ("", None, small(Icon::Ring), words)
        }
    };
    let class = format!("part {class}");
    match take_out {
        Some((at, take_out)) => view! {
            <button
                type="button"
                class=class
                style:--look=super::look::tint(color)
                title="Take it out"
                on:click=move |_| take_out.run(at)
            >
                {picture}
                <span>{move || text.get()}</span>
                <span class="unseen">", take it out"</span>
            </button>
        }
        .into_any(),
        None => view! {
            <span class=class style:--look=super::look::tint(color)>
                {picture}
                <span>{move || text.get()}</span>
            </span>
        }
        .into_any(),
    }
}

fn said(text: String) -> Signal<String> {
    Signal::stored(text)
}

fn pictured(character: Character) -> AnyView {
    let character = Signal::stored(Some((character, String::new())));
    view! {
        <span class="part-picture">
            <Picture character/>
        </span>
    }
    .into_any()
}

/// A message that is ready, to press. Without a picture of its own it has that of
/// the character it goes with.
#[component]
pub fn Card(
    look: Look,
    name: String,
    #[prop(into)] character: Option<Character>,
    press: impl Fn() + 'static,
) -> impl IntoView {
    let picture = match (look.picture, character) {
        (Some(picture), _) => view! { <Small icon=Icon::Shown(picture)/> }.into_any(),
        (None, Some(character)) if character.image.is_some() => pictured(character),
        (None, _) => view! { <Small icon=Icon::Bubble/> }.into_any(),
    };
    view! {
        <button type="button" class="prepared" style:--look=super::look::tint(look.color) on:click=move |_| press()>
            {picture}
            <span>{name}</span>
        </button>
    }
}
