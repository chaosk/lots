//! What the day needs, in the middle of the circle: deaths to announce,
//! nominations and votes. The app counts, and the storyteller decides.

use leptos::html::H2;
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::game::{Change, Phase, VoteKind, VoteState};
use lots_types::sessions::view::Board;
use uuid::Uuid;

use super::desk::{Desk, Nominating, find, side_name};
use super::seen::Kind;

/// Deaths and returns that nobody else knows about yet, to announce by day.
#[component]
fn Waiting() -> impl IntoView {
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
    let countdown = Memo::new(move |_| {
        let pointing = desk.pointing.get()?;
        (pointing.countdown > 0).then_some(pointing.countdown)
    });
    let exile =
        move || vote.with(|vote| vote.as_ref().map(|vote| vote.kind)) == Some(VoteKind::Exile);
    view! {
        <h2 class:exile=exile>{title}</h2>
        <p role="status"><strong>{count}</strong> " votes needed"</p>
        {move || {
            countdown
                .get()
                .map(|left| view! { <strong class="countdown" role="timer">{left}</strong> })
        }}
        {match desk.kind {
            Kind::Storyteller => Some(view! { <RunVote id/> }.into_any()),
            Kind::Player => Some(view! { <Hand id/> }.into_any()),
            Kind::Watcher | Kind::Spectator => None,
        }}
    }
}

/// Running the open vote: with the pointer, or by selecting the seats that vote.
#[component]
fn RunVote(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let paused = Memo::new(move |_| desk.pointing.get().map(|pointing| pointing.paused));
    let locked = move || !desk.live();
    let start = move |_| {
        let pace = desk.pace.get_untracked();
        desk.send(Command::StartPointer {
            nomination: id,
            per_seat_ms: pace.per_seat_ms,
            countdown: pace.countdown,
        });
    };
    let button = move |text: &'static str, quiet: bool, command: Command| {
        view! {
            <button
                type="button"
                class:quiet=quiet
                disabled=locked
                on:click=move |_| desk.send(command.clone())
            >
                {text}
            </button>
        }
    };
    view! {
        <Show when=move || paused.get().is_none()>
            <small>"Select the seats that vote, or start the pointer"</small>
        </Show>
        <div class="actions">
            {move || match paused.get() {
                None => {
                    view! {
                        <button type="button" disabled=locked on:click=start>
                            "Start the pointer"
                        </button>
                        {button("Close the vote", true, Command::CloseVote { nomination: id })}
                    }
                        .into_any()
                }
                Some(paused) => {
                    let (text, command) = if paused {
                        ("Resume", Command::ResumePointer { nomination: id })
                    } else {
                        ("Pause", Command::PausePointer { nomination: id })
                    };
                    view! {
                        {button(text, false, command)}
                        <button type="button" class="quiet" disabled=locked on:click=start>
                            "Restart"
                        </button>
                    }
                        .into_any()
                }
            }}
            {button("Cancel it", true, Command::CancelVote { nomination: id })}
        </div>
    }
}

/// How a player stands in the open vote.
#[derive(Clone, Copy, PartialEq)]
enum Choice {
    /// Until the pointer starts.
    Wait,
    Open {
        raised: bool,
    },
    Locked {
        raised: bool,
    },
    Spent,
}

/// A player's own hand. It can go up and down until the pointer has passed.
#[component]
fn Hand(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let own = desk.own_seat();
    let choice = Memo::new(move |_| {
        let (board, seat) = (desk.board(), own.get()?);
        let vote = board.votes.iter().find(|vote| vote.id == id)?;
        let raised = vote.voters.contains(&seat);
        Some(match &vote.pointer {
            Some(pointer) if pointer.is_locked(seat) => Choice::Locked { raised },
            _ if vote.kind == VoteKind::Execution && !raised && !may_vote(&board, seat) => {
                Choice::Spent
            }
            Some(_) => Choice::Open { raised },
            None => Choice::Wait,
        })
    });
    let turn = move |_| {
        if let Some(Choice::Open { raised }) = choice.get_untracked() {
            desk.send(Command::RaiseHand { raised: !raised });
        }
    };
    let said = move || match choice.get()? {
        Choice::Wait => Some("The vote starts soon"),
        Choice::Open { .. } => None,
        Choice::Locked { raised: true } => Some("You voted"),
        Choice::Locked { raised: false } => Some("You didn't vote"),
        Choice::Spent => Some("You have used your final vote"),
    };
    let open = Memo::new(move |_| match choice.get() {
        Some(Choice::Open { raised }) => Some(raised),
        _ => None,
    });
    view! {
        <Show when=move || open.get().is_some()>
            <button
                type="button"
                class="raise"
                class:quiet=move || open.get() == Some(true)
                disabled=move || !desk.live()
                aria-keyshortcuts=move || desk.shortcuts.get().then_some("V")
                on:click=turn
            >
                {move || if open.get() == Some(true) { "Lower hand" } else { "Raise hand" }}
            </button>
        </Show>
        <strong class="said" role="status">{said}</strong>
    }
}

fn may_vote(board: &Board, seat: Uuid) -> bool {
    find(board, seat).is_some_and(|seat| !(seat.dead && seat.final_vote_spent))
}

/// Between nominations: what the storyteller still has to announce, how the last
/// vote went, or what a newcomer can do. Afterwards, which side has won.
#[component]
pub fn Idle() -> impl IntoView {
    let desk: Desk = expect_context();
    let can_sit = Memo::new(move |_| {
        let board = desk.board();
        let mut seats = board.seats.iter();
        let free = seats.any(|seat| desk.is_free(seat.id));
        desk.kind == Kind::Spectator && !desk.you().has_seen_the_board && free
    });
    view! {
        <Winner/>
        {desk.runs().then(|| view! { <Waiting/> })}
        <Show when=move || can_sit.get()>
            <small>"Select an empty seat to sit down"</small>
        </Show>
        <LastVote/>
    }
}

/// Once everyone has been shown.
#[component]
pub fn Winner() -> impl IntoView {
    let desk: Desk = expect_context();
    let winner = desk.part(|board| board.reveal.as_ref().and_then(|reveal| reveal.winner));
    move || {
        winner.get().map(|side| {
            view! {
                <strong class="winner">{side_name(side)}</strong>
                <span>"has won"</span>
            }
        })
    }
}

/// How the newest vote of the day went, for those who weren't counting. At a
/// table without the pointer, the storyteller was.
#[component]
fn LastVote() -> impl IntoView {
    let desk: Desk = expect_context();
    let last = desk.part(move |board| {
        let Phase::Day { number } = board.phase else {
            return None;
        };
        let last = board.votes.iter().rev();
        let mut last = last.filter(|vote| vote.state != VoteState::Cancelled);
        let last = last.next().filter(|vote| vote.day == number)?;
        (!desk.runs() || last.pointer.is_some()).then(|| last.clone())
    });
    move || {
        last.get().map(|vote| {
            let voters: Vec<_> = vote.voters.iter().map(|voter| desk.name(*voter)).collect();
            let who = match vote.kind {
                VoteKind::Execution => "Vote on",
                VoteKind::Exile => "Exile vote on",
            };
            view! {
                <div class="result" role="status">
                    <h2>{format!("{who} {}", desk.name(vote.nominee))}</h2>
                    <p>
                        <strong>{format!("{} of {}", vote.total(), vote.required)}</strong>
                        " votes needed"
                    </p>
                    <small>
                        {if voters.is_empty() { "Nobody voted".into() } else { voters.join(", ") }}
                    </small>
                </div>
            }
        })
    }
}
