//! Reminder tokens: the stack beside each seat, and choosing new ones. Players
//! have the same for their own notes.

use leptos::html::{Input, Textarea};
use leptos::prelude::*;
use leptos::web_sys::PointerEvent;
use lots_types::sessions::command::{Command, Says};
use lots_types::sessions::content::Character;
use lots_types::sessions::game::{Phase, Reminder};
use uuid::Uuid;

use super::art::{Curved, Icon, Small};
use super::desk::{Desk, in_play, reminders};
use super::dialogs::Ask;
use super::faces::Picture;
use super::motion::{last, linger};

/// What the dialog about a reminder token is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Reminding {
    /// A new one for this seat.
    New(Uuid),
    /// Other words for one that someone wrote.
    Rewrite { id: Uuid, text: String },
}

/// Which of them are open. Only for fingers and the keyboard: for a mouse,
/// pointing at them is enough.
#[derive(Clone, Copy)]
pub struct Opened {
    seat: RwSignal<Option<Uuid>>,
    token: RwSignal<Option<Uuid>>,
}

impl Opened {
    pub fn new() -> Self {
        Self {
            seat: RwSignal::new(None),
            token: RwSignal::new(None),
        }
    }

    pub fn close(self) {
        self.seat.set(None);
        self.token.set(None);
    }

    pub fn any(self) -> bool {
        self.seat.with_untracked(Option::is_some) || self.token.with_untracked(Option::is_some)
    }
}

/// Whether this person can add and change them.
pub fn changes(desk: Desk) -> bool {
    (desk.runs() || desk.plays()) && !desk.ended() && desk.live()
}

pub fn words(says: &Says) -> &str {
    match says {
        Says::Character { label, .. } => label,
        Says::Custom { text } => text,
        Says::Pack { reminder } => reminder,
    }
}

/// One of the rules pack's own tokens, in the colour of its side if it has one.
#[component]
fn PackToken(text: String) -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let found = content
        .reminders
        .iter()
        .find(|one| one.text == text)
        .cloned();
    let side = found.as_ref().and_then(|one| one.side);
    let color = side.and_then(|side| {
        let character_types = content.character_types.iter();
        let mut character_types =
            character_types.filter(|character_type| character_type.side == Some(side));
        character_types
            .next()
            .map(|character_type| character_type.color.clone())
    });
    let image = found.and_then(|one| one.image);
    view! {
        <span class="reminder" style:--type=super::look::tint(color)>
            {image
                .map(|link| {
                    view! {
                        <img referrerpolicy="no-referrer" src=link alt="" draggable="false"/>
                    }
                })}
            <Curved text=text.clone() largest=16.0 steady=true/>
            <span class="unseen">{text}</span>
        </span>
    }
}

fn whose(desk: Desk, says: &Says) -> Option<Character> {
    let Says::Character { character, .. } = says else {
        return None;
    };
    desk.content().character(character).cloned()
}

/// One reminder token, as a circle with its character's picture.
#[component]
pub fn Reminder(says: Says) -> impl IntoView {
    let desk: Desk = expect_context();
    if let Says::Pack { reminder } = &says {
        return view! { <PackToken text=reminder.clone()/> }.into_any();
    }
    let character = whose(desk, &says);
    let color = character.as_ref().and_then(|character| {
        let content = desk.content();
        content
            .character_type(&character.character_type)
            .map(|character_type| character_type.color.clone())
    });
    let own = character.is_none();
    let picture = Signal::stored(character.map(|character| (character, String::new())));
    let text = words(&says).to_string();
    if own {
        return view! {
            <span class="reminder own">
                <span class="says">{text}</span>
            </span>
        }
        .into_any();
    }
    // The words follow the edge, below the picture.
    view! {
        <span class="reminder" style:--type=super::look::tint(color)>
            <Picture character=picture/>
            <Curved text=text.clone() largest=16.0 steady=true/>
            <span class="unseen">{text}</span>
        </span>
    }
    .into_any()
}

/// A seat's reminder tokens, stacked towards the middle of the circle.
#[component]
pub fn Stack(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let opened = desk.opened;
    let reminders = desk.part(move |board| reminders(board, seat));
    let places = Memo::new(move |_| {
        let reminders = reminders.get().into_iter().enumerate();
        reminders
            .map(|(at, reminder)| (reminder.id, at))
            .collect::<Vec<_>>()
    });
    let changes = Memo::new(move |_| changes(desk));
    let open = Memo::new(move |_| opened.seat.get() == Some(seat));
    let count = move || reminders.with(Vec::len);
    let name = move || desk.name(seat);
    let token = move |(id, _): (Uuid, usize)| {
        let reminder = Memo::new(move |_| {
            reminders.with(|reminders| reminders.iter().find(|one| one.id == id).cloned())
        });
        let at = move || {
            let place = places.with(|places| places.iter().find(|(one, _)| *one == id).copied());
            place.map_or(0, |(_, at)| at).to_string()
        };
        view! { <Placed seat reminder at=Signal::derive(at) changes/> }
    };
    view! {
        <Show when=move || changes.get() || (count() > 0)>
            <div class="reminders" class:open=open class:empty=move || count() == 0 style:--count=move || count().to_string()>
                <span class="reach"></span>
                <ul aria-label=move || format!("Reminder tokens of {}", name())>
                    <For each=move || places.get() key=|(id, _)| *id children=token/>
                </ul>
                <Show when=move || changes.get()>
                    <button
                        type="button"
                        class="add"
                        style:--at=move || count().to_string()
                        aria-label=move || format!("Add a reminder token to {}", name())
                        title="Add a reminder token"
                        on:click=move |_| desk.reminding.set(Some(Reminding::New(seat)))
                    >
                        "+"
                    </button>
                </Show>
            </div>
        </Show>
    }
}

#[component]
fn Placed(
    seat: Uuid,
    reminder: Memo<Option<Reminder>>,
    at: Signal<String>,
    changes: Memo<bool>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let opened = desk.opened;
    let id = reminder.with_untracked(|reminder| reminder.as_ref().map(|reminder| reminder.id));
    let id = id.unwrap_or_default();
    // Everyone sees it. To a player, it is the storytellers', and not to change.
    let public = desk.part(move |board| board.public_reminders.contains(&id));
    let changes = Memo::new(move |_| changes.get() && (desk.runs() || !public.get()));
    let says = Memo::new(move |before: Option<&Option<Says>>| {
        reminder
            .get()
            .map(|reminder| reminder.says)
            .or_else(|| before.cloned().flatten())
    });
    let turned =
        Memo::new(move |_| reminder.with(|reminder| reminder.as_ref().is_some_and(|m| m.turned)));
    let text = move || says.with(|says| says.as_ref().map(words).unwrap_or_default().to_string());
    let name = move || {
        let character = says.with(|says| whose(desk, says.as_ref()?))?;
        Some(character.name)
    };
    let own = move || says.with(|says| matches!(says, Some(Says::Custom { .. })));
    let picked = move || opened.token.get() == Some(id);
    let finger = StoredValue::new(false);
    let press = move |_| {
        // The first tap opens the stack, and the next one is for a token in it.
        if finger.get_value() && opened.seat.get_untracked() != Some(seat) {
            opened.seat.set(Some(seat));
            return;
        }
        opened.seat.set(Some(seat));
        opened
            .token
            .update(|token| *token = (*token != Some(id)).then_some(id));
    };
    let turn = move |_| {
        let turned = !turned.get_untracked();
        desk.send(if desk.runs() {
            Command::TurnReminder {
                reminder: id,
                turned,
            }
        } else {
            Command::TurnNote { note: id, turned }
        });
    };
    let remove = move |_| {
        opened.token.set(None);
        desk.send(if desk.runs() {
            Command::RemoveReminder { reminder: id }
        } else {
            Command::RemoveNote { note: id }
        });
    };
    let edit = move |_| {
        let text = untrack(text);
        opened.token.set(None);
        desk.reminding.set(Some(Reminding::Rewrite { id, text }));
    };
    let label = move || {
        let whose = name().map(|name| format!(", {name}")).unwrap_or_default();
        let turned = if turned.get() { ", upside down" } else { "" };
        let public = if public.get() && desk.runs() {
            ", everyone sees it"
        } else {
            ""
        };
        format!("{}{whose}{turned}{public}", text())
    };
    view! {
        <li class:turned=turned class:picked=picked class:public=public style:--at=at>
            <button
                type="button"
                class="pinned"
                aria-label=label
                title=label
                aria-expanded=move || changes.get().then(|| picked().to_string())
                on:pointerdown=move |event: PointerEvent| {
                    finger.set_value(event.pointer_type() == "touch")
                }
                on:click=press
            >
                {move || says.get().map(|says| view! { <Reminder says/> })}
            </button>
                <Show when=move || changes.get()>
                    <span class="does">
                        // Whether it counts is for storytellers to know.
                        <Show when=move || !desk.link.is_copy>
                        <button
                            type="button"
                            aria-label=move || {
                                if turned.get() {
                                    format!("Turn {} back", text())
                                } else {
                                    format!("Turn {} upside down", text())
                                }
                            }
                            title=move || {
                                if turned.get() { "Counts again" } else { "Doesn't count for now" }
                            }
                            on:click=turn
                        >
                            <Small icon=Icon::Turn/>
                        </button>
                        </Show>
                        <Show when=own>
                            <button
                                type="button"
                                aria-label=move || format!("Edit {}", text())
                                title="Edit"
                                on:click=edit
                            >
                                <Small icon=Icon::Edit/>
                            </button>
                        </Show>
                        <button
                            type="button"
                            aria-label=move || format!("Remove {}", text())
                            title="Remove"
                            on:click=remove
                        >
                            <Small icon=Icon::Remove/>
                        </button>
                    </span>
                </Show>
        </li>
    }
}

/// Choosing a new reminder token, or rewriting one.
#[component]
pub fn Choosing() -> impl IntoView {
    let desk: Desk = expect_context();
    let reminding = desk.reminding;
    let close = move || reminding.set(None);
    let now = last(move || reminding.get());
    view! {
        <Ask
            open=Signal::derive(move || reminding.with(Option::is_some))
            close=move |()| close()
            label="Reminder token"
            plain=true
        >
            {move || match now.get()? {
                Reminding::New(seat) => Some(view! { <Chooser seat/> }.into_any()),
                Reminding::Rewrite { id, text } => {
                    let save = move |text: String| {
                        desk.send(
                            if desk.runs() {
                                Command::RewriteReminder { reminder: id, text }
                            } else {
                                Command::RewriteNote { note: id, text }
                            },
                        );
                        close();
                    };
                    Some(
                        view! {
                            <h2>"Edit the reminder token"</h2>
                            <Words text does="Save" done=save/>
                        }
                            .into_any(),
                    )
                }
            }}
        </Ask>
    }
}

/// What every character can be reminded of, or someone's own words.
#[component]
fn Chooser(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let here = desk.part(in_play);
    let all = Memo::new(move |_| {
        let content = desk.content();
        here.with(|here| {
            let characters = content.characters.iter();
            let characters = characters
                .filter(|character| character.on_script || here.contains(&character.id))
                .flat_map(|character| {
                    let here = here.contains(&character.id);
                    let says = character.labels.iter().map(|label| Says::Character {
                        character: character.id.clone(),
                        label: label.clone(),
                    });
                    says.map(move |says| (here, character.name.clone(), says))
                });
            characters.collect::<Vec<_>>()
        })
    });
    let none_here = all.with_untracked(|all| !all.iter().any(|(here, ..)| *here));
    let others = RwSignal::new(none_here);
    let writing = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let field = NodeRef::<Input>::new();
    // A phone's keyboard would cover what there is to choose from.
    Effect::new(move |_| {
        if let Some(field) = field.get().filter(|_| super::has_keyboard()) {
            let _ = field.focus();
        }
    });
    let add = move |says: Says| {
        desk.send(if desk.runs() {
            let cause = false;
            let duplicates = desk.duplicate_reminders.get_untracked();
            Command::AddReminder {
                seat,
                says,
                cause,
                duplicates,
            }
        } else {
            let duplicates = desk.duplicate_reminders.get_untracked();
            Command::AddNote {
                seat,
                says,
                duplicates,
            }
        });
        desk.reminding.set(None);
    };
    let found = move || {
        let wanted = search.get().trim().to_lowercase();
        all.with(|all| {
            let all = all.iter().filter(|(here, name, says)| {
                if wanted.is_empty() {
                    *here != others.get()
                } else {
                    let text = format!("{name} {}", words(says)).to_lowercase();
                    text.contains(&wanted)
                }
            });
            let mut found: Vec<(String, Says)> = all
                .map(|(_, name, says)| (name.clone(), says.clone()))
                .collect();
            // The pack's own are about any seat, so they are under either.
            let content = desk.content();
            let pack = content.reminders.iter();
            let pack = pack.filter(|one| one.text.to_lowercase().contains(&wanted));
            found.extend(pack.map(|one| {
                let side = one
                    .side
                    .map(|side| desk.side_name(side))
                    .unwrap_or_default();
                let reminder = one.text.clone();
                (side, Says::Pack { reminder })
            }));
            found
        })
    };
    let choice = move |(name, says): (String, Says)| {
        let shown = says.clone();
        let text = words(&says).to_string();
        view! {
            <li>
                <button type="button" class="reminds" on:click=move |_| add(says.clone())>
                    <Reminder says=shown/>
                    <strong>{text}</strong>
                    " "
                    <small>{name}</small>
                </button>
            </li>
        }
    };
    let tab = move |which: bool, text: &'static str| {
        let on = move || others.get() == which && search.with(String::is_empty);
        view! {
            <button
                type="button"
                aria-pressed=move || on().to_string()
                on:click=move |_| {
                    search.set(String::new());
                    others.set(which);
                }
            >
                {text}
            </button>
        }
    };
    let (first, second) = if desk.runs() {
        ("In play", "Not in play")
    } else {
        ("Characters you noted", "Others")
    };
    view! {
        <div class="chooser">
            <h2>{move || format!("A reminder token for {}", desk.name(seat))}</h2>
            <Show
                when=move || !writing.get()
                fallback=move || {
                    view! {
                        <Words
                            text=String::new()
                            does="Add"
                            done=move |text| add(Says::Custom { text })
                        />
                    }
                }
            >
                <div class="row">
                    <input
                        node_ref=field
                        type="search"
                        aria-label="Search every reminder token"
                        placeholder="Search"
                        prop:value=search
                        on:input=move |event| search.set(event_target_value(&event))
                    />
                    <button type="button" class="quiet" on:click=move |_| writing.set(true)>
                        "Custom"
                    </button>
                </div>
                <div class="switch" role="group" aria-label="Characters">
                    {tab(false, first)}
                    {tab(true, second)}
                </div>
                <ul class="choosing">{move || found().into_iter().map(choice).collect_view()}</ul>
                <p class="note" role="status">
                    {move || found().is_empty().then_some("Nothing to choose from here.")}
                </p>
            </Show>
        </div>
    }
}

/// Someone's own words.
#[component]
fn Words(text: String, does: &'static str, #[prop(into)] done: Callback<String>) -> impl IntoView {
    let field = NodeRef::<Textarea>::new();
    Effect::new(move |_| {
        if let Some(field) = field.get() {
            let _ = field.focus();
            field.select();
        }
    });
    let send = move || {
        let text = field.get_untracked().map(|field| field.value());
        let text = text.unwrap_or_default();
        if !text.trim().is_empty() {
            // A line of its own has no place on a token.
            done.run(text.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    };
    view! {
        <form on:submit=move |event| {
            event.prevent_default();
            send();
        }>
            <textarea
                node_ref=field
                class="words"
                aria-label="What it says"
                rows="2"
                maxlength="100"
                required
                prop:value=text
                on:keydown=move |event| {
                    if event.key() == "Enter" && !event.is_composing() {
                        event.prevent_default();
                        send();
                    }
                }
            ></textarea>
            <button type="submit">{does}</button>
        </form>
    }
}

/// Offered after a death at night: which character's doing was it? The token goes
/// once the death is announced. Skipping it is fine.
#[component]
pub fn Cause(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let characters = content.characters.iter().filter(|one| one.on_script);
    let reminders: Vec<(String, Says)> = characters
        .flat_map(|character| {
            let labels = character.labels.iter();
            let labels = labels.filter(|label| content.death_reminders.contains(label));
            labels.map(|label| {
                let says = Says::Character {
                    character: character.id.clone(),
                    label: label.clone(),
                };
                (character.name.clone(), says)
            })
        })
        .collect();
    let any = !reminders.is_empty();
    let reminders = StoredValue::new(reminders);
    let asks = Signal::derive(move || {
        any && desk.cause.get() == Some(seat)
            && desk.chosen.get().is_none()
            && matches!(desk.board().phase, Phase::Night { .. })
    });
    let shown = linger(asks);
    let choice = move |(name, says): (String, Says)| {
        let shown = says.clone();
        let text = words(&says).to_string();
        let add = move |_| {
            desk.cause.set(None);
            let (says, cause) = (says.clone(), true);
            let duplicates = desk.duplicate_reminders.get_untracked();
            desk.send(Command::AddReminder {
                seat,
                says,
                cause,
                duplicates,
            });
        };
        view! {
            <li>
                <button type="button" class="reminds" on:click=add>
                    <Reminder says=shown/>
                    <strong>{text}</strong>
                    " "
                    <small>{name}</small>
                </button>
            </li>
        }
    };
    view! {
        <Show when=move || shown.get()>
            <section class="popover cause" class:going=move || !asks.get() aria-label="Cause of death">
                <h2>"What was the cause?"</h2>
                <ul class="choosing">{reminders.get_value().into_iter().map(choice).collect_view()}</ul>
                <button type="button" class="quiet" on:click=move |_| desk.cause.set(None)>
                    "Skip"
                </button>
            </section>
        </Show>
    }
}
