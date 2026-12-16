//! What the day needs, in the middle of the circle: deaths to announce,
//! nominations and votes. The app counts, and the storyteller decides.

use leptos::html::H2;
use leptos::prelude::*;
use lots_types::rooms::command::Command;
use lots_types::rooms::game::{Change, Phase, VoteKind};
use uuid::Uuid;

use super::desk::{Desk, Nominating};

/// Deaths and returns that nobody else knows about yet, to announce by day.
#[component]
pub fn Waiting() -> impl IntoView {
    let desk: Desk = expect_context();
    let waiting = desk.part(|board| {
        let seats = board.seats.iter();
        let seats = seats.filter(|_| matches!(board.phase, Phase::Day { .. }));
        seats
            .filter_map(|seat| {
                let change = match seat.unannounced? {
                    Change::Death => "death",
                    Change::Return => "return",
                };
                Some((seat.id, format!("Announce {}'s {change}", seat.name)))
            })
            .collect::<Vec<_>>()
    });
    view! {
        <For each=move || waiting.get() key=Clone::clone let((seat, text))>
            <button
                type="button"
                disabled=move || !desk.live()
                on:click=move |_| desk.send(Command::Announce { seat })
            >
                {text}
            </button>
        </For>
    }
}

/// Asks for the other half of a nomination. Selecting a seat answers.
#[component]
pub fn Asking(nominating: Nominating) -> impl IntoView {
    let desk: Desk = expect_context();
    let question = move || match nominating {
        Nominating::By(who) => format!("Who does {} nominate?", desk.name(who)),
        Nominating::Whom(whom) => format!("Who nominates {}?", desk.name(whom)),
    };
    // What was pressed is gone, and on a phone the circle may be out of view.
    let title = NodeRef::<H2>::new();
    Effect::new(move |_| {
        if let Some(title) = title.get() {
            let _ = title.focus();
        }
    });
    view! {
        <h2 node_ref=title tabindex="-1">{question}</h2>
        <small>"Select their seat"</small>
        <button type="button" class="quiet" on:click=move |_| desk.nominating.set(None)>
            "Cancel"
        </button>
    }
}

#[component]
pub fn OpenVote(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let vote = desk.part(move |board| board.votes.iter().find(|vote| vote.id == id).cloned());
    let title = move || {
        let vote = vote.get()?;
        let (who, whom) = (desk.name(vote.nominator), desk.name(vote.nominee));
        Some(match vote.kind {
            VoteKind::Exile => format!("{who} wants to exile {whom}"),
            VoteKind::Execution => format!("{who} nominated {whom}"),
        })
    };
    let count = move || {
        let vote = vote.get()?;
        Some(format!("{} of {}", vote.total(), vote.required))
    };
    let locked = move || !desk.live();
    view! {
        <h2>{title}</h2>
        <p role="status"><strong>{count}</strong> " votes needed"</p>
        <small>"Select the seats that vote"</small>
        <div class="actions">
            <button
                type="button"
                disabled=locked
                on:click=move |_| desk.send(Command::CloseVote { nomination: id })
            >
                "Close the vote"
            </button>
            <button
                type="button"
                class="quiet"
                disabled=locked
                on:click=move |_| desk.send(Command::CancelVote { nomination: id })
            >
                "Cancel it"
            </button>
        </div>
    }
}
