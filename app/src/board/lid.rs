//! What storytellers press on a token itself: its top for life and death, and the
//! small mark of a dead player's final vote.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::DeadVotes;
use lots_types::sessions::game::{Change, Phase};
use uuid::Uuid;

use super::art::{Cloth, Eye, RaisedHand};
use super::desk::{Desk, find};

/// How a seat is covered. It also says what is only known to storytellers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Life {
    dead: bool,
    secret: Option<Change>,
    spent: bool,
}

fn life(desk: Desk, seat: Uuid) -> Memo<Life> {
    desk.part(move |board| {
        let seat = find(board, seat);
        seat.map(|seat| Life {
            dead: seat.dead,
            secret: seat.unannounced,
            spent: seat.final_vote_spent,
        })
        .unwrap_or_default()
    })
}

/// The cloth over a dead player's character. One that only storytellers see can
/// be seen through, and has an eye on it.
#[component]
pub fn Shroud(
    seat: Uuid,
    /// Only what everyone has been told.
    #[prop(into)]
    announced: Signal<bool>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let life = life(desk, seat);
    let life = Memo::new(move |_| {
        let life = life.get();
        match life.secret {
            Some(secret) if announced.get() => Life {
                dead: secret == Change::Return,
                secret: None,
                ..life
            },
            _ => life,
        }
    });
    view! {
        <span
            class="shroud"
            class:on=move || life.get().dead
            class:untold=move || life.get().secret.is_some()
            class:returning=move || life.get().secret == Some(Change::Return)
        >
            <Cloth/>
            <Show when=move || life.get().secret.is_some()>
                <Eye/>
            </Show>
        </span>
    }
}

/// What pressing the top of a token does now.
fn next(desk: Desk, seat: Uuid, life: Life) -> Option<(&'static str, Command)> {
    let phase = desk.board().phase;
    let by_day = match phase {
        Phase::Night { .. } => false,
        Phase::Day { .. } => true,
        Phase::Setup | Phase::Ended => return None,
    };
    Some(match (life.secret, by_day, life.dead) {
        (Some(Change::Death), true, _) => ("Announce death", Command::Announce { seat }),
        (Some(Change::Return), true, _) => ("Announce return", Command::Announce { seat }),
        (Some(Change::Death), false, _) => ("Take the death back", Command::Unmark { seat }),
        (Some(Change::Return), false, _) => ("Take the return back", Command::Unmark { seat }),
        (None, _, false) => ("Mark dead", Command::MarkDeath { seat }),
        (None, _, true) => ("Bring back to life", Command::MarkReturn { seat }),
    })
}

/// The top of a token: puts the shroud on and takes it off.
#[component]
pub fn Lid(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let life = life(desk, seat);
    let next = Memo::new(move |_| next(desk, seat, life.get()));
    let does = move || next.get().map(|(text, _)| text);
    let press = move |_| {
        let Some((_, command)) = next.get_untracked() else {
            return;
        };
        // Only what happens at night needs a reason, and only once.
        let at_night = untrack(|| matches!(desk.board().phase, Phase::Night { .. }));
        let died = at_night && !desk.link.is_copy && matches!(command, Command::MarkDeath { .. });
        desk.cause.set(died.then_some(seat));
        if died {
            desk.chosen.set(None);
        }
        desk.send(command);
    };
    view! {
        <Show when=move || next.with(Option::is_some) && !desk.arranges()>
            <button
                type="button"
                class="lid"
                disabled=move || !desk.live()
                aria-label=move || does().map(|does| format!("{does}: {}", desk.name(seat)))
                on:click=press
            >
                <span class="hint" aria-hidden="true">{does}</span>
            </button>
        </Show>
    }
}

/// Whether a dead player still has a vote, where they have just one. Storytellers
/// can switch it.
#[component]
pub fn FinalVote(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let life = life(desk, seat);
    let counts = desk.content().votes.dead == DeadVotes::Once;
    let spent = move || life.get().spent;
    let fixed = move || !desk.runs() || desk.ended() || desk.arranges();
    let press = move |_| {
        let spent = !untrack(spent);
        desk.send(Command::SetFinalVote { seat, spent });
    };
    view! {
        <Show when=move || counts && life.get().dead>
            <button
                type="button"
                class="final"
                class:spent=spent
                disabled=move || fixed() || !desk.live()
                aria-label=move || format!("Final vote of {}", desk.name(seat))
                aria-pressed=move || (!spent()).to_string()
                title=move || if spent() { "Final vote used" } else { "Final vote left" }
                on:click=press
            >
                <RaisedHand/>
            </button>
        </Show>
    }
}
