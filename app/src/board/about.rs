//! The session itself: its code, the link that others need, who is in it, and
//! leaving it.

use std::time::Duration;

use leptos::html::Input;
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::part::Part;
use lots_types::sessions::session::Access;
use lots_types::sessions::view::{PersonHere, Sitter};
use uuid::Uuid;

use super::desk::Desk;
use super::dialogs::Ask;
use super::voice::{Loudness, VoiceActions};
use crate::api;
use crate::pages::{Task, Trouble, typed};

/// Nothing at the top of the screen gives the code away, because others may be
/// looking. Even here it is covered until someone points at it.
#[component]
pub fn About() -> impl IntoView {
    let desk: Desk = expect_context();
    let code = desk.link.code;
    // What came of copying or changing it, until this closes.
    let said = RwSignal::new(None::<&'static str>);
    let changing = RwSignal::new(false);
    let close = move || {
        said.set(None);
        changing.set(false);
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
            said.try_set(Some(match done {
                true => "Link copied.",
                false => "That didn't work. Copy it from the address bar.",
            }));
        });
    };
    view! {
        <Ask open=desk.about close=move |()| close() label="This session" plain=true>
            <div class="about">
                <h2>"This session"</h2>
                <div class="code">
                    <span>"Code"</span>
                    <Code/>
                    // A real link would show the code when pointed at.
                    <button type="button" class="link" autofocus on:click=copy>
                        "Copy link"
                        <Outwards/>
                    </button>
                    {desk
                        .runs()
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="link"
                                    aria-label="Change the code"
                                    aria-expanded=move || changing.get().to_string()
                                    on:click=move |_| changing.update(|open| *open = !*open)
                                >
                                    "Change"
                                </button>
                            }
                        })}
                </div>
                <Show when=move || changing.get()>
                    <ChangeCode
                        done=move || {
                            changing.set(false);
                            said.set(Some("Code changed."));
                        }
                    />
                </Show>
                <p class="note" role="status">{move || said.get()}</p>
                {if desk.runs() {
                    view! { <Managing/> }.into_any()
                } else {
                    view! { <Everyone/> }.into_any()
                }}
                <Leaving/>
            </div>
        </Ask>
    }
}

/// The usual sign for something that leads out of here.
#[component]
fn Outwards() -> impl IntoView {
    view! {
        <svg class="outwards" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M6.5 3H3v10h10V9.5M9.5 2.5h4v4M13.5 2.5 7.5 8.5"/>
        </svg>
    }
}

/// Shown while someone points at it or is on it with the keyboard. Without a
/// mouse, a tap does it.
#[component]
fn Code() -> impl IntoView {
    let desk: Desk = expect_context();
    let code = desk.link.code;
    let shown = RwSignal::new(false);
    let label = move || match shown.get() {
        true => format!("Code {}", code.get()),
        false => "Show the code".into(),
    };
    view! {
        <button
            type="button"
            class="secret"
            class:shown=shown
            aria-label=label
            on:pointerenter=move |_| shown.set(true)
            on:pointerleave=move |_| shown.set(false)
            on:focus=move |_| shown.set(true)
            on:blur=move |_| shown.set(false)
            on:click=move |_| shown.set(true)
        >
            {move || if shown.get() { code.get() } else { "••••-••••".into() }}
        </button>
    }
}

/// Only a storyteller has something to lose, which is said first.
#[component]
fn Leaving() -> impl IntoView {
    let desk: Desk = expect_context();
    let after = move || {
        let board = desk.board();
        let people = board.managing.iter().flat_map(|managing| &managing.people);
        let mut others = people.filter(|person| !person.you && person.away.is_none());
        let last = desk.runs() && !others.any(|one| one.part == Part::Storyteller);
        last.then(|| {
            view! {
                <p class="note">
                    "It stays for 15 minutes. If you aren't back by then, it is deleted."
                </p>
            }
        })
    };
    let leave = move |_| {
        if !desk.plays() || !desk.link.state.get_untracked().is_open() {
            return api::load("/");
        }
        desk.send(Command::LeaveSeat);
        // Going at once could lose it on the way. The seat is free in a few
        // minutes even if it never arrives.
        set_timeout(|| api::load("/"), Duration::from_millis(300));
    };
    view! {
        {after}
        <button type="button" class="danger leave-session" on:click=leave>
            "Leave session"
        </button>
    }
}

/// Who is here, and who was sent away. Only for storytellers.
#[component]
fn Managing() -> impl IntoView {
    let desk: Desk = expect_context();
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
        let away = person.away.map(|_| ", disconnected");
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
        let label = format!("{text}: {}", name());
        view! {
            <button
                type="button"
                class=class
                aria-label=label
                on:click=move |_| desk.send(command.clone())
            >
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
    view! {
        <li>
            <span class="who">
                <strong>{name}</strong>
                " "
                <span class="note">{what}</span>
            </span>
            <Loudness who=id name=untrack(name)/>
            <VoiceActions who=id plays=person.with_untracked(|person| {
                person.as_ref().is_some_and(|one| matches!(one.part, Part::Player { .. }))
            })/>
            <span class="actions">{actions}</span>
        </li>
    }
}

/// Who is in the session, for players and spectators: storytellers and players by
/// name, and how many only watch.
#[component]
fn Everyone() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice.part(|talking| {
        let people = talking.people.iter();
        people
            .filter_map(|one| Some((one.seat?, one.id)))
            .collect::<Vec<_>>()
    });
    let rows = desk.part(|board| {
        let tellers = board.storytellers.iter().map(|one| {
            let what = if one.away {
                "Storyteller, disconnected"
            } else {
                "Storyteller"
            };
            (Some(one.id), None, one.name.clone(), what)
        });
        let seated = board.seats.iter().filter_map(|seat| {
            let what = match board.sitters.get(&seat.id)? {
                Sitter::Here => "Player",
                Sitter::Away { .. } => "Player, disconnected",
                Sitter::Nobody => return None,
            };
            Some((None, Some(seat.id), seat.name.clone(), what))
        });
        tellers.chain(seated).collect::<Vec<_>>()
    });
    let watching = desk.part(|board| board.spectators);
    let row =
        move |(teller, seat, name, what): (Option<Uuid>, Option<Uuid>, String, &'static str)| {
            let who = Memo::new(move |_| {
                let by_seat = seat.and_then(|seat| {
                    voice.with(|all| {
                        all.iter()
                            .find(|(one, _)| *one == seat)
                            .map(|(_, who)| *who)
                    })
                });
                teller.or(by_seat)
            });
            let loud_name = name.clone();
            view! {
                <li>
                    <span class="who">
                        <strong>{name}</strong>
                        " "
                        <span class="note">{what}</span>
                    </span>
                    {move || {
                    who.get()
                        .map(|who| {
                            view! {
                                <Loudness who name=loud_name.clone()/>
                                <VoiceActions who plays=seat.is_some()/>
                            }
                        })
                }}
                </li>
            }
        };
    view! {
        <h3>"People"</h3>
        <ul class="people">
            <For each=move || rows.get() key=Clone::clone children=row/>
        </ul>
        <Show when=move || watching.get() != 0>
            <p class="note">
                {move || match watching.get() {
                    1 => "And 1 spectator.".to_string(),
                    many => format!("And {many} spectators."),
                }}
            </p>
        </Show>
    }
}

/// Another code, after which the old one opens nothing. Everyone here stays.
#[component]
fn ChangeCode(done: impl Fn() + Copy + Send + Sync + 'static) -> impl IntoView {
    let desk: Desk = expect_context();
    let task = Task::new();
    let field = NodeRef::<Input>::new();
    let change = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let code = typed(field);
        task.run(api::change_code(desk.link.id(), code), move |()| done());
    };
    let offer = move |_| {
        if let Some(field) = field.get_untracked() {
            field.set_value(&api::random_session_code());
        }
    };
    view! {
        <form class="changing" on:submit=change>
            <div class="row">
                <input
                    node_ref=field
                    aria-label="New code"
                    placeholder="New code"
                    autocomplete="off"
                    autocapitalize="none"
                    spellcheck="false"
                    required
                />
                <button type="submit" disabled=move || task.waits() || !desk.live()>
                    "Change"
                </button>
            </div>
            <button type="button" class="link" on:click=offer>
                "Make one up"
            </button>
            <Trouble task/>
            <p class="note">
                "The old code and link stop working, and everyone here stays. Others could guess a \
                 short or common code."
            </p>
        </form>
    }
}
