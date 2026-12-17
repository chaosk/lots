//! What someone should know or answer, in the corner and above everything else.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use lots_types::sessions::session::{ALONE_MS, Access, BRIEFLY_MS};

use super::desk::Desk;
use super::dialogs::listed;
use super::seen::Kind;

#[component]
pub fn Notices() -> impl IntoView {
    let desk: Desk = expect_context();
    let invited = Memo::new(move |_| desk.you().invited);
    let answer = move |accept| desk.send(Command::AnswerInvitation { accept });
    view! {
        <Show when=move || invited.get()>
            <div class="ask" role="alert">
                <p>
                    {match desk.kind {
                        Kind::Player => {
                            "You're invited to become a storyteller. You would leave your seat \
                             and see everything."
                        }
                        _ => "You're invited to become a storyteller. You would see everything.",
                    }}
                </p>
                <button type="button" on:click=move |_| answer(true)>
                    "Become a storyteller"
                </button>
                <button type="button" class="quiet" on:click=move |_| answer(false)>
                    "No, thanks"
                </button>
            </div>
        </Show>
        <Ending/>
        {desk.runs().then(|| view! { <Unsent/> <Asking/> })}
    }
}

/// How long the session stays without a storyteller, once they have been away for
/// longer than a page takes to load.
#[component]
fn Ending() -> impl IntoView {
    let desk: Desk = expect_context();
    let ends_at = desk.part(|board| board.ends_at);
    let left = Memo::new(move |_| {
        let left = ends_at.get()? - desk.link.now.get();
        (left <= ALONE_MS - BRIEFLY_MS).then(|| (left + 999).div_euclid(1000).max(0))
    });
    let shown = Memo::new(move |_| left.get().is_some());
    view! {
        // Said once, not every second.
        <Show when=move || shown.get()>
            <div class="ask" role="status">
                <p>
                    "No storyteller is here. If none comes back, this session closes in "
                    <strong aria-live="off">
                        {move || {
                            let left = left.get().unwrap_or_default();
                            format!("{}:{:02}", left / 60, left % 60)
                        }}
                    </strong> "."
                </p>
            </div>
        </Show>
    }
}

/// Players who sat down too late to be sent their character.
#[component]
fn Unsent() -> impl IntoView {
    let desk: Desk = expect_context();
    let unsent = desk.part(|board| {
        let over = board.phase == Phase::Ended || board.reveal.is_some();
        let seats = board.seats.iter().filter(|_| !over);
        seats
            .filter(|seat| board.unsent.contains(&seat.id))
            .map(|seat| seat.name.clone())
            .collect::<Vec<_>>()
    });
    let what = move || {
        let names = unsent.get();
        let verb = if names.len() == 1 {
            "hasn't"
        } else {
            "haven't"
        };
        format!(
            "{} sat down after characters were assigned, and {verb} seen theirs.",
            listed(&names)
        )
    };
    view! {
        <Show when=move || !unsent.with(Vec::is_empty)>
            <div class="ask" role="status">
                <p>{what}</p>
                <button type="button" on:click=move |_| desk.send(Command::SendCharacters)>
                    "Send it"
                </button>
            </div>
        </Show>
    }
}

/// Spectators who would like to see the board.
#[component]
fn Asking() -> impl IntoView {
    let desk: Desk = expect_context();
    let asking = desk.part(|board| {
        let people = board.managing.iter().flat_map(|managing| &managing.people);
        people
            .filter(|person| person.board == Some(Access::Asked))
            .map(|person| (person.id, person.name.clone()))
            .collect::<Vec<_>>()
    });
    view! {
        <For each=move || asking.get() key=Clone::clone let((person, name))>
            {
                let answer = move |agree| desk.send(Command::AnswerBoardRequest { person, agree });
                view! {
                    <div class="ask" role="status">
                        <p>
                            <strong>{name}</strong>
                            " would like to see the board. They couldn't play until the next game."
                        </p>
                        <button type="button" on:click=move |_| answer(true)>
                            "Show it"
                        </button>
                        <button type="button" class="quiet" on:click=move |_| answer(false)>
                            "Decline"
                        </button>
                    </div>
                }
            }
        </For>
    }
}

/// A spectator asks to see the board, and waits for an answer.
#[component]
pub fn BoardRequest() -> impl IntoView {
    let desk: Desk = expect_context();
    let asking = Memo::new(move |_| desk.you().asking);
    let press = move |_| {
        desk.send(if asking.get_untracked() {
            Command::StopAskingForBoard
        } else {
            Command::AskForBoard
        });
    };
    (desk.kind == Kind::Spectator).then(|| {
        view! {
            <button
                type="button"
                class="quiet"
                title="Only storytellers hear of this. After seeing the board, you can't play until the next game."
                on:click=press
            >
                {move || if asking.get() { "Stop asking" } else { "Ask to see the board" }}
            </button>
            <span class="note" role="status">
                {move || asking.get().then_some("Waiting for a storyteller")}
            </span>
        }
    })
}
