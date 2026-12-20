//! Pointing votes (007): those taking part press a seat to point at it, and see
//! everyone's arrows. A 3-2-1 countdown fixes them.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::{Time, Trait};
use lots_types::sessions::game::Phase;
use uuid::Uuid;

use super::desk::{Desk, find, open_vote};

/// The arrows of the pointing vote that this page receives, if any.
pub fn arrows(desk: Desk) -> Memo<Vec<(Uuid, Uuid)>> {
    let arrows = desk.part(|board| {
        let pointing = board.pointing.as_ref();
        pointing.map(|one| one.arrows.iter().map(|(from, at)| (*from, *at)).collect())
    });
    Memo::new(move |_| arrows.get().unwrap_or_default())
}

/// A press on a seat while this player may point: an arrow at it, or the arrow
/// taken back from it. Whether it was that.
pub fn point(desk: Desk, at: Uuid) -> bool {
    let Some(own) = desk.own_seat().get_untracked() else {
        return false;
    };
    let board = desk.board();
    let Some(pointing) = &board.pointing else {
        return false;
    };
    if !pointing.taking_part.contains(&own) || pointing.frozen(desk.link.time()) {
        return false;
    }
    let again = pointing.arrows.get(&own) == Some(&at);
    desk.send(Command::Point {
        at: (!again).then_some(at),
    });
    true
}

pub fn time(phase: Phase) -> Time {
    match phase {
        Phase::Setup => Time::Pregame,
        Phase::Day { .. } => Time::Day,
        Phase::Night { .. } => Time::Night,
        Phase::Ended => Time::Never,
    }
}

/// For storytellers, in the popover of a seat whose character has the trait.
#[component]
pub fn StartPointing(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let character = desk.part(move |board| find(board, id)?.character.clone());
    let done = Callback::new(move |()| desk.chosen.set(None));
    view! { <super::actions::Abilities character done/> }
}

/// A pointing vote from this character, for storytellers, at its trait's time,
/// while nothing else is voted on. `done` follows the press.
#[component]
pub fn StartPointingFor(
    #[prop(into)] character: Signal<Option<String>>,
    #[prop(optional, into)] done: Option<Callback<()>>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let now = desk.part(|board| {
        let free = open_vote(board).is_none() && board.pointing.is_none();
        free.then_some(board.phase)
    });
    let offered = Memo::new(move |_| {
        let (character, phase) = (character.get()?, now.get()?);
        points_now(desk, &character, phase).then_some(character)
    });
    let start = move |_| {
        if let Some(character) = offered.get_untracked() {
            desk.send(Command::StartPointing { character });
            if let Some(done) = done {
                done.run(());
            }
        }
    };
    view! {
        <Show when=move || desk.runs() && offered.get().is_some()>
            <button type="button" class="quiet" disabled=move || !desk.live() on:click=start>
                "Start pointing"
            </button>
        </Show>
    }
}

/// Whether this character's trait lets a pointing vote start in this phase.
fn points_now(desk: Desk, character: &str, phase: Phase) -> bool {
    let content = desk.content();
    let found = content.character(character);
    found.is_some_and(|found| {
        found.traits.iter().any(
            |one| matches!(one, Trait::Pointing { time: when, .. } if when.allows(time(phase))),
        )
    })
}

fn arrows_word(count: usize) -> String {
    match count {
        1 => "1 arrow".into(),
        _ => format!("{count} arrows"),
    }
}

/// In the middle of the circle: whose trait it is, who has the most arrows, the
/// countdown, and for storytellers what to do with it.
#[component]
pub fn PointingPanel() -> impl IntoView {
    let desk: Desk = expect_context();
    let pointing = desk.part(|board| board.pointing.clone());
    let own = desk.own_seat();
    let title = move || {
        let character = pointing.with(|one| one.as_ref().map(|one| one.character.clone()))?;
        Some(format!("Pointing: {}", desk.character_name(&character)))
    };
    let most = move || {
        let (seats, count) = pointing.with(|one| one.as_ref().map(|one| one.most()))?;
        let names: Vec<String> = seats.iter().map(|seat| desk.name(*seat)).collect();
        Some(match names.as_slice() {
            [] => "Nobody is pointed at yet".to_string(),
            [name] => format!("{name}: {}", arrows_word(count)),
            names => format!("{}: {} each", names.join(" and "), arrows_word(count)),
        })
    };
    let frozen_at = Memo::new(move |_| pointing.with(|one| one.as_ref()?.frozen_at));
    let left = move || Some(frozen_at.get()? - desk.link.now.get());
    let countdown = move || {
        left().map(|left| match left {
            1.. => ((left + 999) / 1000).to_string(),
            _ => "Fixed".to_string(),
        })
    };
    let points = move || {
        let own = own.get();
        let open = left().is_none_or(|left| left > 0);
        open && pointing.with(|one| {
            one.as_ref()
                .is_some_and(|one| own.is_some_and(|own| one.taking_part.contains(&own)))
        })
    };
    let send = move |command: Command| move |_| desk.send(command.clone());
    view! {
        <div class="pointing-vote">
            <h2>{title}</h2>
            <p class="most" role="status">{most}</p>
            <Show when=move || frozen_at.get().is_some()>
                <strong class="countdown" role="timer">{countdown}</strong>
            </Show>
            <Show when=points>
                <p class="note">"Press a seat to point at them. Press it again to take your arrow back."</p>
            </Show>
            <Show when=move || desk.runs()>
                <div class="actions">
                    <button
                        type="button"
                        disabled=move || !desk.live() || frozen_at.get().is_some()
                        on:click=send(Command::FreezePointing)
                    >
                        "Count down"
                    </button>
                    <button
                        type="button"
                        class="quiet"
                        disabled=move || !desk.live()
                        on:click=send(Command::EndPointing)
                    >
                        "End"
                    </button>
                </div>
            </Show>
        </div>
    }
}
