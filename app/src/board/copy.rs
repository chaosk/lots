//! A copy of the board in a night message. It is the same circle as on the board,
//! with the same ways to change it, but only the copy changes. It says only what
//! is left in it.

use std::sync::Arc;

use leptos::context::Provider;
use leptos::ev::KeyboardEvent;
use leptos::prelude::*;
use leptos::web_sys::Element;
use lots_types::sessions::command::{Command, Says};
use lots_types::sessions::content::{Content, TeamKind};
use lots_types::sessions::game::{MOST_REMINDERS, Phase, Reminder, Seat, make_room};
use lots_types::sessions::messages::BoardCopy;
use lots_types::sessions::view::Board;
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::art::{Icon, Small};
use super::characters::ChangeCharacter;
use super::desk::Desk;
use super::faces::Seats;
use super::link::new_id;
use super::reminders::Choosing;
use super::seat::Sheet;
use super::seen::Kind;

/// What the board would be if it said only what the copy does.
fn board_of(desk: Desk, copy: BoardCopy) -> Board {
    let content = desk.content();
    let seats = copy.seats.into_iter().map(|seat| {
        let reminders = seat.reminders.into_iter().map(reminder);
        Seat {
            id: new_id(),
            traveller: is_traveller(&content, seat.character.as_ref()),
            name: seat.name,
            dealt: None,
            character: seat.character,
            alignment: seat.alignment,
            dead: seat.dead,
            unannounced: None,
            final_vote_spent: seat.final_vote_spent,
            spent_in_secret: false,
            reminders: reminders.collect(),
        }
    });
    let board = untrack(|| desk.board());
    Board {
        // They are only written and read at night, but stay for storytellers.
        phase: Phase::Night { number: 1 },
        seats: seats.collect(),
        mutators: copy.mutators,
        votes: Vec::new(),
        marked: None,
        hands: Vec::new(),
        reveal: None,
        played_as: Default::default(),
        messages: Vec::new(),
        earlier_messages: 0,
        sitters: Default::default(),
        pronouns: Default::default(),
        managing: None,
        ..(*board).clone()
    }
}

fn reminder(says: Says) -> Reminder {
    Reminder {
        id: new_id(),
        says,
        turned: false,
        cause: false,
        placed: 0,
    }
}

fn is_traveller(content: &Content, character: Option<&String>) -> bool {
    let team = character.and_then(|id| content.team_of(id));
    team.is_some_and(|team| team.kind == TeamKind::Traveller)
}

/// Does to a copy what the server does to the board.
pub fn change(board: &mut Board, content: RwSignal<Option<Arc<Content>>>, command: Command) {
    let content = content.get_untracked();
    let mut with = |id: Uuid, change: &dyn Fn(&mut Seat)| {
        if let Some(seat) = board.seats.iter_mut().find(|seat| seat.id == id) {
            change(seat);
        }
    };
    match command {
        Command::SetCharacter { seat, character } => with(seat, &|seat| {
            let Some(content) = &content else {
                return;
            };
            seat.traveller = is_traveller(content, character.as_ref());
            seat.alignment = character.as_ref().and_then(|id| content.side_of(id));
            seat.character.clone_from(&character);
        }),
        Command::SetAlignment { seat, alignment } => with(seat, &|seat| seat.alignment = alignment),
        Command::MarkDeath { seat } => with(seat, &|seat| seat.dead = true),
        Command::MarkReturn { seat } => with(seat, &|seat| {
            (seat.dead, seat.final_vote_spent) = (false, false);
        }),
        Command::SetFinalVote { seat, spent } => with(seat, &|seat| seat.final_vote_spent = spent),
        Command::AddReminder {
            seat,
            says,
            duplicates,
            ..
        } => {
            let Some(content) = &content else {
                return;
            };
            let full = board.seats.iter().find(|one| one.id == seat);
            if full.is_none_or(|one| one.reminders.len() >= MOST_REMINDERS) {
                return;
            }
            let places = board.seats.iter_mut().map(|one| &mut one.reminders);
            let placed = make_room(content, places.collect(), &says, duplicates);
            if let Some(seat) = board.seats.iter_mut().find(|one| one.id == seat) {
                seat.reminders.push(Reminder {
                    placed,
                    ..reminder(says)
                });
            }
        }
        Command::RewriteReminder { reminder, text } => {
            let mut reminders = board.seats.iter_mut().flat_map(|seat| &mut seat.reminders);
            if let Some(found) = reminders.find(|one| one.id == reminder) {
                found.says = Says::Custom { text };
            }
        }
        Command::RemoveReminder { reminder } => {
            for seat in &mut board.seats {
                seat.reminders.retain(|one| one.id != reminder);
            }
        }
        // Nothing else can be pressed in a copy.
        _ => {}
    }
}

/// The circle, and what opens from it.
#[component]
fn Circle(desk: Desk) -> impl IntoView {
    // The first Escape closes what is open in the copy, and not all of it.
    let escaped = move |event: KeyboardEvent| {
        let open = desk.chosen.with_untracked(Option::is_some) || desk.opened.any();
        let target = event.target();
        let target = target.and_then(|target| target.dyn_into::<Element>().ok());
        let elsewhere = target.is_some_and(|target| {
            let dialog = target.closest("dialog:not(:has(.copied))");
            dialog.ok().flatten().is_some()
        });
        if event.key() == "Escape" && open && !elsewhere {
            event.prevent_default();
            event.stop_propagation();
            desk.chosen.set(None);
            desk.opened.close();
        }
    };
    view! {
        <div class="copied" on:keydown=escaped>
            <Seats/>
            <Sheet/>
            <ChangeCharacter/>
            <Choosing/>
        </div>
    }
}

/// A copy to look at.
#[component]
pub fn Drawn(board: BoardCopy) -> impl IntoView {
    let desk: Desk = expect_context();
    let mutators = board.mutators.iter().map(|id| desk.character_name(id));
    let mutators = mutators.collect::<Vec<_>>().join(", ");
    let desk = desk.copy(board_of(desk, board), Kind::Watcher);
    view! {
        <div class="copy">
            <Provider value=desk>
                <Circle desk/>
            </Provider>
            {(!mutators.is_empty())
                .then(|| view! { <p class="note">{format!("Also: {mutators}")}</p> })}
        </div>
    }
}

/// One that is being changed.
#[derive(Clone, Copy)]
pub struct Copying(Desk);

impl Copying {
    pub fn new(desk: Desk, copy: BoardCopy) -> Self {
        Self(desk.copy(board_of(desk, copy), Kind::Storyteller))
    }

    /// As it is now.
    pub fn board(self) -> BoardCopy {
        let board = untrack(|| self.0.board());
        BoardCopy::of(&board.seats, &board.mutators)
    }
}

#[component]
pub fn CopyEditor(copying: Copying) -> impl IntoView {
    let Copying(desk) = copying;
    let mutators = desk.part(|board| board.mutators.clone());
    let take_out = move |id: String| {
        desk.link.seen.update(|seen| {
            if let Some(seen) = seen {
                let board = Arc::make_mut(&mut seen.board);
                board.mutators.retain(|one| *one != id);
            }
        });
    };
    let mutator = move |id: String| {
        let name = desk.character_name(&id);
        view! {
            <button
                type="button"
                class="part"
                title="Take it out"
                on:click=move |_| take_out(id.clone())
            >
                <Small icon=Icon::Mask/>
                <span>{name}</span>
                <span class="unseen">", take it out"</span>
            </button>
        }
    };
    view! {
        <Provider value=desk>
            <Circle desk/>
        </Provider>
        <Show when=move || mutators.with(|mutators| !mutators.is_empty())>
            <div class="parts">
                {move || mutators.get().into_iter().map(mutator).collect_view()}
            </div>
        </Show>
    }
}
