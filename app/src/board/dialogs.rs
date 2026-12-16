//! Questions that need an answer before anything happens.

use leptos::html::Dialog;
use leptos::prelude::*;
use lots_types::sessions::command::Warning;
use uuid::Uuid;

use super::desk::Desk;

/// A dialog that is open while `open` is. Escape closes it.
#[component]
pub fn Ask(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] close: Callback<()>,
    #[prop(default = "Confirm")] label: &'static str,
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
    view! {
        <dialog node_ref=element on:close=cancelled aria-label=label>
            <Show when=move || open.get()>{children()}</Show>
        </dialog>
    }
}

fn explain(desk: Desk, warning: &Warning) -> String {
    let name = |seat: &Uuid| desk.name(*seat);
    match warning {
        Warning::HasNominated { seat } => format!("{} has already nominated today.", name(seat)),
        Warning::WasNominated { seat } => {
            format!("{} has already been nominated today.", name(seat))
        }
        Warning::DeadNominator { seat } => format!("{} is dead.", name(seat)),
        Warning::FinalVoteSpent { seat } => {
            format!("{} is dead and has used their final vote.", name(seat))
        }
        Warning::DuplicateCharacter { character } => {
            format!(
                "{} would be in play more than once, which nothing here allows.",
                desk.character_name(character)
            )
        }
        Warning::BluffInPlay { character } => {
            format!(
                "{} is in play, or isn't good.",
                desk.character_name(character)
            )
        }
        Warning::SeatsWithoutCharacters { seats: 1 } => "One player has no character yet.".into(),
        Warning::SeatsWithoutCharacters { seats } => {
            format!("{seats} players have no character yet.")
        }
        Warning::ClearsSeats => {
            "Every seat will be gone, with its character, markers and everything else.".into()
        }
        Warning::ClearsGame => {
            "This clears the game. Everyone keeps their seat and name, and everything else goes."
                .into()
        }
        Warning::ShufflesGame => "The game is under way. Everyone gets a new place.".into(),
    }
}

/// A command that breaks a usual rule. The storyteller decides.
#[component]
pub fn Doubt() -> impl IntoView {
    let desk: Desk = expect_context();
    let doubt = desk.link.doubt;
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
                doubt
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
