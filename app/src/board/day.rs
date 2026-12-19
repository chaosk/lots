//! What the day needs, in the middle of the circle: nominations and votes. The app
//! counts, and the storyteller decides.

use leptos::html::Input;
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::DeadVotes;
use lots_types::sessions::game::{Aim, Nomination, VoteKind};
use lots_types::sessions::view::Board;
use uuid::Uuid;

use super::art::{Icon, RaisedHand, Small};
use super::desk::{Desk, find, open_vote};
use super::keys;
use super::seen::Kind;

/// How many votes it takes, and how many to tie with an earlier vote.
fn aim(vote: &Nomination) -> String {
    let required = vote.required;
    let does = match vote.kind {
        VoteKind::Execution => "execute",
        VoteKind::Exile => "exile",
    };
    match (vote.aim, vote.tie) {
        (Aim::Majority, _) => format!("Majority is {}", votes(required).to_lowercase()),
        (_, Some(tie)) => format!("{tie} to tie, {required} to {does}"),
        (_, None) => format!("{required} to {does}"),
    }
}

fn votes(count: u32) -> String {
    match count {
        0 => "No votes".into(),
        1 => "1 vote".into(),
        _ => format!("{count} votes"),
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
            VoteKind::Execution if vote.nominator == vote.nominee => {
                format!("{who} nominated themselves")
            }
            VoteKind::Execution => format!("{who} nominated {whom}"),
        })
    };
    let countdown = Memo::new(move |_| {
        let pointing = desk.pointing.get()?;
        (pointing.countdown > 0).then_some(pointing.countdown)
    });
    let exile =
        move || vote.with(|vote| vote.as_ref().map(|vote| vote.kind)) == Some(VoteKind::Exile);
    // A player sees only how many it takes, and their own hand.
    let plays = Memo::new(move |_| desk.kind() == Kind::Player);
    move || {
        if plays.get() {
            return view! {
                <p class="aim">{move || vote.with(|vote| vote.as_ref().map(aim))}</p>
                <Hand id/>
            }
            .into_any();
        }
        view! {
            <h2 class:exile=exile>{title}</h2>
            <Needed id/>
            {move || {
                countdown
                    .get()
                    .map(|left| view! { <strong class="countdown" role="timer">{left}</strong> })
            }}
            {match desk.kind() {
                Kind::Storyteller => Some(view! { <RunVote id/> }.into_any()),
                Kind::Player | Kind::Watcher | Kind::Spectator => None,
            }}
        }
        .into_any()
    }
}

/// How many it takes. The storyteller can decide otherwise for this vote.
#[component]
fn Needed(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let vote = desk.part(move |board| board.votes.iter().find(|vote| vote.id == id).cloned());
    let text = move || vote.with(|vote| vote.as_ref().map(aim));
    let editing = RwSignal::new(false);
    let field = NodeRef::<Input>::new();
    Effect::new(move |_| {
        if let Some(field) = field.get() {
            let _ = field.focus();
            field.select();
        }
    });
    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let votes = field.get_untracked().map(|field| field.value());
        // Without a number, the rules say how many.
        let votes = votes.and_then(|votes| votes.trim().parse().ok());
        desk.send(Command::SetNeeded {
            nomination: id,
            votes,
        });
        editing.set(false);
    };
    view! {
        <Show
            when=move || editing.get()
            fallback=move || {
                view! {
                    <p class="aim">
                        {text}
                        {desk
                            .runs()
                            .then(|| {
                                view! {
                                    <button
                                        type="button"
                                        class="pencil"
                                        disabled=move || !desk.live()
                                        aria-label="Change how many votes it takes"
                                        title="Change how many votes it takes"
                                        on:click=move |_| editing.set(true)
                                    >
                                        <Small icon=Icon::Edit/>
                                    </button>
                                }
                            })}
                    </p>
                }
            }
        >
            <form class="aim" on:submit=save>
                <input
                    node_ref=field
                    type="number"
                    min="1"
                    max="20"
                    aria-label="Votes it takes"
                    prop:value=move || {
                        vote.with_untracked(|vote| {
                            vote.as_ref().map(|vote| vote.required.to_string())
                        })
                    }
                />
                <button type="submit">"OK"</button>
            </form>
        </Show>
    }
}

/// Running the open vote. Nothing closes by itself.
#[component]
fn RunVote(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let now = Memo::new(move |_| {
        desk.pointing
            .get()
            .map(|pointing| (pointing.paused, pointing.done))
    });
    let locked = move || !desk.live();
    let start = move |_| {
        let pace = desk.pace.get_untracked();
        desk.send(Command::StartPointer {
            nomination: id,
            per_seat_ms: pace.per_seat_ms,
            countdown: pace.countdown,
        });
    };
    let execution =
        desk.part(|board| open_vote(board).is_some_and(|vote| vote.kind == VoteKind::Execution));
    let marked = desk.part(|board| board.marked.is_some());
    let send = move |command: Command| move |_| desk.send(command.clone());
    view! {
        <div class="actions vote-actions">
            {move || {
                let nomination = id;
                let (text, command) = match now.get() {
                    None => {
                        return view! {
                            <button type="button" disabled=locked on:click=start>
                                "Start"
                            </button>
                        }
                            .into_any();
                    }
                    Some((_, true)) => return ().into_any(),
                    Some((true, _)) => ("Resume", Command::ResumePointer { nomination }),
                    Some((false, _)) => ("Pause", Command::PausePointer { nomination }),
                };
                view! {
                    <button type="button" disabled=locked on:click=send(command)>
                        {text}
                    </button>
                }
                    .into_any()
            }}
            <Show when=move || now.get().is_some()>
                <button
                    type="button"
                    class="quiet"
                    disabled=locked
                    title="Back to before the vote started"
                    on:click=send(Command::ResetPointer { nomination: id })
                >
                    "Reset"
                </button>
            </Show>
        </div>
        <div class="actions vote-actions">
            <Show when=move || execution.get()>
                <button
                    type="button"
                    disabled=move || locked() || now.get().is_some_and(|(_, done)| !done)
                    title="Marks them for execution, and closes the vote"
                    on:click=send(Command::Mark { nomination: id })
                >
                    "Mark"
                </button>
            </Show>
            <Show when=move || execution.get() && marked.get()>
                <button
                    type="button"
                    class="quiet"
                    disabled=locked
                    on:click=send(Command::RemoveMark)
                >
                    "Remove mark"
                </button>
            </Show>
            <button
                type="button"
                class="quiet"
                disabled=locked
                title=move || {
                    if now.get().is_none() { "Takes the nomination back" } else { "Ends the vote" }
                }
                on:click=send(Command::CloseVote { nomination: id })
            >
                "Close"
            </button>
        </div>
    }
}

/// How a player stands in the open vote.
#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Open { raised: bool },
    Locked { raised: bool },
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
            _ if vote.kind == VoteKind::Execution && !raised && !may_vote(desk, &board, seat) => {
                Choice::Spent
            }
            _ => Choice::Open { raised },
        })
    });
    let turn = move |()| {
        if let Some(Choice::Open { raised }) = choice.get_untracked() {
            desk.send(Command::RaiseHand { raised: !raised });
        }
    };
    let said = move || match choice.get()? {
        Choice::Open { .. } => None,
        Choice::Locked { raised: true } => Some("You voted"),
        Choice::Locked { raised: false } => Some("You didn't vote"),
        Choice::Spent if desk.content().votes.dead == DeadVotes::Never => {
            Some("The dead don't vote")
        }
        Choice::Spent => Some("You have used your final vote"),
    };
    let open = Memo::new(move |_| match choice.get() {
        Some(Choice::Open { raised }) => Some(raised),
        _ => None,
    });
    let raised = Memo::new(move |_| match choice.get() {
        Some(Choice::Open { raised } | Choice::Locked { raised }) => raised,
        _ => false,
    });
    let set = move |up: bool| {
        move |_| {
            if open.get_untracked().is_some_and(|raised| raised != up) {
                turn(());
            }
        }
    };
    let shut = move || open.get().is_none() || !desk.live();
    view! {
        <div class="hands" role="group" aria-label="Your hand">
            <button
                type="button"
                class="down"
                aria-label="Lower hand"
                aria-pressed=move || (!raised.get()).to_string()
                disabled=shut
                aria-keyshortcuts=move || keys::hint(desk, keys::Action::Hand)
                on:click=set(false)
            >
                <span class="lowered">
                    <RaisedHand/>
                </span>
                "Lower"
            </button>
            <button
                type="button"
                class="up"
                aria-label="Raise hand"
                aria-pressed=move || raised.get().to_string()
                disabled=shut
                aria-keyshortcuts=move || keys::hint(desk, keys::Action::Hand)
                on:click=set(true)
            >
                <RaisedHand/>
                "Raise"
            </button>
        </div>
        <strong class="said unseen" role="status">{said}</strong>
    }
}

/// At any time apart from a vote that runs and the final reveal: asks for attention. At night only the
/// storytellers see it.
#[component]
pub fn AskToSpeak() -> impl IntoView {
    let desk: Desk = expect_context();
    let own = Memo::new(move |_| desk.own_hand());
    let up = Memo::new(move |_| {
        own.get()
            .is_some_and(|own| desk.board().hands.contains(&own))
    });
    let there = Memo::new(move |_| {
        let board = desk.board();
        open_vote(&board).is_none() && !desk.ended()
    });
    let at_night = desk.night();
    view! {
        <Show when=move || there.get()>
            <button
                type="button"
                class="quiet asking"
                aria-pressed=move || up.get().to_string()
                aria-keyshortcuts=move || keys::hint(desk, keys::Action::Hand)
                title=move || {
                    if at_night.get() {
                        "Only the storyteller sees it at night"
                    } else {
                        "Everyone sees it"
                    }
                }
                disabled=move || !desk.live()
                on:click=move |_| {
                    let raised = !up.get_untracked();
                    desk.send(Command::RaiseHand { raised });
                }
            >
                <RaisedHand/>
                // Both take up room, so the button is as wide either way.
                <span class="both">
                    <span class:unshown=up>"Raise hand"</span>
                    <span class:unshown=move || !up.get()>"Lower hand"</span>
                </span>
                {move || {
                    keys::hint(desk, keys::Action::Hand)
                        .map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })
                }}
            </button>
        </Show>
    }
}

fn may_vote(desk: Desk, board: &Board, seat: Uuid) -> bool {
    let votes = desk.content().votes;
    find(board, seat).is_some_and(|seat| votes.may_vote(seat.dead, seat.final_vote_spent))
}

/// Between nominations: what a newcomer can do. Afterwards, which side has won.
#[component]
pub fn Idle() -> impl IntoView {
    let desk: Desk = expect_context();
    let can_sit = Memo::new(move |_| {
        let board = desk.board();
        let mut seats = board.seats.iter();
        let free = seats.any(|seat| desk.is_free(seat.id));
        desk.kind() == Kind::Spectator && !desk.you().has_seen_the_board && free
    });
    view! {
        <Winner/>
        <Show when=move || can_sit.get()>
            <small>"Select an empty seat to sit down"</small>
        </Show>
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
                <strong class="winner" class:evil=side == lots_types::sessions::content::Side::Evil>
                    {desk.side_name(side)}
                </strong>
                <span>"has won"</span>
            }
        })
    }
}
