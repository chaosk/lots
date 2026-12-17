//! A copy of the board in a night message. The storyteller changes it without
//! changing the board, and it says only what is left in it.

use leptos::prelude::*;
use lots_types::sessions::content::TeamKind;
use lots_types::sessions::messages::{BoardCopy, CopiedSeat};

use super::blocks::Token;
use super::desk::{Desk, side, side_name, side_value, sides};
use super::faces::{Pin, Plate};
use super::fields::{Check, Select, with_none};
use super::geometry::lay_out;

/// The size to lay the circle out for. It is drawn at whatever size there is.
const SIDE: f64 = 420.0;

#[component]
pub fn Drawn(board: BoardCopy) -> impl IntoView {
    let desk: Desk = expect_context();
    let layout = lay_out(board.seats.len(), SIDE, SIDE);
    let part = |length: f64, unit: &str| format!("{:.2}{unit}", length / SIDE * 100.0);
    let token = part(layout.token, "cqw");
    let seats = board.seats.iter().zip(&layout.places).map(|(seat, place)| {
        let (left, top) = (part(place.x, "%"), part(place.y, "%"));
        view! {
            <li
                class="seat"
                class:dead=seat.dead
                style:left=left
                style:top=top
                style:--token=token.clone()
            >
                <Copied seat=seat.clone()/>
            </li>
        }
    });
    let marked = board.seats.iter().filter(|seat| !seat.markers.is_empty());
    let marked = marked.map(|seat| {
        let pins = seat.markers.iter();
        let pins = pins.map(|says| view! { <Pin says=says.clone()/> });
        view! {
            <li>
                <strong>{seat.name.clone()}</strong>
                <span class="labels">{pins.collect_view()}</span>
            </li>
        }
    });
    let marked = marked.collect_view();
    let mutators = board.mutators.iter().map(|id| desk.character_name(id));
    let mutators: Vec<String> = mutators.collect();
    view! {
        <div class="copy">
            <div class="around">
                <ul>{seats.collect_view()}</ul>
            </div>
            {(!marked.is_empty()).then(|| view! { <ul class="marked">{marked}</ul> })}
            {(!mutators.is_empty())
                .then(|| view! { <p class="note">{format!("Also: {}", mutators.join(", "))}</p> })}
        </div>
    }
}

#[component]
fn Copied(seat: CopiedSeat) -> impl IntoView {
    let desk: Desk = expect_context();
    let usual = seat.character.as_ref();
    let usual = usual.and_then(|character| desk.content().side_of(character));
    // As on the board, a side that the character has anyway needs no word.
    let unusual = seat.alignment.filter(|side| Some(*side) != usual);
    let life = match (seat.dead, seat.final_vote_spent) {
        (false, _) => None,
        (true, false) => Some("Dead"),
        (true, true) => Some("Dead, no vote"),
    };
    view! {
        {match seat.character {
            Some(id) => view! { <Token id/> }.into_any(),
            None => view! { <span class="disc"></span> }.into_any(),
        }}
        <Plate name=seat.name pronouns=None/>
        <span class="badges">
            {life.map(|life| view! { <span class="tag end">{life}</span> })}
            {unusual.map(|side| view! { <span class="tag allegiance">{side_name(side)}</span> })}
        </span>
    }
}

/// Everything in a copy, to change or take out.
#[component]
pub fn CopyEditor(
    #[prop(into)] board: Signal<BoardCopy>,
    #[prop(into)] change: Callback<BoardCopy>,
) -> impl IntoView {
    let alter = move |with: &dyn Fn(&mut BoardCopy)| {
        let mut copy = board.get_untracked();
        with(&mut copy);
        change.run(copy);
    };
    let every = move |with: fn(&mut CopiedSeat)| {
        alter(&|copy| copy.seats.iter_mut().for_each(with));
    };
    let count = Memo::new(move |_| board.with(|board| board.seats.len()));
    let mutators = Memo::new(move |_| board.with(|board| board.mutators.clone()));
    view! {
        <div class="actions">
            <button
                type="button"
                class="quiet"
                on:click=move |_| every(|seat| seat.character = None)
            >
                "Hide characters"
            </button>
            <button
                type="button"
                class="quiet"
                on:click=move |_| every(|seat| seat.alignment = None)
            >
                "Hide sides"
            </button>
            <button type="button" class="quiet" on:click=move |_| every(|seat| seat.markers.clear())>
                "Hide reminder tokens"
            </button>
            <Show when=move || mutators.with(|mutators| !mutators.is_empty())>
                <button
                    type="button"
                    class="quiet"
                    on:click=move |_| alter(&|copy| copy.mutators.clear())
                >
                    "Hide mutators"
                </button>
            </Show>
        </div>
        <div class="copied">
            <For each=move || 0..count.get() key=|at| *at let(at)>
                <SeatEditor board change at/>
            </For>
        </div>
    }
}

#[component]
fn SeatEditor(board: Signal<BoardCopy>, change: Callback<BoardCopy>, at: usize) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = Memo::new(move |_| {
        let seat = board.with(|board| board.seats.get(at).cloned());
        seat.unwrap_or_default()
    });
    let alter = move |with: &dyn Fn(&mut CopiedSeat)| {
        let mut copy = board.get_untracked();
        if let Some(seat) = copy.seats.get_mut(at) {
            with(seat);
        }
        change.run(copy);
    };
    let about = move || {
        let seat = seat.get();
        let mut words = Vec::new();
        words.extend(seat.character.map(|id| desk.character_name(&id)));
        words.extend(seat.alignment.map(|side| side_name(side).to_string()));
        match seat.markers.len() {
            0 => {}
            1 => words.push("1 reminder token".into()),
            count => words.push(format!("{count} reminder tokens")),
        }
        words.join(" · ")
    };
    let characters = move || {
        let teams = desk.teams(TeamKind::Player).into_iter();
        let teams = teams.chain(desk.teams(TeamKind::Traveller));
        let teams = teams.map(|(team, characters)| {
            let characters = characters.into_iter();
            let options = characters.map(|character| (character.id, character.name));
            (team, options.collect::<Vec<_>>())
        });
        teams.collect::<Vec<_>>()
    };
    let set_character = move |id: String| {
        let id = (!id.is_empty()).then_some(id);
        // Its usual side, unless that stays a secret.
        let usual = id.as_ref().and_then(|id| desk.content().side_of(id));
        alter(&|seat| {
            seat.character.clone_from(&id);
            if seat.alignment.is_some() && usual.is_some() {
                seat.alignment = usual;
            }
        });
    };
    let markers = move || {
        let markers = seat.get().markers.into_iter().enumerate();
        markers
            .map(|(place, says)| {
                view! {
                    <button
                        type="button"
                        class="label"
                        title="Take it out"
                        on:click=move |_| alter(&|seat| drop(seat.markers.remove(place)))
                    >
                        <Pin says/>
                        <span aria-hidden="true">"×"</span>
                        <span class="unseen">", take it out"</span>
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <details>
            <summary>
                {move || seat.get().name} " " <span class="note">{about}</span>
            </summary>
            <div class="pairs">
                <label>
                    <span>"Character"</span>
                    <Select
                        value=Signal::derive(move || seat.get().character.unwrap_or_default())
                        change=set_character
                        options=Signal::derive(|| with_none("Hidden", Vec::new()))
                        groups=Signal::derive(characters)
                    />
                </label>
                <label>
                    <span>"Side"</span>
                    <Select
                        value=Signal::derive(move || side_value(seat.get().alignment).to_string())
                        change=move |value: String| {
                            alter(&|seat| seat.alignment = side(&value))
                        }
                        options=Signal::derive(|| {
                            let mut sides = sides();
                            sides[0].1 = "Hidden".into();
                            sides
                        })
                    />
                </label>
                <label class="check">
                    <Check
                        checked=Signal::derive(move || seat.get().dead)
                        change=move |dead| alter(&|seat| seat.dead = dead)
                    />
                    <span>"Dead"</span>
                </label>
                <label class="check">
                    <Check
                        checked=Signal::derive(move || seat.get().final_vote_spent)
                        change=move |spent| alter(&|seat| seat.final_vote_spent = spent)
                    />
                    <span>"Final vote used"</span>
                </label>
            </div>
            <div class="labels">{markers}</div>
        </details>
    }
}
