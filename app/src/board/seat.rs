//! One seat: what opens beside its token, and its details while the circle is
//! being arranged.

use leptos::html::{Input, Section};
use leptos::prelude::*;
use leptos::web_sys::MediaQueryList;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::Side;
use uuid::Uuid;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use super::arrows::StartPointing;
use super::art::{Icon, Small};
use super::chat::WriteTo;
use super::desk::{Desk, find};
use super::fields::{Choose, options};
use super::motion::linger;
use super::night::Wake;
use super::pairs::PairsWith;
use super::voice::InviteFrom;
use crate::pages::typed;

/// Whether the screen is as narrow as a phone's, where the popover is a sheet at
/// the bottom. The styles have the same width.
#[derive(Clone, Copy)]
pub struct Phone(ReadSignal<bool>);

impl Phone {
    pub fn watch() -> Self {
        let (narrow, set) = signal(false);
        let held = StoredValue::new_local(None::<(MediaQueryList, Closure<dyn FnMut()>)>);
        Effect::new(move |_| {
            let Ok(Some(query)) = window().match_media("(max-width: 40rem)") else {
                return;
            };
            set.set(query.matches());
            let changed = query.clone();
            let follow = Closure::<dyn FnMut()>::new(move || set.set(changed.matches()));
            query.set_onchange(Some(follow.as_ref().unchecked_ref()));
            held.set_value(Some((query, follow)));
        });
        // Each board watches afresh.
        on_cleanup(move || {
            if let Some((query, _)) = held.try_update_value(Option::take).flatten() {
                query.set_onchange(None);
            }
        });
        Self(narrow)
    }
}

/// What can be known and done about a seat, next to its token. By day, the other
/// tokens are for whom this player nominates. Only one of the two places has it.
#[component]
pub fn Popover(
    id: Uuid,
    #[prop(optional)] sheet: bool,
    /// Beside a camera, while those are large and over the circle.
    #[prop(optional)]
    beside: bool,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let phone = use_context::<Phone>().map(|phone| phone.0);
    let large = desk.voice.in_gallery(id);
    let here = move || {
        let phone = phone.is_some_and(|phone| phone.get());
        if phone || sheet {
            return phone && sheet;
        }
        beside == large.get()
    };
    let open = Signal::derive(move || desk.chosen.get() == Some(id) && !desk.arranges() && here());
    let shown = linger(open);
    view! {
        <Show when=move || shown.get()>
            <About id open/>
        </Show>
    }
}

/// Keeps which seats' popovers have anything in them for this person, by the
/// same rules as what is in them.
pub fn follow_offers(desk: Desk) {
    let own = desk.own_seat();
    let written = super::chat::written_to(desk);
    let here = desk.part(super::desk::in_play);
    Effect::new(move |_| {
        let board = desk.board();
        let ended = board.phase == lots_types::sessions::game::Phase::Ended;
        let changes = !ended && (desk.runs() || desk.plays());
        let own = own.get();
        let offering = board.seats.iter().filter(|seat| {
            let id = seat.id;
            changes
                || own == Some(id)
                || (desk.sees_all() && super::night::has_window(desk, id))
                || written.with(|written| written.contains(&id))
                || super::voice::may_ask(desk, id)
                || seat.character.as_ref().is_some_and(|character| {
                    here.with(|here| super::pairs::has_pairs(desk, character, here))
                })
        });
        desk.offering.set(offering.map(|seat| seat.id).collect());
    });
}

/// On a phone, the chosen seat's popover is a sheet at the bottom of the
/// screen instead, so that it doesn't cover the other seats.
#[component]
pub fn Sheet() -> impl IntoView {
    let desk: Desk = expect_context();
    let chosen = Memo::new(move |_| desk.chosen.get().filter(|_| !desk.arranges()));
    move || {
        chosen.get().map(|id| {
            view! {
                <div class="seat-sheet">
                    <Popover id sheet=true/>
                </div>
            }
        })
    }
}

#[component]
fn About(id: Uuid, open: Signal<bool>) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = desk.seat(id);
    // While it goes away, it keeps what it showed.
    let nominates = Memo::new(move |was: Option<&bool>| {
        if open.get() {
            desk.nominates() == Some(id)
        } else {
            was.copied().unwrap_or(false)
        }
    });
    let nominate = move |_| {
        desk.chosen.set(None);
        desk.send(Command::Nominate {
            nominator: id,
            nominee: id,
        });
    };
    let element = NodeRef::<Section>::new();
    Effect::new(move |_| {
        if let Some(element) = element.get() {
            // So that the keyboard goes on from here. The token keeps its ring.
            let _ = element.focus();
        }
    });
    let own = desk.own_seat();
    let mine = Memo::new(move |_| own.get() == Some(id));
    let ended = Memo::new(move |_| desk.ended());
    let sitter = desk.voice.sitter(id);
    view! {
        <section
            class="popover"
            class:going=move || !open.get()
            inert=move || !open.get()
            aria-label=move || desk.name(id)
            tabindex="-1"
            node_ref=element
        >
            <PairsWith character=Signal::derive(move || seat.get()?.character)/>
            <Show when=move || nominates.get()>
                <p class="unseen" role="status">"Select whom they nominate"</p>
            </Show>
            <fieldset disabled=move || !desk.live()>
                <Wake seat=id/>
                <Show when=move || !ended.get() && (desk.runs() || desk.plays())>
                    <Changes id/>
                </Show>
                <StartPointing id/>
                <Show when=move || nominates.get()>
                    <button type="button" class="quiet" on:click=nominate>
                        "Nominate self"
                    </button>
                </Show>
                <InviteFrom who=sitter plays=true/>
                <WriteTo seat=id/>
                <Show when=move || mine.get()>
                    <button
                        type="button"
                        class="danger"
                        on:click=move |_| {
                            desk.chosen.set(None);
                            desk.send(Command::LeaveSeat);
                        }
                    >
                        "Leave your seat"
                    </button>
                </Show>
            </fieldset>
        </section>
        // Points at the token the popover is about. After it, so that it goes when
        // the popover has nothing in it.
        <span class="popover-tip" class:going=move || !open.get() aria-hidden="true"></span>
    }
}

/// What else there is to say about a character: whose side it is on, and what it
/// was before.
#[component]
fn Known(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = desk.seat(id);
    move || {
        let seat = seat.get()?;
        let mut words = Vec::new();
        if seat.traveller {
            words.push("Traveller".to_string());
        }
        words.extend(seat.alignment.map(|side| desk.side_name(side)));
        if let Some(dealt) = seat
            .dealt
            .filter(|dealt| seat.character.as_ref() != Some(dealt))
        {
            words.push(format!("started as {}", desk.character_name(&dealt)));
        }
        Some(words.join(" · "))
    }
}

/// A character and a side. A storyteller decides them, and a player notes what
/// they were told or believe.
#[component]
fn Changes(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let own = desk.own_seat();
    let seat = desk.part(move |board| {
        let seat = find(board, id)?;
        Some((seat.traveller, seat.character.is_some(), seat.alignment))
    });
    let mine = move || own.get() == Some(id);
    let traveller = move || seat.get().is_some_and(|(traveller, ..)| traveller);
    let side = move || seat.get().and_then(|(.., side)| side);
    let text = move || match (desk.runs() || mine(), seat.get()) {
        (true, Some((_, true, _))) => "Change character",
        (true, _) => "Choose a character",
        (false, _) => "Change the character",
    };
    let press = move |pressed: Side| {
        // Pressing the one it is takes it back, where nobody has to have one.
        let now = untrack(side);
        let clears = !desk.runs() || untrack(traveller);
        let alignment = (now != Some(pressed) || !clears).then_some(pressed);
        desk.send(if desk.runs() {
            Command::SetAlignment {
                seat: id,
                alignment,
            }
        } else if untrack(mine) {
            Command::SetOwnAlignment { alignment }
        } else {
            // What they noted before, rather than what everyone sees.
            let you = desk.you();
            let screen = you.own.as_ref();
            let guess = screen.and_then(|screen| screen.suspicions.get(&id));
            Command::Suspect {
                seat: id,
                character: guess.and_then(|guess| guess.character.clone()),
                alignment,
            }
        });
    };
    let choice = move |which: Side| {
        view! {
            <button
                type="button"
                aria-pressed=move || (side() == Some(which)).to_string()
                on:click=move |_| press(which)
            >
                {desk.side_name(which)}
            </button>
        }
    };
    view! {
        <button type="button" class="quiet" on:click=move |_| desk.changing.set(Some(id))>
            {text}
        </button>
        <div class="switch" role="group" aria-label="Alignment">
            {choice(Side::Good)} {choice(Side::Evil)}
        </div>
    }
}

/// A seat's details in the controls, while the circle is being arranged.
#[component]
pub fn SeatPanel() -> impl IntoView {
    let desk: Desk = expect_context();
    move || desk.chosen.get().map(|id| view! { <Details id/> })
}

#[component]
fn Details(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let character = desk.part(move |board| find(board, id)?.character.clone());
    view! {
        <header class="seat-head">
            <h2>{move || desk.name(id)}</h2>
            <button type="button" class="quiet" on:click=move |_| desk.chosen.set(None)>
                "Close"
            </button>
        </header>
        <p>
            <strong>
                {move || character.get().map(|character| desk.character_name(&character))}
            </strong>
            " "
            <Known id/>
        </p>
        <div class="stacked">
            <Changes id/>
        </div>
        <Place id/>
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
            <button
                type="button"
                class="danger"
                on:click=move |_| desk.send(Command::RemoveSeat { seat: id })
            >
                "Remove this seat"
            </button>
        </section>
    }
}

/// On each name while the circle is being arranged.
#[component]
pub fn TakeAway(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let label = move || format!("Remove {}", desk.name(seat));
    view! {
        <Show when=move || desk.arranges()>
            // As wide as the name plate, which can't have a button in it.
            <span class="taking">
                <span class="player" data-name=move || desk.name(seat)></span>
                <button
                    type="button"
                    class="take-away"
                    disabled=move || !desk.live()
                    aria-label=label
                    title=label
                    on:click=move |_| desk.send(Command::RemoveSeat { seat })
                >
                    <Small icon=Icon::Remove/>
                </button>
            </span>
        </Show>
    }
}
