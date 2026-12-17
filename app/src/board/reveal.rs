//! The final reveal, on the board itself: every token turns over, and a
//! storyteller turns them back one by one. Others may be looking at this screen,
//! so it shows only what has been revealed, besides a storyteller's own peeks.

use std::time::Duration;

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::Side;
use lots_types::sessions::game::Change;
use lots_types::sessions::view::Board;
use uuid::Uuid;

use super::day::Winner;
use super::desk::{Desk, find, revealing, side_name};
use super::dialogs::Ask;
use super::faces::unusual_side;

/// Between one token and the next, when everyone left is revealed.
const PACE: Duration = Duration::from_millis(1100);

/// Whether a seat has been revealed, while the final reveal is open.
pub fn shown(board: &Board, seat: Uuid) -> Option<bool> {
    let reveal = board.reveal.as_ref().filter(|_| revealing(board))?;
    Some(reveal.seats.contains(&seat))
}

/// The character someone played as, when they turned out to be another one.
pub fn played_as(desk: Desk, id: Uuid) -> Option<String> {
    let board = desk.board();
    let played = board.played_as.get(&id)?;
    Some(desk.character_name(played))
}

/// A seat in words during the reveal.
pub fn describe(desk: Desk, id: Uuid, shown: bool) -> String {
    let name = desk.name(id);
    if !shown {
        return if desk.runs() {
            format!("Reveal {name}")
        } else {
            format!("{name}, not revealed yet")
        };
    }
    let board = desk.board();
    let seat = find(&board, id);
    let character = seat.and_then(|seat| seat.character.as_ref());
    let character = character.map(|character| desk.character_name(character));
    let side = seat.and_then(|seat| unusual_side(desk, seat));
    let mut said = vec![name, character.unwrap_or_else(|| "no character".into())];
    said.extend(side.map(|side| side_name(side).to_lowercase()));
    said.extend(played_as(desk, id).map(|played| format!("played as {played}")));
    said.join(", ")
}

/// What has happened in front of this person's eyes. Someone who comes back in the
/// middle of the reveal sees how it stands, without any of it happening again.
#[derive(Clone, Copy)]
pub struct Watched {
    before: StoredValue<Vec<Uuid>>,
    /// Whether the pointer has moved since the reveal began. Until then, nobody
    /// means to peek at the token that happens to be under it.
    moved: RwSignal<bool>,
}

/// How far the pointer goes when someone means it, in pixels.
const MEANT: f64 = 12.0;

impl Watched {
    pub fn new(desk: Desk) -> Self {
        let board = untrack(|| desk.board());
        let reveal = board.reveal.as_ref().filter(|_| revealing(&board));
        let watched = Self {
            before: StoredValue::new(reveal.map(|r| r.seats.clone()).unwrap_or_default()),
            moved: RwSignal::new(false),
        };
        let open = desk.part(revealing);
        // Where the pointer is, and where it was when the reveal began.
        let pointer = StoredValue::new((0.0_f64, 0.0_f64));
        let start = StoredValue::new(None::<(f64, f64)>);
        let moving = window_event_listener(leptos::ev::pointermove, move |event| {
            let now = (f64::from(event.client_x()), f64::from(event.client_y()));
            pointer.set_value(now);
            let far = |from: (f64, f64)| (now.0 - from.0).hypot(now.1 - from.1) > MEANT;
            if !watched.moved.get_untracked() && start.get_value().is_some_and(far) {
                watched.moved.set(true);
            }
        });
        on_cleanup(move || moving.remove());
        Effect::new(move |_| {
            let open = open.get();
            start.set_value(open.then(|| pointer.get_value()));
            watched.moved.set(false);
            if !open {
                watched.before.set_value(Vec::new());
            }
        });
        watched
    }
}

/// How a seat looks during the reveal.
pub fn class(desk: Desk, watched: Watched, id: Uuid, shown: bool) -> String {
    let board = desk.board();
    let seat = find(&board, id);
    let dead = seat.is_some_and(|seat| match seat.unannounced {
        Some(secret) => secret == Change::Return,
        None => seat.dead,
    });
    let runs = desk.runs();
    let is = [
        (
            "own",
            desk.you().own.as_ref().is_some_and(|own| own.seat == id),
        ),
        ("dead", dead),
        ("traveller", seat.is_some_and(|seat| seat.traveller)),
        // Pressing it does nothing.
        ("still", !runs || shown),
        ("covered", !shown),
        ("peeks", !shown && runs),
        ("near", watched.moved.get()),
        (
            "fresh",
            shown && watched.before.with_value(|before| !before.contains(&id)),
        ),
    ];
    let is = is.into_iter().filter(|(_, is)| *is).map(|(name, _)| name);
    is.collect::<Vec<_>>().join(" ")
}

/// In the middle of the circle: which side won, once that is revealed.
#[component]
pub fn Finale() -> impl IntoView {
    let desk: Desk = expect_context();
    let waits = desk.part(|board| {
        board
            .reveal
            .as_ref()
            .is_some_and(|one| one.winner.is_none())
    });
    view! {
        <div class="state finale" role="status">
            <Winner/>
            <Show when=move || waits.get() && desk.runs()>
                <small>"Select a seat to reveal it"</small>
            </Show>
        </div>
    }
}

/// What a storyteller does in the reveal, in the bar.
#[component]
pub fn Steps() -> impl IntoView {
    let desk: Desk = expect_context();
    let winner = desk.part(|board| board.reveal.as_ref().and_then(|reveal| reveal.winner));
    // Those left, clockwise from the top.
    let left = desk.part(|board| {
        let seats = board.seats.iter().map(|seat| seat.id);
        let left = seats.filter(|id| shown(board, *id) == Some(false));
        left.collect::<Vec<_>>()
    });
    let pacing = RwSignal::new(None::<IntervalHandle>);
    let stop = move || {
        if let Some(Some(handle)) = pacing.try_update(Option::take) {
            handle.clear();
        }
    };
    on_cleanup(stop);
    Effect::new(move |_| {
        if left.with(Vec::is_empty) || !desk.live() {
            stop();
        }
    });
    let next = move || {
        if let Some(seat) = left.with_untracked(|left| left.first().copied()) {
            desk.send(Command::RevealSeat { seat });
        }
    };
    let everyone = move |_| {
        if pacing.with_untracked(Option::is_some) {
            return stop();
        }
        next();
        pacing.set(set_interval_with_handle(next, PACE).ok());
    };
    view! {
        <h1 class="unseen">"The final reveal"</h1>
        <Show when=move || desk.runs()>
            <button
                type="button"
                disabled=move || winner.get().is_some()
                on:click=move |_| desk.send(Command::RevealWinner)
            >
                "Reveal the winner"
            </button>
        <button
            type="button"
            class="quiet pace"
            disabled=move || left.with(Vec::is_empty)
            on:click=everyone
        >
            {move || if pacing.with(Option::is_some) { "Pause" } else { "Reveal everyone" }}
        </button>
        <button
            type="button"
            class="quiet"
            title="Shows everyone who is left, and ends the game"
            on:click=move |_| desk.send(Command::FinishReveal)
        >
            "End game"
        </button>
        <button
            type="button"
            class="quiet"
            aria-label="Cancel the reveal"
            on:click=move |_| desk.send(Command::CancelReveal)
        >
            "Cancel"
        </button>
    </Show>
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
