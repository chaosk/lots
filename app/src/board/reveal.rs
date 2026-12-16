//! The final reveal. Others may be looking at this screen, so it shows only
//! what has been revealed.

use leptos::prelude::*;
use lots_types::sessions::command::{Command, Warning};
use lots_types::sessions::content::Side;
use lots_types::sessions::game::Phase;
use uuid::Uuid;

use super::circle::Circle;
use super::desk::{Desk, find, side_name};
use super::dialogs::Ask;
use super::faces::{Lost, Picture, longest};
use super::files::FilesPanel;
use super::notices::Notices;
use super::sheets::ChatColumn;
use super::{Bar, Refused};

#[component]
pub fn RevealScreen() -> impl IntoView {
    let desk: Desk = expect_context();
    let order = desk.part(|board| board.seats.iter().map(|seat| seat.id).collect::<Vec<_>>());
    let shown = desk.part(|board| {
        let reveal = board.reveal.as_ref();
        reveal
            .map(|reveal| reveal.seats.clone())
            .unwrap_or_default()
    });
    let winner = desk.part(|board| board.reveal.as_ref().and_then(|reveal| reveal.winner));
    let ended = desk.part(|board| board.phase == Phase::Ended);
    let is_shown = move |seat: Uuid| shown.with(|shown| shown.contains(&seat));
    let pick = move |seat: Uuid| {
        if desk.runs()
            && !ended.get_untracked()
            && !shown.with_untracked(|shown| shown.contains(&seat))
        {
            desk.send(Command::RevealSeat { seat });
        }
    };
    let character_of = move |seat: Uuid| {
        let board = desk.board();
        let character = find(&board, seat)?.character.clone()?;
        let content = desk.content();
        let color = content.team_of(&character).map(|team| team.color.clone());
        Some((
            content.character(&character)?.clone(),
            color.unwrap_or_default(),
        ))
    };
    let label = move |seat: Uuid| {
        let name = desk.name(seat);
        match character_of(seat).filter(|_| is_shown(seat)) {
            Some((character, _)) => format!("{name}, {}", character.name),
            None if is_shown(seat) => format!("{name}, no character"),
            None if desk.runs() => format!("Reveal {name}"),
            None => format!("{name}, not revealed yet"),
        }
    };
    let face = move |seat: Uuid| {
        let character = Memo::new(move |_| is_shown(seat).then(|| character_of(seat)).flatten());
        let side = move || {
            let board = desk.board();
            let side = find(&board, seat)?.alignment?;
            is_shown(seat).then(|| side_name(side))
        };
        let title = move || match character.get() {
            Some((character, _)) => character.name,
            None if is_shown(seat) => String::new(),
            None => "?".into(),
        };
        view! {
            <span class="disc" style:--team=move || character.get().map(|(_, color)| color)>
                <Picture character/>
                <span class="character" style:--longest=move || longest(&title())>
                    {title}
                </span>
            </span>
            <span class="player">{move || desk.name(seat)}</span>
            <span class="badges">
                {move || side().map(|side| view! { <span class="tag side">{side}</span> })}
            </span>
        }
        .into_any()
    };
    let lost = move || !desk.live();
    // There is nothing left to lose, so nothing to ask.
    let again = move |_| {
        desk.link
            .insist(Command::StartAnotherGame, vec![Warning::ClearsGame]);
    };
    let everyone = move || shown.with(Vec::len) == order.with(Vec::len);
    view! {
            <Bar>
                <h1>{move || if ended.get() { "The game has ended" } else { "The final reveal" }}</h1>
                <Show when=move || desk.runs() && !ended.get()>
                    <button
                        type="button"
                        disabled=move || winner.get().is_some()
                        on:click=move |_| desk.send(Command::RevealWinner)
                    >
                        "Reveal the winner"
                    </button>
                    <button
                        type="button"
                        class="quiet"
                        on:click=move |_| desk.send(Command::FinishReveal)
                    >
                        {move || {
                            if everyone() { "End the game" } else { "Show everything and end the game" }
                        }}
                    </button>
                    <button
                        type="button"
                        class="quiet"
                        on:click=move |_| desk.send(Command::CancelReveal)
                    >
                        "Cancel the reveal"
                    </button>
                </Show>
            </Bar>
        <Show when=move || desk.runs() && ended.get()>
            <aside class="side" aria-label="Play again">
                <h2>"Play again"</h2>
                <p>"Everyone keeps their seat and name."</p>
                <div class="actions">
                    <button type="button" disabled=move || !desk.live() on:click=again>
                        "Start another game"
                    </button>
                    <a class="button quiet" href="/">"Back to your sessions"</a>
                </div>
                <details>
                    <summary>"With other files"</summary>
                    <FilesPanel/>
                </details>
            </aside>
        </Show>
        <section class="stage" class:whole=move || !(desk.runs() && ended.get()) aria-label="The final reveal">
            <div class="notices">
                <Refused/>
                <Notices/>
            </div>
            <Circle
                seats=order.into()
                editing=Signal::derive(|| false)
                pick
                land=|_| {}
                face
                label
                name=move |seat| desk.name(seat)
                class=move |seat| if is_shown(seat) { String::new() } else { "hidden".into() }
                chosen=Signal::derive(|| None)
            >
                <div class="state" role="status">
                    {move || match winner.get() {
                        Some(side) => {
                            view! {
                                <strong class="winner">{side_name(side)}</strong>
                                <span>"has won"</span>
                            }
                                .into_any()
                        }
                        None => {
                            view! {
                                <strong>"Who was who?"</strong>
                                {desk.runs().then(|| view! { <small>"Select a seat to reveal it"</small> })}
                            }
                                .into_any()
                        }
                    }}
                </div>
            </Circle>
            <div class:standing=lost class:lost=lost>
                <Lost/>
            </div>
        </section>
        {(!desk.plays()).then(|| view! { <ChatColumn/> })}
    }
}

/// Which side won comes first, and stays hidden until it is revealed.
#[component]
pub fn Ending() -> impl IntoView {
    let desk: Desk = expect_context();
    let won = move |winner: Side| {
        view! {
            <button
                type="button"
                disabled=move || !desk.live()
                on:click=move |_| {
                    desk.ending.set(false);
                    desk.chosen.set(None);
                    desk.send(Command::StartReveal { winner });
                }
            >
                {format!("{} won", side_name(winner))}
            </button>
        }
    };
    view! {
        <Ask open=desk.ending close=move |()| desk.ending.set(false) label="End the game">
            <h2>"Which side won?"</h2>
            <p>
                "This starts the final reveal. The winner stays hidden until you reveal it, and \
                 you can cancel until the end."
            </p>
            <div class="actions">
                {won(Side::Good)} {won(Side::Evil)}
                <button type="button" class="quiet" on:click=move |_| desk.ending.set(false)>
                    "Keep playing"
                </button>
            </div>
        </Ask>
    }
}
