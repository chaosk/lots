//! One seat: life and death, markers, votes and corrections.

use leptos::html::Input;
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::TeamKind;
use lots_types::sessions::game::{Change, Phase};
use uuid::Uuid;

use super::chat::WriteTo;
use super::desk::{Desk, Nominating, side, side_name, side_value, sides};
use super::faces::Pin;
use super::fields::{Check, Choose, Select, options, with_none};
use super::markers::{Cause, Markers};
use super::own::{Beliefs, LeaveSeat};
use super::pairs::PairsWith;
use super::seen::Kind;
use crate::pages::typed;

#[component]
pub fn SeatPanel() -> impl IntoView {
    let desk: Desk = expect_context();
    // Someone who has left has nothing to look at.
    Effect::new(move |_| {
        let gone = desk
            .chosen
            .get()
            .is_some_and(|id| desk.seat(id).get().is_none());
        if gone {
            desk.chosen.set(None);
        }
    });
    move || desk.chosen.get().map(|id| view! { <Details id/> })
}

#[component]
fn Details(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = desk.seat(id);
    let character = Memo::new(move |_| {
        let content = desk.content();
        content.character(&seat.get()?.character?).cloned()
    });
    let about = move || {
        let seat = seat.get()?;
        let mut words = Vec::new();
        if seat.traveller {
            words.push("Traveller".to_string());
        }
        words.extend(seat.alignment.map(|side| side_name(side).to_string()));
        if let Some(dealt) = seat
            .dealt
            .filter(|dealt| seat.character.as_ref() != Some(dealt))
        {
            words.push(format!("started as {}", desk.character_name(&dealt)));
        }
        if seat.dead {
            let vote = if seat.final_vote_spent {
                "used"
            } else {
                "left"
            };
            words.push(format!("dead, final vote {vote}"));
        }
        Some(words.join(" · "))
    };
    let phase = desk.phase();
    let ended = Memo::new(move |_| desk.ended());
    let traveller = Memo::new(move |_| seat.get().is_some_and(|seat| seat.traveller));
    let by_day = move || matches!(phase.get(), Phase::Day { .. });
    view! {
        <header class="seat-head">
            <h2>{move || seat.get().map(|seat| seat.name)}</h2>
            <button type="button" class="quiet" on:click=move |_| desk.chosen.set(None)>
                "Close"
            </button>
        </header>
        <Show when=move || desk.arranges()>
            <Place id/>
        </Show>
        <p>
            <strong>{move || character.get().map(|character| character.name)}</strong>
            " "
            {about}
        </p>
        <p class="note">{move || character.get().map(|character| character.ability)}</p>
        <PairsWith character=Signal::derive(move || seat.get()?.character)/>
        <WriteTo seat=id/>
        {move || match desk.kind {
            _ if ended.get() => view! { <Afterwards id/> }.into_any(),
            Kind::Storyteller => {
                view! {
                    <Life id/>
                    <Cause seat=id/>
                    <Show when=by_day>
                        <ByDay id/>
                    </Show>
                    <Markers seat=id/>
                    <Corrections id/>
                    <Show when=move || traveller.get() && !desk.arranges()>
                        <Remove id/>
                    </Show>
                }
                    .into_any()
            }
            Kind::Player => view! { <Beliefs id/> }.into_any(),
            Kind::Watcher => view! { <Pins id/> }.into_any(),
            Kind::Spectator => ().into_any(),
        }}
    }
}

/// Markers to look at.
#[component]
fn Pins(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = desk.seat(id);
    let pins = move || {
        let markers = seat.get().map(|seat| seat.markers);
        let markers = markers.unwrap_or_default().into_iter();
        markers
            .map(|marker| view! { <Pin says=marker.says/> })
            .collect_view()
    };
    view! { <div class="labels">{pins}</div> }
}

/// What is left to see and do once the game has ended.
#[component]
fn Afterwards(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let own = desk.own_seat();
    view! {
        <Pins id/>
        <Show when=move || own.get() == Some(id)>
            <LeaveSeat/>
        </Show>
    }
}

/// The same button marks a death, and afterwards takes it back at night or
/// announces it by day.
#[component]
fn Life(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = desk.part(move |board| {
        let seat = super::desk::find(board, id)?;
        Some((seat.dead, seat.unannounced))
    });
    let phase = desk.phase();
    let at_night = move || matches!(phase.get(), Phase::Night { .. });
    let main = move || {
        let (dead, unannounced) = seat.get().unwrap_or_default();
        match (unannounced, at_night(), dead) {
            (Some(Change::Death), false, _) => "Announce the death",
            (Some(Change::Return), false, _) => "Announce the return",
            (Some(Change::Death), true, _) => "Take the death back",
            (Some(Change::Return), true, _) => "Take the return back",
            (None, _, false) => "Mark dead",
            (None, _, true) => "Bring back to life",
        }
    };
    let act = move |_| {
        let (dead, unannounced) = seat.get_untracked().unwrap_or_default();
        let night = matches!(phase.get_untracked(), Phase::Night { .. });
        desk.cause.set(None);
        desk.send(match (unannounced.is_some(), night, dead) {
            (true, false, _) => Command::Announce { seat: id },
            (true, true, _) => Command::Unmark { seat: id },
            (false, _, true) => Command::MarkReturn { seat: id },
            (false, _, false) => {
                desk.cause.set(night.then_some(id));
                Command::MarkDeath { seat: id }
            }
        });
    };
    let waiting = move || seat.get().and_then(|(_, unannounced)| unannounced);
    view! {
        <div class="actions">
            <button type="button" on:click=act>{main}</button>
            <Show when=move || waiting().is_some() && !at_night()>
                <button
                    type="button"
                    class="quiet"
                    on:click=move |_| desk.send(Command::Unmark { seat: id })
                >
                    "Take it back"
                </button>
            </Show>
        </div>
        <p class="note">
            {move || {
                waiting()
                    .map(|_| {
                        if at_night() {
                            "Only you see this, until you announce it by day."
                        } else {
                            "Only you see this so far."
                        }
                    })
            }}
        </p>
    }
}

#[component]
fn ByDay(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    // The other seat is selected in the circle.
    let start = move |nominating| {
        desk.hide();
        desk.nominating.set(Some(nominating));
    };
    view! {
        <div class="actions">
            <button type="button" class="quiet" on:click=move |_| start(Nominating::By(id))>
                "Nominates…"
            </button>
            <button type="button" class="quiet" on:click=move |_| start(Nominating::Whom(id))>
                "Is nominated…"
            </button>
        </div>
    }
}

#[component]
fn Corrections(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = desk.seat(id);
    // An empty seat needs a character, and a traveller a side. It stays open while
    // they are being chosen.
    let open = seat.with_untracked(|seat| {
        seat.as_ref()
            .is_some_and(|seat| seat.character.is_none() || seat.traveller)
    });
    let phase = desk.phase();
    let waiting = Memo::new(move |_| {
        let dealt = seat.with(|seat| seat.as_ref().is_some_and(|seat| seat.dealt.is_some()));
        phase.get() == Phase::Setup && !dealt
    });
    let characters = move || {
        // The other characters wait for the deal.
        let players = (!waiting.get()).then(|| desk.teams(TeamKind::Player));
        let teams = players.into_iter().flatten();
        teams
            .chain(desk.teams(TeamKind::Traveller))
            .map(|(team, characters)| {
                let characters = characters
                    .into_iter()
                    .map(|character| (character.id, character.name));
                (team, characters.collect::<Vec<_>>())
            })
            .collect::<Vec<_>>()
    };
    let set_character = move |character: String| {
        desk.send(Command::SetCharacter {
            seat: id,
            character: (!character.is_empty()).then_some(character),
        });
    };
    let set_side = move |value: String| {
        desk.send(Command::SetAlignment {
            seat: id,
            alignment: side(&value),
        });
    };
    let set_vote = move |spent: bool| desk.send(Command::SetFinalVote { seat: id, spent });
    view! {
        <details open=open>
            <summary>"Character, side and final vote"</summary>
            <Show when=move || waiting.get()>
                <p class="note">
                    "Players get their characters when you assign them. Choose one here only for \
                     a traveller."
                </p>
            </Show>
            <div class="pairs">
                <label>
                    <span>"Character"</span>
                    <Select
                        value=Signal::derive(move || {
                            seat.get().and_then(|seat| seat.character).unwrap_or_default()
                        })
                        change=set_character
                        options=Signal::derive(|| with_none("None", Vec::new()))
                        groups=Signal::derive(characters)
                    />
                </label>
                <label>
                    <span>"Side"</span>
                    <Select
                        value=Signal::derive(move || {
                            side_value(seat.get().and_then(|seat| seat.alignment)).to_string()
                        })
                        change=set_side
                        options=Signal::derive(sides)
                    />
                </label>
                <label class="check">
                    <Check
                        checked=Signal::derive(move || {
                            seat.get().is_some_and(|seat| seat.final_vote_spent)
                        })
                        change=set_vote
                    />
                    <span>"Final vote used"</span>
                </label>
            </div>
        </details>
    }
}

/// Its name, and everything dragging does, without dragging.
#[component]
fn Place(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let people = desk.people();
    let name = NodeRef::<Input>::new();
    let rename = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let name = typed(name);
        desk.send(Command::RenameSeat { seat: id, name });
    };
    let swap = move |other: String| {
        if let Ok(other) = other.parse() {
            desk.send(Command::SwapSeats { seats: [id, other] });
        }
    };
    let others = move || {
        let people = people.get().into_iter();
        people.filter(|(other, _)| *other != id).collect::<Vec<_>>()
    };
    let sit_after = move |other: String| {
        let place = untrack(others)
            .iter()
            .position(|(seat, _)| seat.to_string() == other);
        if let Some(at) = place {
            let to = at + 1;
            desk.send(Command::MoveSeat { seat: id, to });
        }
    };
    let listed = Signal::derive(move || options(others()));
    let now_called = move || {
        let people = people.get();
        people
            .into_iter()
            .find(|(seat, _)| *seat == id)
            .map(|(_, name)| name)
    };
    view! {
        <section>
            <form class="row" on:submit=rename>
                <label for="seat-name">"Name"</label>
                <input
                    id="seat-name"
                    node_ref=name
                    maxlength="40"
                    required
                    autocomplete="off"
                    prop:value=now_called
                    // Whatever is typed takes its place.
                    on:focus=move |_| {
                        if let Some(name) = name.get_untracked() {
                            name.select();
                        }
                    }
                />
                <button type="submit" class="quiet">"Rename"</button>
            </form>
            <div class="pairs">
                <label>
                    <span>"Swap with"</span>
                    <Choose prompt="Choose" options=listed choose=swap/>
                </label>
                <label>
                    <span>"Sit after"</span>
                    <Choose prompt="Choose" options=listed choose=sit_after/>
                </label>
            </div>
            <Remove id/>
        </section>
    }
}

/// Travellers can leave at any time, and others while the circle is arranged.
#[component]
fn Remove(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let traveller =
        desk.part(move |board| super::desk::find(board, id).is_some_and(|seat| seat.traveller));
    view! {
        <button
            type="button"
            class="danger"
            on:click=move |_| desk.send(Command::RemoveSeat { seat: id })
        >
            {move || if traveller.get() { "Leaves the game" } else { "Remove this seat" }}
        </button>
    }
}
