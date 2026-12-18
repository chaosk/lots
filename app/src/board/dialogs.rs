//! Questions that need an answer before anything happens.

use leptos::ev::MouseEvent;
use leptos::html::Dialog;
use leptos::prelude::*;
use lots_types::sessions::command::Warning;
use lots_types::sessions::content::Side;
use uuid::Uuid;

use super::desk::Desk;
use super::motion::{last, linger};

/// A dialog that is open while `open` is. Escape and pressing beside it close it.
#[component]
pub fn Ask(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] close: Callback<()>,
    #[prop(default = "Confirm")] label: &'static str,
    /// Whether it asks nothing, so that it has no buttons that close it.
    #[prop(optional)]
    plain: bool,
    children: ChildrenFn,
) -> impl IntoView {
    let element = NodeRef::<Dialog>::new();
    Effect::new(move |_| {
        let Some(dialog) = element.get() else {
            return;
        };
        match (open.get(), dialog.open()) {
            (true, false) => drop(dialog.show_modal()),
            (false, true) => dialog.close(),
            _ => {}
        }
    });
    let cancelled = move |_| {
        // This comes a moment late. By then it may be open again.
        let shown = element.get_untracked().is_some_and(|dialog| dialog.open());
        if open.get_untracked() && !shown {
            close.run(());
        }
    };
    // The space around a dialog belongs to it too. Both ends of a press count, so
    // that selecting text in it doesn't.
    let beside = move |event: &MouseEvent| {
        let frame = element
            .get_untracked()
            .map(|dialog| dialog.get_bounding_client_rect());
        let on_it = event.target() == event.current_target();
        let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
        on_it
            && frame.is_some_and(|frame| {
                !((frame.left()..=frame.right()).contains(&x)
                    && (frame.top()..=frame.bottom()).contains(&y))
            })
    };
    let shown = linger(open);
    let began_beside = StoredValue::new(false);
    let released = move |event: MouseEvent| {
        if began_beside.get_value() && beside(&event) {
            close.run(());
        }
    };
    view! {
        <dialog
            node_ref=element
            aria-label=label
            on:close=cancelled
            on:mousedown=move |event| began_beside.set_value(beside(&event))
            on:click=released
        >
            <Show when=move || shown.get()>
                {children()}
                // For those who can't press beside it. It shows once the keyboard
                // is on it.
                {plain
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                class="quiet unseen"
                                on:click=move |_| close.run(())
                            >
                                "Close"
                            </button>
                        }
                    })}
            </Show>
        </dialog>
    }
}

/// Such as "Ada, Bo and Cy".
pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [others @ .., last] => format!("{} and {last}", others.join(", ")),
    }
}

fn explain(desk: Desk, warning: &Warning) -> String {
    let name = |seat: &Uuid| desk.name(*seat);
    let limits = desk.content().votes.nominations;
    let often = |limit: Option<u32>| match limit {
        Some(2..) => " as often as the rules allow",
        _ => "",
    };
    match warning {
        Warning::HasNominated { seat } => {
            let often = often(limits.made);
            format!("{} has already nominated{often} today.", name(seat))
        }
        Warning::WasNominated { seat } => {
            let often = often(limits.received);
            format!("{} has already been nominated{often} today.", name(seat))
        }
        Warning::DeadNominator { seat } => format!("{} is dead.", name(seat)),
        Warning::DuplicateCharacter { character } => {
            format!(
                "{} would be in play more than once, which nothing here allows.",
                desk.character_name(character)
            )
        }
        Warning::BluffInPlay { character } => {
            format!(
                "{} is in play, or isn't {}.",
                desk.character_name(character),
                desk.side_name(Side::Good).to_lowercase()
            )
        }
        Warning::SeatsWithoutCharacters { seats: 1 } => "One player has no character yet.".into(),
        Warning::SeatsWithoutCharacters { seats } => {
            format!("{seats} players have no character yet.")
        }
        Warning::ClearsSeats => {
            "Every seat will be gone, with its character, reminder tokens and everything else."
                .into()
        }
        Warning::ClearsGame => {
            "This clears the game. Everyone keeps their seat and name, and everything else goes."
                .into()
        }
        Warning::NewGame => "This ends the game and starts a new one. Everyone keeps their seat \
                             and is sent a new character; deaths, reminder tokens and votes go."
            .into(),
        Warning::CharactersSeen => {
            "Players have already seen their characters. They would be sent new ones.".into()
        }
        Warning::NightChats { seats } => {
            let names: Vec<String> = seats.iter().map(name).collect();
            format!(
                "{} would be cut off from a private chat with a storyteller.",
                listed(&names)
            )
        }
        Warning::UnopenedMessages { seats } => {
            let names: Vec<String> = seats.iter().map(name).collect();
            let (haven, theirs) = if names.len() == 1 {
                ("hasn't", "It")
            } else {
                ("haven't", "They")
            };
            format!(
                "{} {haven} opened a night message. {theirs} will be gone for them by day.",
                listed(&names)
            )
        }
        Warning::ShufflesGame => "The game is under way. Everyone gets a new place.".into(),
    }
}

/// A command that breaks a usual rule. The storyteller decides.
#[component]
pub fn Doubt() -> impl IntoView {
    let desk: Desk = expect_context();
    let doubt = desk.link.doubt;
    let asked = last(move || doubt.get());
    let sure = move |_| {
        if let Some((command, warnings)) = doubt.get_untracked() {
            doubt.set(None);
            desk.link.insist(command, warnings);
        }
    };
    view! {
        <Ask open=Signal::derive(move || doubt.get().is_some()) close=move |()| doubt.set(None)>
            <h2>"Are you sure?"</h2>
            {move || {
                asked
                    .get()
                    .map(|(_, warnings)| {
                        warnings
                            .iter()
                            .map(|warning| view! { <p>{explain(desk, warning)}</p> })
                            .collect_view()
                    })
            }}
            <div class="actions">
                <button type="button" on:click=sure>"Do it anyway"</button>
                <button type="button" class="quiet" on:click=move |_| doubt.set(None)>
                    "Cancel"
                </button>
            </div>
        </Ask>
    }
}
