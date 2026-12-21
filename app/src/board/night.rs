//! Night messages on a storyteller's screen. Each player has a window, which opens
//! from their token, to write to them and to read what both sides said. The token
//! shows how it stands. Spectators with the board read the same, and write nothing.

use std::collections::BTreeMap;

use leptos::html::{Div, H2};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::web_sys::HtmlElement;
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use lots_types::sessions::messages::{Block, Delivery, Message};
use lots_types::sessions::part::Part;
use lots_types::sessions::view::{Board, Sitter};
use uuid::Uuid;
#[cfg(feature = "hydrate")]
use wasm_bindgen::JsCast;

use super::art::{Icon, Small};
use super::blocks::Blocks;
use super::compose::{Compose, Naming, PickCharacter, PrepareBoard, Step, Writing, send};
use super::desk::{Desk, name, time};
use super::dialogs::{Ask, listed};
use super::link::Link;
use super::motion::last;
use crate::{Person, api};

/// Where a browser remembers which replies its person has read, until it closes.
const STORED: &str = "lots-replies";

/// What is being read and written at night.
#[derive(Clone, Copy)]
pub struct Letters {
    pub writing: Writing,
    /// For each seat, when the newest reply came that was read.
    read: RwSignal<BTreeMap<Uuid, i64>>,
    /// Those of earlier nights once they were asked for, and of which game.
    earlier: RwSignal<(u32, Vec<Message>)>,
}

impl Letters {
    pub fn new(link: Link) -> Self {
        let stored = storage().and_then(|storage| storage.get_item(STORED).ok().flatten());
        let read = stored.and_then(|stored| serde_json::from_str(&stored).ok());
        Self {
            writing: Writing::new(link),
            read: RwSignal::new(read.unwrap_or_default()),
            earlier: RwSignal::new((0, Vec::new())),
        }
    }

    fn has_read(self, seat: Uuid, at: i64) {
        if self
            .read
            .with_untracked(|read| read.get(&seat) >= Some(&at))
        {
            return;
        }
        self.read.update(|read| {
            read.insert(seat, at);
        });
        let read = self.read.with_untracked(serde_json::to_string);
        if let (Some(storage), Ok(read)) = (storage(), read) {
            let _ = storage.set_item(STORED, &read);
        }
    }
}

fn storage() -> Option<leptos::web_sys::Storage> {
    window().session_storage().ok().flatten()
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

/// Whom a storyteller can write to now, around the circle. At a table, people are
/// told with cards.
pub fn readers(board: &Board) -> Vec<(Uuid, String)> {
    let here = |seat: &Uuid| {
        let sitter = board.sitters.get(seat);
        sitter.is_some_and(|sitter| *sitter != Sitter::Nobody)
    };
    let seats = board.seats.iter().filter(|seat| here(&seat.id));
    let seats = seats.filter(|_| tonight(board).is_some());
    seats.map(|seat| (seat.id, seat.name.clone())).collect()
}

/// How it stands with a player, on their token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// They were told something. Whatever they answered has been read.
    Sent,
    Understood,
    /// The same, and no storyteller here has looked yet.
    JustUnderstood,
    /// There is an answer to read.
    Answered,
}

impl Standing {
    pub fn words(self) -> &'static str {
        match self {
            Self::Sent => "night message sent",
            Self::Understood => "understood the night message",
            Self::JustUnderstood => "new answer: understood",
            Self::Answered => "new answer",
        }
    }
}

pub fn standing(desk: Desk, seat: Uuid) -> Option<Standing> {
    if !desk.sees_all() {
        return None;
    }
    let board = desk.board();
    let read = desk.letters.read.with(|read| read.get(&seat).copied());
    let messages = board.messages.iter();
    let here = messages.flat_map(|message| {
        let here = message.deliveries.iter().filter(|one| one.seat == seat);
        here.map(move |delivery| (message, delivery))
    });
    let tonight = tonight(&board);
    let (mut sent, mut answered, mut new) = (None, None::<(i64, bool)>, false);
    for (message, delivery) in here {
        if Some(message.night) == tonight {
            sent = sent.max(Some(message.at));
        }
        for reply in &delivery.replies {
            let understood = reply.blocks == [Block::Understood];
            if Some(reply.at) > read {
                if !understood {
                    return Some(Standing::Answered);
                }
                new = true;
            }
            if answered.is_none_or(|(at, _)| at <= reply.at) {
                answered = Some((reply.at, understood));
            }
        }
    }
    // By day, only what nobody has read yet matters.
    let sent = sent?;
    Some(match answered {
        _ if new => Standing::JustUnderstood,
        Some((at, true)) if at >= sent => Standing::Understood,
        _ => Standing::Sent,
    })
}

/// An eye over the token: closed once they were told something, and open when they
/// have answered. A thumb says that they understood. It is golden until someone has
/// looked, and pressing it opens the window.
#[component]
pub fn Wakes(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let standing = Memo::new(move |_| standing(desk, seat));
    move || {
        standing.get().map(|standing| {
            let (class, icon) = match standing {
                Standing::Sent => ("wakes", Icon::ClosedEye),
                Standing::Understood => ("wakes", Icon::ThumbUp),
                Standing::JustUnderstood => ("wakes answered", Icon::ThumbUp),
                Standing::Answered => ("wakes answered", Icon::OpenEye),
            };
            let open = move |_| {
                desk.chosen.set(None);
                desk.letters.writing.open(seat);
            };
            view! {
                <button
                    type="button"
                    class=class
                    aria-label=move || format!("{}: night messages", desk.name(seat))
                    on:click=open
                >
                    <Small icon/>
                </button>
            }
        })
    }
}

/// On a token while a player is being chosen: whether it can be, and whether it is.
#[component]
pub fn Nameable(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let shown = Memo::new(move |_| {
        let naming = writing.naming.get()?;
        let reads = naming == Naming::Reader;
        if reads && !writing.can_read(desk, seat) {
            return None;
        }
        Some(reads && writing.readers().contains(&seat))
    });
    move || {
        shown.get().map(|on| {
            view! {
                <span class="nameable" class:on=on>
                    <Small icon=Icon::Person/>
                </span>
            }
        })
    }
}

/// Opens the player's own messages.
pub fn read(desk: Desk) {
    if let Some(own) = &desk.you().own {
        desk.chosen.set(None);
        desk.letters.writing.open(own.seat);
    }
}

fn may_write(desk: Desk, board: &Board, seat: Uuid) -> bool {
    desk.runs() && readers(board).iter().any(|(id, _)| *id == seat)
}

/// Whether there is anything to read, or someone to write to.
pub fn has_window(desk: Desk, seat: Uuid) -> bool {
    let board = desk.board();
    let for_them = |message: &Message| message.deliveries.iter().any(|one| one.seat == seat);
    may_write(desk, &board, seat)
        || board.messages.iter().any(for_them)
        || desk.letters.earlier.with(|(game, earlier)| {
            // Until they are here, nobody knows whom they were for.
            let known = *game == board.number && earlier.len() >= board.earlier_messages;
            board.earlier_messages > 0 && (!known || earlier.iter().any(for_them))
        })
}

/// In a seat's details, to open its window.
#[component]
pub fn Wake(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let writes = desk.part(move |board| may_write(desk, board, seat));
    let shown = Memo::new(move |_| desk.sees_all() && has_window(desk, seat));
    let open = move |_| {
        desk.chosen.set(None);
        desk.letters.writing.open(seat);
    };
    view! {
        <Show when=move || shown.get()>
            <button type="button" class:quiet=move || !writes.get() on:click=open>
                {move || if writes.get() { "Wake" } else { "Night messages" }}
            </button>
        </Show>
    }
}

/// The window of one player.
#[component]
pub fn Waking() -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let about = last(move || writing.about.get());
    // Choosing a player goes with the night, and so does someone's seat.
    Effect::new(move |_| {
        let board = desk.board();
        if writing.naming.get().is_some() && tonight(&board).is_none() {
            writing.back();
        }
        let about = writing.about.get();
        if about.is_some_and(|about| !board.seats.iter().any(|seat| seat.id == about)) {
            writing.close();
        }
    });
    view! {
        <Ask
            open=Signal::derive(move || writing.shows())
            close=move |()| writing.close()
            label="Night messages"
        >
            {move || about.get().map(|seat| view! { <Window seat/> })}
        </Ask>
    }
}

#[component]
fn Window(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let writes = desk.part(move |board| may_write(desk, board, seat));
    load_earlier(desk);
    let lines = Memo::new(move |_| lines(desk, seat));
    // Having it on the screen is reading it.
    Effect::new(move |_| {
        let newest = lines.with(|lines| {
            let replies = lines.iter().filter(|line| line.received);
            replies.map(|line| line.at).max()
        });
        if let Some(newest) = newest.filter(|_| writing.shows()) {
            desk.letters.has_read(seat, newest);
        }
    });
    let names = move || {
        let board = desk.board();
        let readers = writing.readers().into_iter();
        listed(&readers.map(|seat| name(&board, seat)).collect::<Vec<_>>())
    };
    let more = move |_| writing.naming.set(Some(Naming::Reader));
    let send = Callback::new(move |blocks: Vec<Block>| {
        let board = untrack(|| desk.board());
        let here = readers(&board);
        let mut seats = untrack(|| writing.readers());
        seats.retain(|seat| here.iter().any(|(id, _)| id == seat));
        send(desk, Command::SendMessage { seats, blocks });
    });
    move || match writing.step.get() {
        Step::Character if writes.get() => view! { <PickCharacter/> }.into_any(),
        Step::Board if writes.get() => view! { <PrepareBoard/> }.into_any(),
        _ => view! {
            <div class="wake">
                <header>
                    <Title>
                        {move || writes.get().then_some("Wake ")}
                        <strong>{names}</strong>
                        {move || (!writes.get()).then_some(": night messages")}
                    </Title>
                    <Show when=move || writes.get()>
                        <button
                            type="button"
                            class="quiet"
                            aria-label="Send it to someone else too"
                            title="Send it to someone else too"
                            on:click=more
                        >
                            <Small icon=Icon::AddPerson/>
                        </button>
                    </Show>
                    <Leave/>
                </header>
                <Lines lines/>
                <Show when=move || writes.get()>
                    <Compose send/>
                </Show>
                <p class="trouble" role="alert">{move || desk.link.refused.get()}</p>
            </div>
        }
        .into_any(),
    }
}

/// The keyboard starts here, so that nothing is pressed by accident.
#[component]
pub fn Title(children: Children) -> impl IntoView {
    let title = NodeRef::<H2>::new();
    Effect::new(move |_| {
        if let Some(title) = title.get() {
            request_animation_frame(move || drop(title.focus()));
        }
    });
    view! { <h2 node_ref=title tabindex="-1">{children()}</h2> }
}

#[component]
pub fn Leave() -> impl IntoView {
    let desk: Desk = expect_context();
    view! {
        <button
            type="button"
            class="quiet leave"
            aria-label="Close"
            title="Close"
            on:click=move |_| desk.letters.writing.close()
        >
            <Small icon=Icon::Remove/>
        </button>
    }
}

/// Asks for the messages of earlier nights, unless they are here.
fn load_earlier(desk: Desk) {
    let earlier = desk.letters.earlier;
    let wanted = desk.part(|board| (board.number, board.earlier_messages));
    Effect::new(move |_| {
        let (number, count) = wanted.get();
        let here = earlier.with_untracked(|(game, all)| *game == number && all.len() >= count);
        if here || count == 0 {
            return;
        }
        let id = desk.link.id();
        spawn_local(async move {
            // Without them, tonight's are still there.
            if let Ok(all) = api::earlier_messages(id).await {
                let _ = earlier.try_set((number, all));
            }
        });
    });
}

/// Something that one side said, as whoever looks at it sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: (Uuid, usize),
    pub at: i64,
    pub night: Option<u32>,
    pub received: bool,
    pub blocks: Vec<Block>,
    /// When, and what else there is to know.
    pub notes: Vec<String>,
}

/// Everything to and from whoever had this seat, in order.
fn lines(desk: Desk, seat: Uuid) -> Vec<Line> {
    let board = desk.board();
    let Person(person) = expect_context();
    let me = person.with(|me| me.as_ref().map(|me| me.id));
    let mut lines = Vec::new();
    let mut add = |message: &Message| {
        for delivery in message.deliveries.iter().filter(|one| one.seat == seat) {
            let mut notes = vec![time(message.at)];
            if Some(message.sender_id) != me && !message.sender.is_empty() {
                notes.push(format!("by {}", message.sender));
            }
            notes.extend(gone(&board, delivery));
            let others = message.deliveries.iter().filter(|one| one.seat != seat);
            let others: Vec<String> = others.map(|one| one.name.clone()).collect();
            if !others.is_empty() {
                notes.push(format!("also to {}", listed(&others)));
            }
            if delivery.opened_at.is_none() {
                notes.push("not seen yet".into());
            }
            lines.push(Line {
                id: (delivery.id, 0),
                at: message.at,
                night: Some(message.night),
                received: false,
                blocks: message.blocks.clone(),
                notes,
            });
            for (at, reply) in delivery.replies.iter().enumerate() {
                lines.push(Line {
                    id: (delivery.id, at + 1),
                    at: reply.at,
                    night: Some(message.night),
                    received: true,
                    blocks: reply.blocks.clone(),
                    notes: vec![time(reply.at)],
                });
            }
        }
    };
    desk.letters.earlier.with(|(game, earlier)| {
        let here = earlier.iter().filter(|_| *game == board.number);
        // What was the newest night when they came may be an earlier one now.
        let newest = |one: &Message| board.messages.iter().any(|other| other.id == one.id);
        here.filter(|one| !newest(one)).for_each(&mut add);
    });
    board.messages.iter().for_each(&mut add);
    lines.sort_by_key(|line| (line.night, line.at));
    lines
}

/// Whoever has the seat now knows nothing of what someone else was told there.
fn gone(board: &Board, delivery: &Delivery) -> Option<String> {
    let mut people = board.managing.as_ref()?.people.iter();
    let seat = delivery.seat;
    let there = people.any(|one| one.id == delivery.person && one.part == Part::Player { seat });
    (!there).then(|| format!("to {}, who has left the seat", delivery.name))
}

/// What was said, with the newest in view, from its start if it is a long one.
#[component]
pub fn Lines(lines: Memo<Vec<Line>>) -> impl IntoView {
    let all = NodeRef::<Div>::new();
    Effect::new(move |_| {
        lines.track();
        if let Some(all) = all.get() {
            request_animation_frame(move || {
                let newest = all.last_element_child();
                let newest = newest.and_then(|line| line.dyn_into::<HtmlElement>().ok());
                if let Some(newest) = newest {
                    all.set_scroll_top(newest.offset_top());
                }
            });
        }
    });
    let drawn = move || {
        let lines = lines.get();
        // Their names are only needed where there is more than one.
        let many = lines.iter().any(|line| line.night != lines[0].night);
        let mut before = None;
        let lines = lines.into_iter().map(|line| {
            let night = line.night.filter(|_| many && line.night != before);
            before = line.night;
            let (icon, which) = if line.received {
                (Icon::Received, "Received")
            } else {
                (Icon::Sent, "Sent")
            };
            view! {
                {night.map(|night| view! { <h3>{format!("Night {night}")}</h3> })}
                <article class="line-of" class:received=line.received>
                    <header>
                        <Small icon/>
                        <strong>{which}</strong>
                        <small>{line.notes.join(" · ")}</small>
                    </header>
                    <Blocks blocks=line.blocks/>
                </article>
            }
        });
        lines.collect_view()
    };
    view! {
        <Show when=move || lines.with(|lines| !lines.is_empty())>
            <div class="lines" node_ref=all role="log" aria-label="Messages" tabindex="0">
                {drawn}
            </div>
        </Show>
    }
}
