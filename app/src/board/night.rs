//! Night messages on a storyteller's screen: a tray on the left to write them, and
//! to look back at every message and reply of the game. Spectators with the board
//! read the same, and write nothing.

use std::collections::BTreeMap;

use leptos::html::{Div, Li, Textarea};
use leptos::prelude::*;
use leptos::task::spawn_local;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::{Preset, Side};
use lots_types::sessions::game::Phase;
use lots_types::sessions::messages::{
    Blank, Block, BoardCopy, Delivery, HIGHEST_NUMBER, LONGEST_TEXT, MOST_BLOCKS, Message,
};
use lots_types::sessions::part::Part;
use lots_types::sessions::view::{Board, Sitter};
use uuid::Uuid;

use super::blocks::{Blocks, CharacterPicks, Chips, Either, PlayerChips, ids, names};
use super::chat::Count;
use super::copy::CopyEditor;
use super::desk::{Desk, name, time};
use super::dialogs::{Ask, listed};
use super::fields::{Choose, Select, options, with_none};
use super::link::{Link, Sending};
use super::seen::Kind;
use crate::{Person, api};

/// What is being read and written. A message being written stays until it is sent.
#[derive(Clone, Copy)]
pub struct Letters {
    /// The tray of those who see the board.
    pub open: RwSignal<bool>,
    /// The dialog of a player.
    pub reading: RwSignal<bool>,
    writing: RwSignal<bool>,
    to: RwSignal<Vec<Uuid>>,
    /// Each with a number that stays the same wherever it moves.
    blocks: RwSignal<Vec<(u32, Blank)>>,
    numbers: StoredValue<u32>,
    /// Whether someone has to look once more before it goes out.
    unsure: RwSignal<bool>,
    sending: Sending,
    /// When the newest reply came that was seen.
    read: RwSignal<i64>,
    /// Those of earlier nights once they were asked for, and of which game.
    earlier: RwSignal<(u32, Vec<Message>)>,
}

impl Letters {
    pub fn new(link: Link) -> Self {
        let (to, blocks) = (RwSignal::new(Vec::new()), RwSignal::new(Vec::new()));
        let writing = RwSignal::new(false);
        let sent = move || {
            to.set(Vec::new());
            blocks.set(Vec::new());
            writing.set(false);
        };
        Self {
            open: RwSignal::new(false),
            reading: RwSignal::new(false),
            writing,
            to,
            blocks,
            numbers: StoredValue::new(0),
            unsure: RwSignal::new(false),
            sending: Sending::new(link, sent),
            read: RwSignal::new(0),
            earlier: RwSignal::new((0, Vec::new())),
        }
    }

    /// Opens the tray to write to these. What was being written for others doesn't
    /// go to them by accident.
    fn write(self, desk: Desk, to: Vec<Uuid>) {
        desk.chosen.set(None);
        if self.to.get_untracked() != to {
            self.blocks.set(Vec::new());
            self.to.set(to);
        }
        self.writing.set(true);
        if !self.open.get_untracked() {
            desk.sheets.toggle(self.open);
        }
    }

    fn add(self, more: impl IntoIterator<Item = Blank>) {
        self.blocks.update(|blocks| {
            for blank in more.into_iter().take(MOST_BLOCKS - blocks.len()) {
                let number = self.numbers.get_value();
                self.numbers.set_value(number + 1);
                blocks.push((number, blank));
            }
        });
    }
}

fn tonight(board: &Board) -> Option<u32> {
    match board.phase {
        Phase::Night { number } => Some(number),
        _ => None,
    }
}

/// Whether something was sent in this night, which it then can't be without.
pub fn wrote_tonight(board: &Board) -> bool {
    let night = tonight(board);
    night.is_some() && board.messages.iter().any(|one| Some(one.night) == night)
}

/// Whom a storyteller can write to now, around the circle.
fn readers(board: &Board) -> Vec<(Uuid, String)> {
    let here = |seat: &Uuid| {
        let sitter = board.sitters.get(seat);
        sitter.is_some_and(|sitter| *sitter != Sitter::Nobody)
    };
    let seats = board.seats.iter().filter(|seat| here(&seat.id));
    let seats = seats.filter(|_| tonight(board).is_some());
    seats.map(|seat| (seat.id, seat.name.clone())).collect()
}

/// Whether there is anything to read or anyone to write to. At a table, people
/// are told with cards.
pub fn is_there(desk: Desk) -> bool {
    let board = desk.board();
    match desk.kind {
        Kind::Player => !desk.you().messages.is_empty(),
        Kind::Spectator => false,
        Kind::Watcher => !board.messages.is_empty(),
        Kind::Storyteller => !board.messages.is_empty() || !readers(&board).is_empty(),
    }
}

/// What N does.
pub fn toggle(desk: Desk) {
    if desk.plays() {
        desk.letters.reading.set(true);
    } else {
        desk.sheets.toggle(desk.letters.open);
    }
}

/// How many replies came since this person last looked.
pub fn waiting(desk: Desk) -> Memo<usize> {
    let letters = desk.letters;
    let times = desk.part(|board| {
        let deliveries = board.messages.iter().flat_map(|one| &one.deliveries);
        let replies = deliveries.flat_map(|delivery| &delivery.replies);
        replies.map(|reply| reply.at).collect::<Vec<_>>()
    });
    Effect::new(move |_| {
        let newest = times.with(|times| times.iter().copied().max());
        if letters.open.get()
            && !letters.writing.get()
            && let Some(newest) = newest
        {
            letters.read.set(newest);
        }
    });
    Memo::new(move |_| {
        let read = letters.read.get();
        times.with(|times| times.iter().filter(|at| **at > read).count())
    })
}

/// In a seat's details, at night.
#[component]
pub fn WriteAtNight(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let reads = desk.part(move |board| readers(board).iter().any(|(id, _)| *id == seat));
    view! {
        <Show when=move || reads.get()>
            <button
                type="button"
                class="quiet"
                on:click=move |_| desk.letters.write(desk, vec![seat])
            >
                "Night message"
            </button>
        </Show>
    }
}

#[component]
pub fn NightPane() -> impl IntoView {
    let desk: Desk = expect_context();
    let letters = desk.letters;
    let may_write = desk.part(move |board| desk.runs() && !readers(board).is_empty());
    let writing = Memo::new(move |_| letters.writing.get() && may_write.get());
    let new = waiting(desk);
    view! {
        <div class="chat">
            <Show when=move || may_write.get()>
                <div class="talks" role="group" aria-label="Night messages">
                    <button
                        type="button"
                        aria-pressed=move || (!writing.get()).to_string()
                        on:click=move |_| letters.writing.set(false)
                    >
                        <span>"Messages"</span>
                        <Count count=new/>
                    </button>
                    <button
                        type="button"
                        aria-pressed=move || writing.get().to_string()
                        on:click=move |_| letters.writing.set(true)
                    >
                        "Write one"
                    </button>
                </div>
            </Show>
            <Show when=move || writing.get() fallback=move || view! { <Back may_write/> }>
                <Write/>
            </Show>
        </div>
    }
}

/// Every message of the game. The newest is first.
#[component]
fn Back(may_write: Memo<bool>) -> impl IntoView {
    let desk: Desk = expect_context();
    let letters = desk.letters;
    let newest = desk.part(|board| board.messages.clone());
    let number = desk.part(|board| board.number);
    let earlier = Memo::new(move |_| {
        letters.earlier.with(|(game, earlier)| {
            let here = earlier.iter().filter(|_| *game == number.get());
            here.cloned().collect::<Vec<_>>()
        })
    });
    let more = desk.part(|board| board.earlier_messages);
    let more = Memo::new(move |_| more.get().saturating_sub(earlier.with(Vec::len)));
    let failed = RwSignal::new(None::<String>);
    let load = move |_| {
        let (id, number) = (desk.link.id(), number.get_untracked());
        spawn_local(async move {
            match api::earlier_messages(id).await {
                Ok(all) => drop(letters.earlier.try_set((number, all))),
                Err(problem) => drop(failed.try_set(Some(problem.message))),
            }
        });
    };
    let whose = RwSignal::new(None::<Uuid>);
    let everyone = Memo::new(move |_| {
        let mut people = BTreeMap::new();
        for all in [earlier, newest] {
            all.with(|all| {
                for one in all.iter().flat_map(|message| &message.deliveries) {
                    people.insert(one.person, one.name.clone());
                }
            });
        }
        people.into_iter().collect::<Vec<_>>()
    });
    let nights = move || {
        let mut nights = BTreeMap::<u32, Vec<Uuid>>::new();
        let whose = whose.get();
        for all in [earlier, newest] {
            all.with(|all| {
                for message in all {
                    let mut deliveries = message.deliveries.iter();
                    if whose.is_none_or(|whose| deliveries.any(|one| one.person == whose)) {
                        nights.entry(message.night).or_default().push(message.id);
                    }
                }
            });
        }
        nights.into_iter().rev().collect::<Vec<_>>()
    };
    let find = move |id: Uuid| {
        Memo::new(move |_| {
            [newest, earlier].into_iter().find_map(|all| {
                all.with(|all| all.iter().find(|message| message.id == id).cloned())
            })
        })
    };
    view! {
        <Show when=move || everyone.with(|all| all.len() > 1)>
            <Select
                label="Whose messages"
                value=Signal::derive(move || {
                    whose.get().map(|whose| whose.to_string()).unwrap_or_default()
                })
                change=move |value: String| whose.set(value.parse().ok())
                options=Signal::derive(move || with_none("With everyone", options(everyone.get())))
            />
        </Show>
        <div class="said" role="region" aria-label="Messages" tabindex="0">
            <For each=nights key=|(night, _)| *night let((night, _))>
                <h2>{format!("Night {night}")}</h2>
                <For
                    each=move || {
                        let here = nights().into_iter().find(|(other, _)| *other == night);
                        let here = here.map(|(_, here)| here).unwrap_or_default();
                        here.into_iter().rev().collect::<Vec<_>>()
                    }
                    key=|id| *id
                    let(id)
                >
                    <Letter message=find(id) may_write/>
                </For>
            </For>
            <Show when=move || newest.with(Vec::is_empty)>
                <p class="note">
                    {if desk.runs() {
                        "Nothing was sent yet. Only whoever you write to reads it, and they can \
                         answer until the night ends."
                    } else {
                        "Nothing was sent yet."
                    }}
                </p>
            </Show>
            <Show when=move || { more.get() > 0 }>
                <button type="button" class="quiet" on:click=load>
                    "Earlier nights"
                </button>
            </Show>
            <p class="trouble" role="alert">{move || failed.get()}</p>
        </div>
    }
}

/// One message, with whom it went to and what they did with it.
#[component]
fn Letter(message: Memo<Option<Message>>, may_write: Memo<bool>) -> impl IntoView {
    let desk: Desk = expect_context();
    let Person(person) = expect_context();
    let first = message.get_untracked()?;
    let to: Vec<String> = first
        .deliveries
        .iter()
        .map(|one| one.name.clone())
        .collect();
    let to = listed(&to);
    let alone = first.deliveries.len() == 1;
    let by_me = person.with_untracked(|me| me.as_ref().map(|me| me.id)) == Some(first.sender_id);
    let sender = (!by_me && !first.sender.is_empty()).then(|| format!(" from {}", first.sender));
    let deliveries = move || {
        let deliveries = message.get().map(|message| message.deliveries);
        let deliveries = deliveries.unwrap_or_default().into_iter();
        deliveries
            .map(|delivery| went(desk, delivery, alone))
            .collect_view()
    };
    let seats: Vec<Uuid> = first.deliveries.iter().map(|one| one.seat).collect();
    let again = move |_| {
        let board = untrack(|| desk.board());
        let readers = readers(&board);
        let mut seats = seats.clone();
        seats.retain(|seat| readers.iter().any(|(id, _)| id == seat));
        desk.letters.write(desk, seats);
    };
    let again = StoredValue::new(again);
    Some(view! {
        <article>
            <header>
                <strong>{format!("To {to}")}</strong>
                <small>{time(first.at)} {sender}</small>
            </header>
            <Blocks blocks=first.blocks/>
            <ul class="went">{deliveries}</ul>
            <Show when=move || may_write.get()>
                <button
                    type="button"
                    class="link"
                    on:click=move |event| again.with_value(|again| again(event))
                >
                    "Write again"
                </button>
            </Show>
        </article>
    })
}

fn went(desk: Desk, delivery: Delivery, alone: bool) -> impl IntoView + use<> {
    let opened = match delivery.opened_at {
        Some(at) => format!("Opened {}", time(at)),
        None => "Not opened".into(),
    };
    let (person, seat) = (delivery.person, delivery.seat);
    // Whoever has the seat now knows nothing of this.
    let gone = move || {
        let board = desk.board();
        let managing = board.managing.as_ref()?;
        let mut people = managing.people.iter();
        let there = people.any(|one| one.id == person && one.part == Part::Player { seat });
        (!there).then_some(" · left their seat")
    };
    let replies = delivery.replies.into_iter().map(|reply| {
        view! {
            <div class="reply">
                <small>{format!("{} replied {}", delivery.name, time(reply.at))}</small>
                <Blocks blocks=reply.blocks/>
            </div>
        }
    });
    let replies = replies.collect_view();
    view! {
        <li>
            {(!alone).then(|| view! { <strong>{delivery.name.clone()}</strong> " " })}
            <span class="note">{opened} {gone}</span>
            {replies}
        </li>
    }
}

/// What is there so far, without what is still empty.
fn finished(letters: Letters) -> Vec<Block> {
    letters.blocks.with(|blocks| {
        let blocks = blocks.iter();
        blocks.filter_map(|(_, blank)| blank.finish()).collect()
    })
}

/// What would be sent, or what is missing.
fn ready(desk: Desk) -> Result<Command, &'static str> {
    let letters = desk.letters;
    let readers = readers(&desk.board());
    let mut seats = letters.to.get();
    seats.retain(|seat| readers.iter().any(|(id, _)| id == seat));
    let blocks = finished(letters);
    let all = letters.blocks.with(Vec::len);
    if seats.is_empty() {
        Err("Choose who gets it.")
    } else if all == 0 {
        Err("Choose a preset, or add something.")
    } else if blocks.len() < all {
        Err("Fill in what is empty, or take it out.")
    } else {
        Ok(Command::SendMessage { seats, blocks })
    }
}

const COPY: &str = "Copy of the board";

/// Something to add to a message, and how it starts out.
type Adds = (&'static str, fn(Desk) -> Blank);

const KINDS: [Adds; 8] = [
    ("Text", |_| Blank::Text(String::new())),
    ("Characters", |_| Blank::Characters(Vec::new())),
    ("Players", |_| Blank::Players(Vec::new())),
    ("Number", |_| Blank::Number(None)),
    ("Yes or no", |_| Blank::YesNo(None)),
    ("Good or evil", |_| Blank::Side(None)),
    ("Understood", |_| Blank::Understood),
    (COPY, |desk| {
        let board = desk.board();
        Blank::Board(BoardCopy::of(&board.seats, &board.mutators))
    }),
];

#[component]
fn Write() -> impl IntoView {
    let desk: Desk = expect_context();
    let letters = desk.letters;
    let people = desk.part(readers);
    let choose = move |on: Vec<String>| letters.to.set(ids(&on));
    let ready = Memo::new(move |_| ready(desk));
    let preview = Memo::new(move |_| finished(letters));
    let count = Memo::new(move |_| letters.blocks.with(Vec::len));
    let has_copy = Memo::new(move |_| {
        letters.blocks.with(|blocks| {
            let mut blocks = blocks.iter();
            blocks.any(|(_, blank)| matches!(blank, Blank::Board(_)))
        })
    });
    let send = move |_| {
        let Ok(command) = ready.get_untracked() else {
            return;
        };
        // A copy of the board can say too much at a glance.
        if has_copy.get_untracked() {
            letters.unsure.set(true);
        } else {
            letters.sending.send(command);
        }
    };
    let full = Memo::new(move |_| count.get() >= MOST_BLOCKS);
    let addable = move || {
        let kinds = KINDS.iter().enumerate();
        let kinds = kinds.filter(|(_, (name, _))| *name != COPY || !has_copy.get());
        kinds
            .map(|(at, (name, _))| (at.to_string(), name.to_string()))
            .collect::<Vec<_>>()
    };
    let add = move |at: String| {
        let kind = at.parse().ok().and_then(|at: usize| KINDS.get(at));
        if let Some((_, blank)) = kind {
            letters.add([untrack(|| blank(desk))]);
        }
    };
    // Whoever opens this wants to write, and on a phone it may be out of view.
    let pane = NodeRef::<Div>::new();
    Effect::new(move |_| {
        if let Some(pane) = pane.get() {
            request_animation_frame(move || drop(pane.focus()));
        }
    });
    view! {
        <div
            class="writing"
            node_ref=pane
            role="region"
            aria-label="Write a night message"
            tabindex="0"
        >
            <Chips
                label="To"
                all=Signal::derive(move || options(people.get()))
                on=Signal::derive(move || names(&letters.to.get()))
                change=choose
            />
            <Presets>
                <fieldset disabled=full>
                    <Choose
                        prompt="Add…"
                        label="Add"
                        options=Signal::derive(addable)
                        choose=add
                    />
                </fieldset>
            </Presets>
            <ol>
                <For
                    each=move || {
                        letters.blocks.with(|all| all.iter().map(|(number, _)| *number).collect::<Vec<_>>())
                    }
                    key=|number| *number
                    let(number)
                >
                    <Piece number/>
                </For>
            </ol>
            <Show when=move || preview.with(|blocks| !blocks.is_empty())>
                <h2>"They will see"</h2>
                <div class="preview">{move || view! { <Blocks blocks=preview.get()/> }}</div>
            </Show>
        </div>
        <div class="send">
            <p class="note" role="status">{move || ready.get().err()}</p>
            <button
                type="button"
                disabled=move || {
                    ready.with(Result::is_err) || letters.sending.is_waiting() || !desk.live()
                }
                on:click=send
            >
                "Send"
            </button>
        </div>
    }
}

/// Messages that the rules pack has ready. Those of the reader's own character are
/// beside the rest. `children` is what else a message can start with.
#[component]
fn Presets(children: Children) -> impl IntoView {
    let desk: Desk = expect_context();
    let letters = desk.letters;
    let fill = move |preset: &Preset| {
        let board = untrack(|| desk.board());
        let to = letters.to.get_untracked();
        letters.add(preset.fill(&desk.content(), &board.seats, &board.bluffs, &to));
    };
    let theirs = desk.part(|board| {
        let seats = board.seats.iter();
        let characters = seats.filter_map(|seat| Some((seat.id, seat.character.clone()?)));
        characters.collect::<BTreeMap<_, _>>()
    });
    let of_characters = move |of_readers: bool| {
        let content = desk.content();
        let to = letters.to.get();
        let theirs = theirs.get();
        let readers: Vec<&String> = to.iter().filter_map(|seat| theirs.get(seat)).collect();
        let in_play = |id: &String| theirs.values().any(|other| other == id);
        let characters = content.characters.iter();
        let characters = characters.filter(|one| {
            (one.on_script || in_play(&one.id)) && readers.contains(&&one.id) == of_readers
        });
        let presets = characters.flat_map(|character| {
            let presets = character.messages.iter();
            presets.map(|preset| {
                (
                    format!("{}: {}", character.name, preset.name),
                    preset.clone(),
                )
            })
        });
        presets.collect::<Vec<_>>()
    };
    let own = Memo::new(move |_| of_characters(true));
    let others = Memo::new(move |_| {
        let content = desk.content();
        let general = content.messages.iter();
        let general = general.map(|preset| (preset.name.clone(), preset.clone()));
        general.chain(of_characters(false)).collect::<Vec<_>>()
    });
    let listed = move || {
        let others = others.get().into_iter().enumerate();
        others
            .map(|(at, (name, _))| (at.to_string(), name))
            .collect::<Vec<_>>()
    };
    let choose = move |at: String| {
        let others = others.get_untracked();
        let chosen = at.parse().ok().and_then(|at: usize| others.get(at));
        if let Some((_, preset)) = chosen {
            fill(preset);
        }
    };
    let button = move |(name, preset): (String, Preset)| {
        view! {
            <button type="button" on:click=move |_| fill(&preset)>
                {name}
            </button>
        }
    };
    view! {
        <Show when=move || own.with(|own| !own.is_empty())>
            <div class="chips" role="group" aria-label="Presets of their character">
                {move || own.get().into_iter().map(button).collect_view()}
            </div>
        </Show>
        <div class="starts">
            <Show when=move || others.with(|others| !others.is_empty())>
                <Choose prompt="Presets…" label="Presets" options=Signal::derive(listed) choose/>
            </Show>
            {children()}
        </div>
    }
}

/// One block while it is being written.
#[component]
fn Piece(number: u32) -> impl IntoView {
    let desk: Desk = expect_context();
    let blocks = desk.letters.blocks;
    let blank = Memo::new(move |_| {
        blocks.with(|all| {
            let own = all.iter().find(|(other, _)| *other == number);
            own.map(|(_, blank)| blank.clone())
        })
    });
    let change = move |to: Blank| {
        blocks.update(|all| {
            if let Some((_, blank)) = all.iter_mut().find(|(other, _)| *other == number) {
                *blank = to;
            }
        });
    };
    let place = move || blocks.with(|all| all.iter().position(|(other, _)| *other == number));
    let is_last = move || place().is_none_or(|at| at + 1 == blocks.with(Vec::len));
    let shift = move |by: usize| {
        if let Some(at) = untrack(place) {
            blocks.update(|all| all.swap(at - 1 + by, at + by));
        }
    };
    let remove = move |_| blocks.update(|all| all.retain(|(other, _)| *other != number));
    let (title, field) = edit(blank, Callback::new(change))?;
    let piece = NodeRef::<Li>::new();
    Effect::new(move |_| {
        if let Some(piece) = piece.get() {
            request_animation_frame(move || piece.scroll_into_view_with_bool(false));
        }
    });
    Some(view! {
        <li node_ref=piece>
            <header>
                <strong>{title}</strong>
                <button
                    type="button"
                    class="quiet"
                    aria-label=format!("Move up: {title}")
                    disabled=move || place() == Some(0)
                    on:click=move |_| shift(0)
                >
                    "↑"
                </button>
                <button
                    type="button"
                    class="quiet"
                    aria-label=format!("Move down: {title}")
                    disabled=is_last
                    on:click=move |_| shift(1)
                >
                    "↓"
                </button>
                <button
                    type="button"
                    class="quiet"
                    aria-label=format!("Take out: {title}")
                    on:click=remove
                >
                    "×"
                </button>
            </header>
            {field}
        </li>
    })
}

/// What a block is called, and how to fill it in. What it is never changes.
fn edit(blank: Memo<Option<Blank>>, change: Callback<Blank>) -> Option<(&'static str, AnyView)> {
    Some(match blank.get_untracked()? {
        Blank::Text(text) => {
            let field = NodeRef::<Textarea>::new();
            // It is one line, however long.
            let typed = move |_| {
                if let Some(field) = field.get_untracked() {
                    change.run(Blank::Text(field.value().replace(['\n', '\r', '\t'], " ")));
                }
            };
            // Someone who adds an empty one wants to write in it.
            let is_new = text.is_empty();
            Effect::new(move |_| {
                if let Some(field) = field.get().filter(|_| is_new) {
                    let _ = field.focus();
                }
            });
            let view = view! {
                <textarea
                    node_ref=field
                    rows="1"
                    aria-label="Text"
                    maxlength=LONGEST_TEXT.to_string()
                    on:input=typed
                >
                    {text}
                </textarea>
            };
            ("Text", view.into_any())
        }
        Blank::Side(_) => {
            let on = Signal::derive(move || match blank.get() {
                Some(Blank::Side(side)) => side,
                _ => None,
            });
            let view = view! {
                <Either
                    label="Good or evil"
                    all=&[(Side::Good, "Good"), (Side::Evil, "Evil")]
                    on
                    change=move |side| change.run(Blank::Side(side))
                />
            };
            ("Good or evil", view.into_any())
        }
        Blank::YesNo(_) => {
            let on = Signal::derive(move || match blank.get() {
                Some(Blank::YesNo(yes)) => yes,
                _ => None,
            });
            let view = view! {
                <Either
                    label="Yes or no"
                    all=&[(true, "Yes"), (false, "No")]
                    on
                    change=move |yes| change.run(Blank::YesNo(yes))
                />
            };
            ("Yes or no", view.into_any())
        }
        Blank::Understood => ("Understood", ().into_any()),
        Blank::Number(number) => {
            let typed = move |event| {
                let number = event_target_value(&event).parse().ok();
                let number = number.filter(|number| *number <= HIGHEST_NUMBER);
                change.run(Blank::Number(number));
            };
            let view = view! {
                <input
                    type="number"
                    min="0"
                    max=HIGHEST_NUMBER.to_string()
                    aria-label="Number"
                    value=number.map(|number| number.to_string())
                    on:input=typed
                />
            };
            ("Number", view.into_any())
        }
        Blank::Players(_) => {
            let chosen = Signal::derive(move || match blank.get() {
                Some(Blank::Players(seats)) => seats,
                _ => Vec::new(),
            });
            let view = view! {
                <PlayerChips chosen change=move |seats| change.run(Blank::Players(seats))/>
            };
            ("Players", view.into_any())
        }
        Blank::Characters(_) => {
            let chosen = Signal::derive(move || match blank.get() {
                Some(Blank::Characters(characters)) => characters,
                _ => Vec::new(),
            });
            let view = view! {
                <CharacterPicks chosen change=move |ids| change.run(Blank::Characters(ids))/>
            };
            ("Characters", view.into_any())
        }
        Blank::Board(_) => {
            let board = Signal::derive(move || match blank.get() {
                Some(Blank::Board(board)) => board,
                _ => BoardCopy::default(),
            });
            let view = view! {
                <CopyEditor board change=move |board| change.run(Blank::Board(board))/>
            };
            ("Copy of the board", view.into_any())
        }
    })
}

/// A copy of the board is looked at once more before it goes out.
#[component]
pub fn Sure() -> impl IntoView {
    let desk: Desk = expect_context();
    let letters = desk.letters;
    let unsure = letters.unsure;
    let to = move || {
        let board = desk.board();
        let to = letters.to.get();
        listed(
            &to.iter()
                .map(|seat| name(&board, *seat))
                .collect::<Vec<_>>(),
        )
    };
    let send = move |_| {
        unsure.set(false);
        if let Ok(command) = untrack(|| ready(desk)) {
            letters.sending.send(command);
        }
    };
    view! {
        <Ask open=unsure close=move |()| unsure.set(false) label="Send a copy of the board">
            <div class="received">
                <h2>{move || format!("Send this to {}?", to())}</h2>
                {move || view! { <Blocks blocks=finished(letters)/> }}
                <div class="actions">
                    <button type="button" on:click=send>"Send it"</button>
                    <button type="button" class="quiet" on:click=move |_| unsure.set(false)>
                        "Go back"
                    </button>
                </div>
            </div>
        </Ask>
    }
}
