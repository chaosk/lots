//! What someone should know or answer, above the circle.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use lots_types::sessions::session::Access;

use super::desk::Desk;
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

/// How long the session stays without a storyteller.
#[component]
fn Ending() -> impl IntoView {
    let desk: Desk = expect_context();
    let ends_at = desk.part(|board| board.ends_at);
    let left = Memo::new(move |_| {
        let left = ends_at.get()? - desk.link.now.get();
        Some((left + 999).div_euclid(1000).max(0))
    });
    view! {
        // Said once, not every second.
        <Show when=move || ends_at.get().is_some()>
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

/// Players see nothing of their characters until they are sent out, which is
/// easily forgotten.
#[component]
fn Unsent() -> impl IntoView {
    let desk: Desk = expect_context();
    let unsent = desk.part(|board| {
        let mut players = board.seats.iter().filter(|seat| !seat.traveller);
        let waiting =
            players.any(|seat| seat.dealt.is_some() && board.sitters.contains_key(&seat.id));
        let playing = matches!(board.phase, Phase::Night { .. } | Phase::Day { .. });
        playing && !board.sent && waiting
    });
    view! {
        <Show when=move || unsent.get()>
            <div class="ask" role="status">
                <p>"Players haven't been sent their characters."</p>
                <button type="button" on:click=move |_| desk.send(Command::SendCharacters)>
                    "Send characters"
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
