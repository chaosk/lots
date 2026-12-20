//! What people here write: to everyone, among spectators, with storytellers, and
//! between players. It is one tray with a tab for each.

use std::collections::{BTreeMap, HashMap};

use leptos::html::{Div, Input};
use leptos::prelude::*;
use lots_types::sessions::part::Part;
use lots_types::sessions::{CHAT_MAX, CHAT_SHOWN_MS, ChatMessage, ONLY_BESIDE, Talk};
use uuid::Uuid;

use super::art::Envelope;
use super::desk::{Desk, time};
use super::dialogs::listed;
use super::link::Passing;
use super::seen::Kind;
use super::voice::Invite;
use crate::Person;
use crate::pages::typed;

/// Which messages are on the screen, and what was read.
#[derive(Clone, Copy)]
pub struct Texts {
    pub open: RwSignal<bool>,
    /// The tab that is open, and whom it is with.
    talk: RwSignal<Talk>,
    /// The name of someone to whom nothing was written yet.
    name: RwSignal<String>,
    /// Whether someone to write to is being chosen.
    choosing: RwSignal<bool>,
    /// When the newest message was written that was seen in each tab.
    read: RwSignal<HashMap<Talk, i64>>,
    /// Counts how often a tab was opened to write in it.
    writes: RwSignal<u32>,
}

impl Texts {
    pub fn new(kind: Kind) -> Self {
        Self {
            open: RwSignal::new(false),
            talk: RwSignal::new(match kind {
                Kind::Storyteller | Kind::Player => Talk::Everyone,
                Kind::Watcher | Kind::Spectator => Talk::Spectators,
            }),
            name: RwSignal::new(String::new()),
            choosing: RwSignal::new(false),
            read: RwSignal::new(HashMap::new()),
            writes: RwSignal::new(0),
        }
    }

    fn show(self, talk: Talk) {
        self.talk.set(talk);
        self.choosing.set(false);
    }

    /// Opens the tab with someone, to write to them. Their seat's details make
    /// space for it.
    fn write(self, desk: Desk, contact: &Contact) {
        desk.chosen.set(None);
        self.name.set(contact.name.clone());
        self.show(contact.talk);
        if !self.open.get_untracked() {
            desk.sheets.toggle(self.open);
        }
        self.writes.update(|count| *count += 1);
    }
}

/// Someone to write to.
#[derive(Clone, Debug, PartialEq)]
struct Contact {
    talk: Talk,
    name: String,
    seat: Option<Uuid>,
    /// Whether text can go to them. Players text only those beside them.
    beside: bool,
}

/// Whoever runs the game, by name. They all share one conversation with a player.
fn tellers(desk: Desk) -> String {
    let you = desk.you();
    let names = you.storytellers.iter().map(|teller| teller.name.clone());
    let names: Vec<_> = names.collect();
    if names.is_empty() {
        "Storyteller".into()
    } else {
        listed(&names)
    }
}

/// Before the name of whoever runs the game.
#[component]
fn Crown() -> impl IntoView {
    view! {
        <svg class="crown" viewBox="0 0 24 24" role="img" aria-label="Storyteller">
            <path d="M3 18.5 1.5 6.5 7.5 11 12 3.5 16.5 11 22.5 6.5 21 18.5Z"></path>
        </svg>
    }
}

/// Whom this person can talk to alone. Players have each other and the
/// storytellers, and storytellers have every player. Players write only to those
/// beside them and to the storytellers (feature 006).
fn contacts(desk: Desk) -> Memo<Vec<Contact>> {
    Memo::new(move |_| {
        let board = desk.board();
        match desk.kind() {
            Kind::Storyteller => {
                let people = board.managing.iter().flat_map(|managing| &managing.people);
                let players = people.filter_map(|person| match person.part {
                    Part::Player { seat } => Some(Contact {
                        talk: Talk::Player { person: person.id },
                        name: person.name.clone(),
                        seat: Some(seat),
                        beside: true,
                    }),
                    _ => None,
                });
                // The other storytellers share one thread.
                let tellers = (board.storytellers.len() > 1).then(|| Contact {
                    talk: Talk::Tellers,
                    name: "Storytellers".into(),
                    seat: None,
                    beside: true,
                });
                players.chain(tellers).collect()
            }
            Kind::Player => {
                let you = desk.you();
                let fellows = you.fellows.iter().map(|one| Contact {
                    talk: Talk::Player { person: one.person },
                    name: desk.name(one.seat),
                    seat: Some(one.seat),
                    beside: one.beside,
                });
                let tellers = Contact {
                    talk: Talk::Storytellers,
                    name: tellers(desk),
                    seat: None,
                    beside: true,
                };
                fellows.chain([tellers]).collect()
            }
            Kind::Watcher | Kind::Spectator => Vec::new(),
        }
    })
}

/// What is still shown. Storytellers see the whole game, and everyone else the
/// last five minutes.
fn shown(desk: Desk) -> Memo<Vec<ChatMessage>> {
    Memo::new(move |_| {
        let since = match desk.kind() {
            Kind::Storyteller => 0,
            _ => desk.link.now.get() - CHAT_SHOWN_MS,
        };
        desk.link.chat.with(|chat| {
            let recent = chat.iter().filter(|message| message.at > since);
            recent.cloned().collect()
        })
    })
}

/// How many messages arrived in each tab since this person last looked.
fn unread(desk: Desk, shown: Memo<Vec<ChatMessage>>) -> Memo<HashMap<Talk, usize>> {
    let Person(person) = expect_context();
    let texts = desk.texts;
    Effect::new(move |_| {
        if !texts.open.get() || texts.choosing.get() {
            return;
        }
        let talk = texts.talk.get();
        let newest = shown.with(|shown| {
            let here = shown.iter().filter(|message| message.talk == talk);
            here.map(|message| message.at).max()
        });
        let known = texts
            .read
            .with_untracked(|read| read.get(&talk).copied().unwrap_or_default());
        if let Some(newest) = newest.filter(|newest| *newest > known) {
            texts.read.update(|read| {
                read.insert(talk, newest);
            });
        }
    });
    Memo::new(move |_| {
        let me = person.with(|me| me.as_ref().map(|me| me.id));
        let mut unread = HashMap::new();
        texts.read.with(|read| {
            shown.with(|shown| {
                for message in shown {
                    let known = read.get(&message.talk).copied().unwrap_or_default();
                    if message.at > known && Some(message.from) != me {
                        *unread.entry(message.talk).or_default() += 1;
                    }
                }
            })
        });
        unread
    })
}

/// New messages from each seat's player to this person alone, by seat.
pub fn unread_by_seat(desk: Desk) -> Memo<BTreeMap<Uuid, (usize, Talk)>> {
    let unread = unread(desk, shown(desk));
    let contacts = contacts(desk);
    Memo::new(move |_| {
        contacts.with(|contacts| {
            unread.with(|unread| {
                let seated = contacts
                    .iter()
                    .filter_map(|one| Some((one.seat?, one.talk)));
                let waiting =
                    seated.filter_map(|(seat, talk)| Some((seat, (*unread.get(&talk)?, talk))));
                waiting.filter(|(_, (count, _))| *count > 0).collect()
            })
        })
    })
}

/// Opens the text messages with someone.
pub fn open_talk(desk: Desk, talk: Talk) {
    let texts = desk.texts;
    texts.show(talk);
    if !texts.open.get_untracked() {
        desk.sheets.toggle(texts.open);
    }
}

/// Whether there is anyone to write to. At a table, the storyteller is alone
/// here.
pub fn is_there(desk: Desk) -> bool {
    let others = |board: &lots_types::sessions::view::Board| {
        let managing = board.managing.as_ref();
        managing.is_some_and(|managing| managing.people.len() > 1)
    };
    desk.kind() != Kind::Storyteller
        || others(&desk.board())
        || desk.link.chat.with(|chat| !chat.is_empty())
}

/// How many messages are waiting in all tabs.
pub fn waiting(desk: Desk) -> Memo<usize> {
    let unread = unread(desk, shown(desk));
    Memo::new(move |_| unread.with(|unread| unread.values().sum()))
}

#[component]
pub fn Count(#[prop(into)] count: Signal<usize>) -> impl IntoView {
    move || {
        let count = count.get();
        (count > 0).then(|| {
            view! {
                <strong class="unread" aria-label=format!("{count} new")>
                    {count}
                </strong>
            }
        })
    }
}

/// The tabs: the two for many people first, then one for each person with whom
/// there are messages, or who was just chosen.
fn tabs(desk: Desk, shown: Memo<Vec<ChatMessage>>) -> Memo<Vec<(Talk, String)>> {
    let texts = desk.texts;
    Memo::new(move |_| {
        let mut tabs = vec![(Talk::Everyone, "Everyone".to_string())];
        let spectators = match desk.kind() {
            Kind::Player => false,
            Kind::Storyteller => {
                let wrote =
                    |shown: &Vec<ChatMessage>| shown.iter().any(|one| one.talk == Talk::Spectators);
                !desk.board().spectators.is_empty() || shown.with(wrote)
            }
            Kind::Watcher | Kind::Spectator => true,
        };
        if spectators {
            tabs.push((Talk::Spectators, "Spectators".into()));
        }
        // Storytellers have their own, while there is more than one of them.
        let several = desk.runs() && desk.board().storytellers.len() > 1;
        if several || shown.with(|shown| shown.iter().any(|one| one.talk == Talk::Tellers)) {
            tabs.push((Talk::Tellers, "Storytellers".into()));
        }
        let mut add = |talk: Talk, name: String| {
            if !tabs.iter().any(|(there, _)| *there == talk) {
                tabs.push((talk, name));
            }
        };
        shown.with(|shown| {
            for message in shown {
                match message.talk {
                    Talk::Storytellers => add(message.talk, tellers(desk)),
                    talk @ (Talk::Player { .. } | Talk::Between { .. }) => {
                        add(talk, message.with.clone().unwrap_or_default());
                    }
                    Talk::Everyone | Talk::Spectators | Talk::Tellers => {}
                }
            }
        });
        match texts.talk.get() {
            Talk::Storytellers => add(Talk::Storytellers, tellers(desk)),
            talk @ Talk::Player { .. } => add(talk, texts.name.get()),
            _ => {}
        }
        tabs
    })
}

#[component]
pub fn TextPane() -> impl IntoView {
    let desk: Desk = expect_context();
    let texts = desk.texts;
    let shown = shown(desk);
    let unread = unread(desk, shown);
    let contacts = contacts(desk);
    let tabs = tabs(desk, shown);
    // One of them can go, such as the spectators' when the last one leaves.
    Effect::new(move |_| {
        let talk = texts.talk.get();
        if !tabs.with(|tabs| tabs.iter().any(|(there, _)| *there == talk)) {
            texts.talk.set(Talk::Everyone);
        }
    });
    let tab = move |(talk, name): (Talk, String)| {
        let open = move || texts.talk.get() == talk && !texts.choosing.get();
        // Once it is open, its name is needed even when its messages are gone.
        let own = name.clone();
        let press = move |_| {
            texts.name.set(own.clone());
            texts.show(talk);
        };
        let count =
            Signal::derive(move || unread.with(|all| all.get(&talk).copied().unwrap_or_default()));
        view! {
            <button type="button" aria-pressed=move || open().to_string() on:click=press>
                {(talk == Talk::Storytellers).then(|| view! { <Crown/> " " })}
                <span>{name}</span>
                <Count count/>
            </button>
        }
    };
    let choose = move |_| texts.choosing.update(|choosing| *choosing = !*choosing);
    view! {
        <div class="chat">
            <div class="talks" role="group" aria-label="Write with">
                <For each=move || tabs.get() key=Clone::clone children=tab/>
                <Show when=move || contacts.with(|contacts| !contacts.is_empty())>
                    <button
                        type="button"
                        aria-label="Write to someone"
                        title="Write to someone"
                        aria-pressed=move || texts.choosing.get().to_string()
                        on:click=choose
                    >
                        "+"
                    </button>
                </Show>
            </div>
            <Show
                when=move || texts.choosing.get()
                fallback=move || view! { <Talking shown contacts/> }
            >
                <div class="contacts">
                    {move || {
                        let contacts = contacts.get().into_iter();
                        contacts
                            .filter(|contact| contact.beside)
                            .map(|contact| {
                                let name = contact.name.clone();
                                let teller = contact.talk == Talk::Storytellers;
                                let press = move |_| texts.write(desk, &contact);
                                view! {
                                    <button type="button" class="quiet" on:click=press>
                                        {teller.then(|| view! { <Crown/> " " })}
                                        {name}
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </Show>
        </div>
    }
}

/// The messages of the open tab, and a place to write more.
#[component]
fn Talking(shown: Memo<Vec<ChatMessage>>, contacts: Memo<Vec<Contact>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let texts = desk.texts;
    let talk = texts.talk;
    let messages = Memo::new(move |_| {
        let talk = talk.get();
        shown.with(|shown| {
            let here = shown.iter().filter(|message| message.talk == talk);
            here.cloned().collect::<Vec<_>>()
        })
    });
    let list = NodeRef::<Div>::new();
    let field = NodeRef::<Input>::new();
    // The newest one is at the bottom.
    Effect::new(move |_| {
        messages.track();
        if let Some(list) = list.get() {
            request_animation_frame(move || list.set_scroll_top(list.scroll_height()));
        }
    });
    // Whoever chose someone to write to wants to write.
    Effect::new(move |before: Option<u32>| {
        let writes = texts.writes.get();
        if let Some(field) = field.get().filter(|_| before.unwrap_or_default() != writes) {
            let _ = field.focus();
        }
        writes
    });
    let may_write = Memo::new(move |_| match talk.get() {
        Talk::Everyone => matches!(desk.kind(), Kind::Storyteller | Kind::Player),
        Talk::Spectators => desk.kind() != Kind::Player,
        with => contacts.with(|contacts| contacts.iter().any(|one| one.talk == with && one.beside)),
    });
    let fellow = move || {
        let talk = talk.get();
        contacts.with(|contacts| contacts.iter().any(|one| one.talk == talk && !one.beside))
    };
    let send = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let text = typed(field);
        if text.trim().is_empty() || !desk.link.state.with_untracked(|state| state.is_open()) {
            return;
        }
        desk.link.write(talk.get_untracked(), text);
        if let Some(field) = field.get_untracked() {
            field.set_value("");
        }
    };
    let refused = move || {
        let refused = desk.link.unsent.get();
        refused.filter(|(message, _)| message.to == talk.get())
    };
    // Nobody has to type a refused message again.
    Effect::new(move |_| {
        if let (Some((message, _)), Some(field)) = (refused(), field.get())
            && field.value().is_empty()
        {
            field.set_value(&message.text);
        }
    });
    // What someone might not expect. The rest is in the tab's name.
    let about = move || match (talk.get(), desk.kind()) {
        (Talk::Spectators, Kind::Watcher) => {
            Some("Others here can't see the board, so don't give anything away.")
        }
        (Talk::Player { .. }, Kind::Player) => Some("Storytellers can read this too."),
        _ => None,
    };
    let closed = move || match desk.kind() {
        Kind::Storyteller if matches!(talk.get(), Talk::Between { .. }) => {
            "Only the two players write here."
        }
        Kind::Player if fellow() => ONLY_BESIDE,
        Kind::Storyteller | Kind::Player => "They aren't playing now.",
        Kind::Watcher | Kind::Spectator => "Only players and storytellers can write here.",
    };
    view! {
        {move || about().map(|about| view! { <p class="note">{about}</p> })}
        <div class="said" node_ref=list role="log" aria-label="Messages" tabindex="0">
            <For each=move || messages.get() key=|message| message.id let(message)>
                <p>
                    <strong>{message.name}</strong>
                    " "
                    <small>{time(message.at)}</small>
                    <span>{message.text}</span>
                </p>
            </For>
        </div>
        <p class="trouble" role="alert">{move || refused().map(|(_, why)| why)}</p>
        <Show when=move || may_write.get() fallback=move || view! { <p class="note">{closed}</p> }>
            <form class="row" on:submit=send>
                <input
                    node_ref=field
                    aria-label="Message"
                    placeholder="Message"
                    autocomplete="off"
                    maxlength=CHAT_MAX.to_string()
                />
                <button type="submit" disabled=move || !desk.live()>
                    "Send"
                </button>
            </form>
        </Show>
    }
}

/// In a seat's details: writing to whoever sits there.
#[component]
pub fn WriteTo(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let contacts = contacts(desk);
    let contact = Memo::new(move |_| {
        contacts.with(|contacts| {
            let mut contacts = contacts.iter();
            contacts
                .find(|one| one.seat == Some(seat) && one.beside)
                .cloned()
        })
    });
    move || {
        contact.get().map(|contact| {
            // The seat's name is above it already.
            let label = format!("Write a message to {}", contact.name);
            view! {
                <button
                    type="button"
                    class="quiet one-line"
                    aria-label=label
                    on:click=move |_| desk.texts.write(desk, &contact)
                >
                    "Write a message"
                </button>
            }
        })
    }
}

/// After Enter: how to talk in private to this seat's person, or without a seat to
/// one of the storytellers.
#[component]
pub fn TalkTo(
    #[prop(optional)] seat: Option<Uuid>,
    #[prop(optional)] teller: Option<Uuid>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let who = match seat {
        Some(seat) => desk.voice.sitter(seat),
        None => Memo::new(move |_| teller),
    };
    let contacts = contacts(desk);
    let contact = Memo::new(move |_| {
        contacts.with(|contacts| contacts.iter().find(|one| one.seat == seat).cloned())
    });
    let me = desk.part(|board| {
        let managing = board.managing.as_ref()?;
        managing.people.iter().find(|one| one.you).map(|one| one.id)
    });
    move || {
        // Not with oneself.
        if teller.is_some() && teller == me.get() {
            return None;
        }
        let contact = contact.get().filter(|_| desk.talking.get())?;
        let name = contact.name.clone();
        // Voice goes to anyone who plays, text only to those beside.
        let text = contact.beside.then(|| {
            let name = name.clone();
            let write = move |_| {
                desk.talking.set(false);
                desk.texts.write(desk, &contact);
            };
            view! {
                <button
                    type="button"
                    aria-label=format!("Text chat with {name}")
                    title="Text chat"
                    on:click=write
                >
                    <Envelope/>
                </button>
            }
        });
        Some(view! {
            <span class="talk-to">
                <Invite who plays=seat.is_some() name=name.clone()/>
                {text}
            </span>
        })
    }
}

/// Messages on their way between two players, in words.
#[component]
pub fn Passed() -> impl IntoView {
    let desk: Desk = expect_context();
    let words = move |passing: &Passing| {
        format!(
            "{} passed {} a message. ",
            desk.name(passing.from),
            desk.name(passing.to)
        )
    };
    let words = move || {
        desk.link
            .passing
            .with(|all| all.iter().map(words).collect::<String>())
    };
    view! { <p class="unseen" role="status">{words}</p> }
}
