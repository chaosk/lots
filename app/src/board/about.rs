//! The session itself: its code, the link that others need, and who is in it.

use leptos::html::Input;
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::part::Part;
use lots_types::sessions::session::Access;
use lots_types::sessions::view::PersonHere;
use uuid::Uuid;

use super::desk::Desk;
use super::dialogs::Ask;
use super::fields::Check;
use crate::api;
use crate::pages::{Task, Trouble, typed};

/// Nothing at the top of the screen gives the code away, because others may be
/// looking. It is only shown here.
#[component]
pub fn About() -> impl IntoView {
    let desk: Desk = expect_context();
    let code = desk.link.code;
    let copied = RwSignal::new(None::<bool>);
    // What was said about copying is over once it closes.
    let close = move || {
        copied.set(None);
        desk.about.set(false);
    };
    let copy = move |_| {
        let origin = window().location().origin().unwrap_or_default();
        let link = format!("{origin}/sessions/{}", code.get_untracked());
        // Some browsers only allow this during the click itself.
        let clipboard = window().navigator().clipboard();
        // It is missing on pages that are neither https nor on this computer.
        let copying = (!clipboard.is_undefined()).then(|| clipboard.write_text(&link));
        leptos::task::spawn_local(async move {
            let done = match copying {
                Some(copying) => wasm_bindgen_futures::JsFuture::from(copying).await.is_ok(),
                None => false,
            };
            copied.try_set(Some(done));
        });
    };
    let said = move || {
        copied.get().map(|done| match done {
            true => "Link copied.",
            false => "That didn't work. Copy it from the address bar.",
        })
    };
    view! {
        <Ask open=desk.about close=move |()| close() label="This session">
            <div class="about">
                <h2>"This session"</h2>
                <p>"Code: " <strong class="code">{code}</strong></p>
                <p class="note" role="status">{said}</p>
                <div class="actions">
                    <button type="button" on:click=copy>"Copy link"</button>
                    <button type="button" class="quiet" on:click=move |_| close()>"Close"</button>
                </div>
                {desk.runs().then(|| view! { <Managing/> })}
            </div>
        </Ask>
    }
}

/// Who may come in, and who is here. Only for storytellers.
#[component]
fn Managing() -> impl IntoView {
    let desk: Desk = expect_context();
    let locked = desk.part(|board| {
        let managing = board.managing.as_ref();
        managing.is_some_and(|managing| managing.locked)
    });
    let people = desk.part(|board| {
        let managing = board.managing.as_ref();
        managing
            .map(|managing| managing.people.clone())
            .unwrap_or_default()
    });
    let removed = desk.part(|board| {
        let managing = board.managing.as_ref();
        managing
            .map(|managing| managing.removed.clone())
            .unwrap_or_default()
    });
    let ids = Memo::new(move |_| {
        people.with(|people| people.iter().map(|one| one.id).collect::<Vec<_>>())
    });
    view! {
        <fieldset disabled=move || !desk.live()>
            <p class="trouble" role="alert">{move || desk.link.refused.get()}</p>
            <h3>"People"</h3>
            <ul class="people">
                <For each=move || ids.get() key=|id| *id let(id)>
                    <Person id people/>
                </For>
            </ul>
            <Show when=move || !removed.with(|removed| removed.is_empty())>
                <h3>"Removed"</h3>
                <ul class="people">
                    <For each=move || removed.get() key=Clone::clone let((person, name))>
                        <li>
                            <span>{name.clone()}</span>
                            <button
                                type="button"
                                class="quiet"
                                aria-label=format!("Let {name} back in")
                                on:click=move |_| desk.send(Command::LetBackIn { person })
                            >
                                "Let back in"
                            </button>
                        </li>
                    </For>
                </ul>
            </Show>
            <label class="check">
                <Check checked=locked change=move |locked| desk.send(Command::Lock { locked })/>
                <span>"Lock the session, so that nobody new can come in"</span>
            </label>
            <ChangeCode/>
        </fieldset>
    }
}

#[component]
fn Person(id: Uuid, people: Memo<Vec<PersonHere>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let person =
        Memo::new(move |_| people.with(|people| people.iter().find(|one| one.id == id).cloned()));
    let name = move || person.get().map(|person| person.name).unwrap_or_default();
    let what = move || {
        let person = person.get()?;
        let part = match person.part {
            Part::Storyteller => "Storyteller".to_string(),
            Part::Player { .. } => "Player".into(),
            Part::Spectator if person.board == Some(Access::Granted) => {
                "Spectator, sees the board".into()
            }
            Part::Spectator => "Spectator".into(),
        };
        let you = person.you.then_some(", you");
        let away = person.away.map(|_| ", away");
        let invited = person.invited.then_some(", invited to be a storyteller");
        let rest = [you, away, invited].into_iter().flatten();
        Some(rest.fold(part, |all, one| all + one))
    };
    let alone = Memo::new(move |_| {
        let tellers = |people: &Vec<PersonHere>| {
            let tellers = people.iter().filter(|one| one.part == Part::Storyteller);
            tellers.count()
        };
        people.with(tellers) < 2
    });
    let act = move |text: &'static str, class: &'static str, command: Command| {
        view! {
            <button type="button" class=class on:click=move |_| desk.send(command.clone())>
                {text}
            </button>
        }
    };
    let actions = move || {
        let person = person.get()?;
        if person.you {
            return (!alone.get()).then(|| act("Step down", "quiet", Command::StepDown).into_any());
        }
        let seat = match person.part {
            Part::Player { seat } => {
                Some(act("Free the seat", "quiet", Command::FreeSeat { seat }))
            }
            _ => None,
        };
        let invite = match (person.part, person.invited) {
            (Part::Storyteller, _) => None,
            (_, false) => Some(act(
                "Invite as storyteller",
                "quiet",
                Command::Invite { person: id },
            )),
            (_, true) => {
                let command = Command::TakeBackInvitation { person: id };
                Some(act("Take the invitation back", "quiet", command))
            }
        };
        let answer = |agree| Command::AnswerBoardRequest { person: id, agree };
        let board = match person.board {
            None => ().into_any(),
            Some(Access::Asked) => view! {
                {act("Show the board", "quiet", answer(true))}
                {act("Decline to show it", "quiet", answer(false))}
            }
            .into_any(),
            Some(Access::Granted) => act(
                "Stop showing the board",
                "quiet",
                Command::WithdrawBoard { person: id },
            )
            .into_any(),
        };
        let remove = act(
            "Remove from the session",
            "danger",
            Command::RemovePerson { person: id },
        );
        Some(view! { {seat} {invite} {board} {remove} }.into_any())
    };
    let nothing = move || person.get().is_none_or(|person| person.you && alone.get());
    let who = move || {
        view! {
            <strong>{name}</strong>
            " "
            <span class="note">{what}</span>
        }
    };
    view! {
        <li>
            <Show
                when=move || !nothing()
                fallback=move || view! { <span>{who()}</span> }
            >
                <details>
                    <summary>{who()}</summary>
                    <div class="actions">{actions}</div>
                </details>
            </Show>
        </li>
    }
}

/// Another code, after which the old one opens nothing. Everyone here stays.
#[component]
fn ChangeCode() -> impl IntoView {
    let desk: Desk = expect_context();
    let task = Task::new();
    let field = NodeRef::<Input>::new();
    let changed = RwSignal::new(false);
    let change = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        changed.set(false);
        let code = typed(field);
        task.run(api::change_code(desk.link.id(), code), move |()| {
            changed.set(true)
        });
    };
    let offer = move |_| {
        if let Some(field) = field.get_untracked() {
            field.set_value(&api::random_session_code());
        }
    };
    view! {
        <details>
            <summary>"Change the code"</summary>
            <p class="note">
                "The old code and link stop working, and everyone here stays. Others could guess a \
                 short or common code."
            </p>
            <form class="row" on:submit=change>
                <input
                    node_ref=field
                    aria-label="New code"
                    placeholder="New code"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    required
                />
                <button type="submit" disabled=move || task.waits()>"Change"</button>
            </form>
            <button type="button" class="quiet" on:click=offer>"Make one up"</button>
            <Trouble task/>
            <p class="note" role="status">{move || changed.get().then_some("Changed.")}</p>
        </details>
    }
}
