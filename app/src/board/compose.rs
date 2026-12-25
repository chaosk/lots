//! Putting a night message together. Storytellers and players do it in the same
//! way: what is pressed is added, and pressing it again in the message takes it
//! out. Players are chosen on the circle itself.

use std::collections::{BTreeMap, VecDeque};

use leptos::html::{Input, Section};
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::{Character, Filled, Gap, Preset, Side, TypeKind};
use lots_types::sessions::messages::{Block, BoardCopy, LONGEST_TEXT, MOST_BLOCKS};
use lots_types::sessions::view::Board;
use uuid::Uuid;

use super::art::{Die, Icon, Small};
use super::blocks::{Blocks, Card};
use super::copy::{CopyEditor, Copying};
use super::desk::Desk;
use super::faces::Printed;
use super::fields::Choose;
use super::link::{Link, Sending};
use super::night::readers;
use crate::pages::typed;

/// A message that isn't sent yet.
#[derive(Clone, Debug, Default, PartialEq)]
struct Draft {
    /// Who else gets it.
    also: Vec<Uuid>,
    parts: Vec<Block>,
}

/// What the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Parts,
    Words,
    Character,
    Board,
}

/// What the next token pressed on the circle is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    /// To name them in the message.
    Part,
    /// To send it to them too.
    Reader,
}

/// The open window about a seat, and what is being written. A player's is about
/// their own seat.
#[derive(Clone, Copy)]
pub struct Writing {
    pub about: RwSignal<Option<Uuid>>,
    pub naming: RwSignal<Option<Naming>>,
    pub step: RwSignal<Step>,
    /// By seat. They stay until they are sent or thrown away.
    drafts: RwSignal<BTreeMap<Uuid, Draft>>,
    /// What comes after the choice that is being made.
    rest: StoredValue<VecDeque<Filled>>,
    /// What a message that was ready still needs.
    wanted: RwSignal<Option<Gap>>,
    pub sending: Sending,
    sent_from: StoredValue<Option<Uuid>>,
}

impl Writing {
    pub fn new(link: Link) -> Self {
        let (about, drafts) = (RwSignal::new(None), RwSignal::new(BTreeMap::new()));
        let sent_from = StoredValue::new(None::<Uuid>);
        // What was sent is gone, and the board is what matters again.
        let sent = move || {
            if let Some(from) = sent_from.get_value() {
                drafts.update(|drafts| drop(drafts.remove(&from)));
                if about.get_untracked() == Some(from) {
                    about.set(None);
                }
            }
        };
        Self {
            about,
            naming: RwSignal::new(None),
            step: RwSignal::new(Step::Parts),
            drafts,
            rest: StoredValue::new(VecDeque::new()),
            wanted: RwSignal::new(None),
            sending: Sending::new(link, sent),
            sent_from,
        }
    }

    pub fn open(self, seat: Uuid) {
        self.back();
        self.about.set(Some(seat));
    }

    pub fn close(self) {
        self.back();
        self.about.set(None);
    }

    /// Whether the window is on the screen. It makes way for the circle.
    pub fn shows(self) -> bool {
        self.about.get().is_some() && self.naming.get().is_none()
    }

    /// Stops choosing, with everything that would have come after it.
    pub fn back(self) {
        self.rest.update_value(VecDeque::clear);
        self.wanted.set(None);
        self.naming.set(None);
        self.step.set(Step::Parts);
    }

    fn change(self, with: impl FnOnce(&mut Draft)) {
        if let Some(about) = self.about.get_untracked() {
            self.drafts
                .update(|drafts| with(drafts.entry(about).or_default()));
        }
    }

    fn draft(self) -> Draft {
        let about = self.about.get();
        self.drafts.with(|drafts| {
            let own = about.and_then(|about| drafts.get(&about));
            own.cloned().unwrap_or_default()
        })
    }

    /// Everyone who gets it.
    pub fn readers(self) -> Vec<Uuid> {
        let about = self.about.get().into_iter();
        about.chain(self.draft().also).collect()
    }

    fn add(self, block: Block) {
        self.wanted.set(None);
        self.change(|draft| {
            if draft.parts.len() < MOST_BLOCKS {
                draft.parts.push(block);
            }
        });
    }

    /// Adds a choice that was asked for, and goes on.
    fn chose(self, block: Block) {
        self.naming.set(None);
        self.step.set(Step::Parts);
        self.add(block);
        self.go_on();
    }

    fn ask(self, gap: Gap) {
        match gap {
            Gap::Player => self.naming.set(Some(Naming::Part)),
            Gap::Character => self.step.set(Step::Character),
            Gap::Text => self.step.set(Step::Words),
            Gap::Side | Gap::YesNo | Gap::Number => self.wanted.set(Some(gap)),
        }
    }

    /// Adds what is ready, up to the next choice.
    fn go_on(self) {
        while let Some(Some(next)) = self.rest.try_update_value(VecDeque::pop_front) {
            match next {
                Filled::Ready(block) => self.add(block),
                // Those have a button each, which is pointed out.
                Filled::Ask(gap @ (Gap::Side | Gap::YesNo | Gap::Number)) => self.ask(gap),
                Filled::Ask(gap) => return self.ask(gap),
            }
        }
    }

    fn start(self, preset: Vec<Filled>) {
        self.rest.set_value(preset.into());
        self.go_on();
    }

    /// A token on the circle was pressed.
    pub fn named(self, desk: Desk, seat: Uuid) {
        match self.naming.get_untracked() {
            Some(Naming::Part) => self.chose(Block::Players { seats: vec![seat] }),
            Some(Naming::Reader) if self.can_read(desk, seat) => {
                if self.about.get_untracked() == Some(seat) {
                    return;
                }
                self.change(
                    |draft| match draft.also.iter().position(|one| *one == seat) {
                        Some(at) => drop(draft.also.remove(at)),
                        None => draft.also.push(seat),
                    },
                );
            }
            _ => {}
        }
    }

    /// Whether it can be sent to this seat too. Not everyone may see the board.
    pub fn can_read(self, desk: Desk, seat: Uuid) -> bool {
        let board = untrack(|| desk.board());
        let parts = untrack(|| self.draft()).parts;
        let shows = parts.iter().any(|one| matches!(one, Block::Board { .. }));
        readers(&board).iter().any(|(id, _)| *id == seat)
            && (!shows || sees_board(desk, &board, seat))
    }
}

/// Whether the seat's character is one that is shown the board.
fn sees_board(desk: Desk, board: &Board, seat: Uuid) -> bool {
    let seat = board.seats.iter().find(|one| one.id == seat);
    let character = seat.and_then(|seat| seat.character.as_ref());
    let content = desk.content();
    character.is_some_and(|id| content.character(id).is_some_and(|one| one.sees_board()))
}

/// A button that adds one part, and the gap that it fills.
type Sign = (&'static str, Icon, fn() -> Block, Option<Gap>);

const UNDERSTOOD: Sign = ("Understood", Icon::ThumbUp, || Block::Understood, None);
const YES: Sign = (
    "Yes",
    Icon::Yes,
    || Block::YesNo { yes: true },
    Some(Gap::YesNo),
);
const NO: Sign = (
    "No",
    Icon::No,
    || Block::YesNo { yes: false },
    Some(Gap::YesNo),
);
const GOOD: Sign = (
    "Good",
    Icon::ThumbUp,
    || Block::Side { side: Side::Good },
    Some(Gap::Side),
);
const EVIL: Sign = (
    "Evil",
    Icon::ThumbDown,
    || Block::Side { side: Side::Evil },
    Some(Gap::Side),
);

const CLOCKWISE: Sign = (
    "Clockwise",
    Icon::Clockwise,
    || Block::Direction { clockwise: true },
    None,
);
const ANTICLOCKWISE: Sign = (
    "Anticlockwise",
    Icon::Anticlockwise,
    || Block::Direction { clockwise: false },
    None,
);

/// The message so far, and everything to make it of.
#[component]
pub fn Compose(
    /// Sends what there is. An empty message of a player says that they understood.
    send: Callback<Vec<Block>>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let parts = Memo::new(move |_| writing.draft().parts);
    let full = Memo::new(move |_| parts.with(|parts| parts.len() >= MOST_BLOCKS));
    let empty = Memo::new(move |_| parts.with(Vec::is_empty));
    let runs = desk.runs();
    let take_out = Callback::new(move |at: usize| {
        writing.change(|draft| {
            if at < draft.parts.len() {
                draft.parts.remove(at);
            }
        });
    });
    let wants = move |gap: Option<Gap>| gap.is_some() && writing.wanted.get() == gap;
    let sign = move |(name, icon, block, gap): Sign| {
        let side = match block() {
            Block::Side { side } => Some(side),
            _ => None,
        };
        let name = side.map_or_else(|| name.to_string(), |side| desk.side_name(side));
        view! {
            <button
                type="button"
                class="sign"
                class:good=side == Some(Side::Good)
                class:evil=side == Some(Side::Evil)
                class:wanted=move || wants(gap)
                on:click=move |_| writing.add(block())
            >
                <Small icon/>
                <span>{name}</span>
            </button>
        }
    };
    let number = move |number: u32| {
        view! {
            <button
                type="button"
                class="sign"
                class:wanted=move || wants(Some(Gap::Number))
                on:click=move |_| writing.add(Block::Number { number })
            >
                <Die number/>
                <span>{number}</span>
            </button>
        }
    };
    let ask = move |name: &'static str, icon: Icon, gap: Gap| {
        view! {
            <button type="button" class="sign" on:click=move |_| writing.ask(gap)>
                <Small icon/>
                <span>{name}</span>
            </button>
        }
    };
    let signs = if runs {
        view! {
            {[UNDERSTOOD, YES, NO, GOOD, EVIL, CLOCKWISE, ANTICLOCKWISE].map(sign).collect_view()}
            {(0..=5).map(number).collect_view()}
        }
        .into_any()
    } else {
        view! { {[YES, NO].map(sign).collect_view()} }.into_any()
    };
    let words = Memo::new(move |_| writing.step.get() == Step::Words);
    let press = move |_| send.run(parts.get_untracked());
    let blocked = move || writing.sending.is_waiting() || !desk.live() || (runs && empty.get());
    view! {
        <div class="draft" role="group" aria-label="Message">
            <span class="which">"Message"</span>
            {move || {
                // Not with `empty`, which comes from it. See `from_centre` in the circle.
                let parts = parts.get();
                (!parts.is_empty()).then(|| view! { <Blocks blocks=parts take_out/> })
            }}
            <button
                type="button"
                class="quiet bin"
                aria-label="Throw the message away"
                title="Throw the message away"
                disabled=move || empty.get()
                on:click=move |_| writing.change(|draft| draft.parts.clear())
            >
                <Small icon=Icon::Bin/>
            </button>
        </div>
        <fieldset disabled=move || full.get()>
            <div class="signs" role="group" aria-label="Add">
                {signs}
                {ask("Player", Icon::Person, Gap::Player)}
                {ask("Character", Icon::Mask, Gap::Character)}
                {ask("Custom", Icon::Bubble, Gap::Text)}
            </div>
            <Show when=move || words.get()>
                <Words/>
            </Show>
            {runs.then(|| view! { <Prepared/> })}
        </fieldset>
        <div class="go">
            <button type="button" disabled=blocked on:click=press>
                {move || {
                    if runs || !empty.get() {
                        "Send".into_any()
                    } else {
                        view! { <Small icon=Icon::ThumbUp/> "Understood" }.into_any()
                    }
                }}
            </button>
        </div>
    }
}

/// Their own words.
#[component]
fn Words() -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let field = NodeRef::<Input>::new();
    Effect::new(move |_| {
        if let Some(field) = field.get() {
            let _ = field.focus();
        }
    });
    let add = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let text = typed(field).trim().to_string();
        if !text.is_empty() {
            writing.chose(Block::Text { text });
        }
    };
    view! {
        <form class="row" on:submit=add>
            <input
                node_ref=field
                aria-label="Your own words"
                placeholder="Your own words"
                autocomplete="off"
                maxlength=LONGEST_TEXT.to_string()
            />
            <button type="submit">"Add"</button>
        </form>
    }
}

/// Messages that are ready: those of the reader's own character, and then those of
/// the rules pack. Other characters' are in a list, for someone who was shown
/// another one.
#[component]
fn Prepared() -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let start = move |preset: &Preset| {
        let board = untrack(|| desk.board());
        let to = untrack(|| writing.readers());
        writing.start(preset.fill(&desk.content(), &board.seats, &board.bluffs, &to));
    };
    let theirs = desk.part(|board| {
        let seats = board.seats.iter();
        let characters = seats.filter_map(|seat| Some((seat.id, seat.character.clone()?)));
        characters.collect::<BTreeMap<_, _>>()
    });
    let here = Memo::new(move |_| {
        let to = writing.readers();
        theirs.with(|theirs| {
            let characters = to.iter().filter_map(|seat| theirs.get(seat));
            characters.cloned().collect::<Vec<String>>()
        })
    });
    let own = move || {
        let content = desk.content();
        let type_color = |character: &Character| {
            let character_type = content.character_type(&character.character_type);
            character_type.map(|character_type| character_type.color.clone())
        };
        let characters = content.characters.iter();
        let characters = characters.filter(|one| here.with(|here| here.contains(&one.id)));
        let all = characters.flat_map(|character| {
            let messages = character.messages.iter();
            messages.map(|preset| (character.clone(), preset.clone()))
        });
        all.map(|(character, preset)| {
            let mut look = preset.look.clone();
            look.color = look.color.or_else(|| type_color(&character));
            let name = preset.name.clone();
            view! { <Card look name character=Some(character) press=move || start(&preset)/> }
        })
        .collect_view()
    };
    // Only some characters see the board, and only as it is now. Nobody else gets it
    // along with them.
    let seen = Memo::new(move |_| {
        let (board, to) = (desk.board(), writing.readers());
        !to.is_empty() && to.iter().all(|seat| sees_board(desk, &board, *seat))
    });
    let copy = move || {
        seen.get().then(|| {
            view! {
                <button
                    type="button"
                    class="prepared"
                    on:click=move |_| writing.step.set(Step::Board)
                >
                    <Small icon=Icon::Ring/>
                    <span>"Show the board"</span>
                    <span class="star"><Small icon=Icon::Star/></span>
                </button>
            }
        })
    };
    let general = desk.content().starts().into_iter().map(|preset| {
        let (look, name) = (preset.look.clone(), preset.name.clone());
        view! { <Card look name character=None press=move || start(&preset)/> }
    });
    let others = Memo::new(move |_| {
        let content = desk.content();
        let in_play = |id: &String| theirs.with(|all| all.values().any(|other| other == id));
        let characters = content.characters.iter().filter(|one| {
            (one.on_script || in_play(&one.id)) && !here.with(|here| here.contains(&one.id))
        });
        let presets = characters.flat_map(|character| {
            let presets = character.messages.iter();
            presets.map(|preset| {
                let name = format!("{}: {}", character.name, preset.name);
                (name, preset.clone())
            })
        });
        presets.collect::<Vec<_>>()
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
            start(preset);
        }
    };
    view! {
        <div class="ready" role="group" aria-label="Ready messages">
            {own}
            {general.collect_view()}
            {copy}
        </div>
        <Show when=move || others.with(|others| !others.is_empty())>
            <Choose
                prompt="Messages of other characters…"
                label="Messages of other characters"
                options=Signal::derive(listed)
                choose
            />
        </Show>
    }
}

/// Every character of the script, and whoever else is in play.
#[component]
pub fn PickCharacter() -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let board = untrack(|| desk.board());
    let in_play = |id: &String| {
        let mut seats = board.seats.iter();
        seats.any(|seat| seat.character.as_ref() == Some(id))
    };
    let players = desk.character_types(TypeKind::Player).into_iter();
    let character_types = players.chain(desk.character_types(TypeKind::Traveller));
    // Typing narrows them down, and Enter takes the first that is left.
    let query = RwSignal::new(String::new());
    let matches = move |name: &str| {
        query.with(|query| name.to_lowercase().contains(&query.trim().to_lowercase()))
    };
    let order = StoredValue::new(Vec::<(String, String)>::new());
    let search = NodeRef::<Input>::new();
    Effect::new(move |_| {
        if let Some(search) = search.get() {
            // After the dialog itself takes the keyboard.
            request_animation_frame(move || _ = search.focus());
        }
    });
    let first = move |event: leptos::ev::KeyboardEvent| {
        if event.key() != "Enter" {
            return;
        }
        event.prevent_default();
        let found = order.with_value(|order| {
            let mut all = order.iter();
            all.find(|(_, name)| matches(name))
                .map(|(id, _)| id.clone())
        });
        if let Some(id) = found {
            writing.chose(Block::Characters {
                characters: vec![id],
            });
        }
    };
    let tile = move |character: Character| {
        let (id, about) = (character.id.clone(), character.ability.clone());
        let name = character.name.clone();
        order.update_value(|order| order.push((id.clone(), name.clone())));
        let choose = move |_| {
            let characters = vec![id.clone()];
            writing.chose(Block::Characters { characters });
        };
        view! {
            <li hidden=move || !matches(&name)>
                <button type="button" class="tile" title=about on:click=choose>
                    <span class="disc">
                        <Printed character/>
                    </span>
                </button>
            </li>
        }
    };
    let character_types = character_types.filter_map(|(name, mut characters)| {
        characters.retain(|one| one.on_script || in_play(&one.id));
        let character_type = characters.first()?.character_type.clone();
        let color = desk
            .content()
            .character_type(&character_type)
            .map(|character_type| character_type.color.clone());
        let names: Vec<String> = characters.iter().map(|one| one.name.clone()).collect();
        let none = move || !names.iter().any(|name| matches(name));
        let tiles = characters.into_iter().map(tile).collect_view();
        Some(view! {
            <section class="character-type" style:--type=super::look::tint(color) hidden=none>
                <h3>{name}</h3>
                <ul class="tiles">{tiles}</ul>
            </section>
        })
    });
    let character_types = character_types.collect_view();
    view! {
        <Place title="Select a character">
            <input
                type="search"
                class="find"
                placeholder="Search"
                aria-label="Search characters"
                autocomplete="off"
                node_ref=search
                prop:value=move || query.get()
                on:input=move |event| query.set(event_target_value(&event))
                on:keydown=first
            />
            <div class="all-types">{character_types}</div>
            <Show when=move || order.with_value(|order| !order.iter().any(|(_, name)| matches(name)))>
                <p class="note">"No character has that name."</p>
            </Show>
        </Place>
    }
}

/// A copy of the board, to change before it goes into the message.
#[component]
pub fn PrepareBoard() -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    // One that is already in the message goes on from there.
    let there = untrack(|| writing.draft()).parts.into_iter();
    let mut there = there.filter_map(|block| match block {
        Block::Board { board } => Some(board),
        _ => None,
    });
    let now = untrack(|| desk.board());
    let copy = there.next();
    let copy = copy.unwrap_or_else(|| BoardCopy::of(&now.seats, &now.mutators));
    let copying = Copying::new(desk, copy);
    let add = move |_| {
        writing.change(|draft| {
            draft
                .parts
                .retain(|block| !matches!(block, Block::Board { .. }));
        });
        writing.chose(Block::Board {
            board: copying.board(),
        });
    };
    view! {
        <Place title="What they will see">
            <CopyEditor copying/>
            <div class="go">
                <button type="button" on:click=add>
                    "Add to the message"
                </button>
            </div>
        </Place>
    }
}

/// Something to choose in place of the message, with a way back to it.
#[component]
fn Place(title: &'static str, children: Children) -> impl IntoView {
    let desk: Desk = expect_context();
    let place = NodeRef::<Section>::new();
    // The button that led here is gone.
    Effect::new(move |_| {
        if let Some(place) = place.get() {
            let _ = place.focus();
        }
    });
    view! {
        <section class="place" aria-label=title tabindex="-1" node_ref=place>
            <header>
                <h2>{title}</h2>
                <button
                    type="button"
                    class="quiet"
                    on:click=move |_| desk.letters.writing.back()
                >
                    "Cancel"
                </button>
            </header>
            {children()}
        </section>
    }
}

/// In the middle of the circle, while a player is being chosen on it.
#[component]
pub fn NameSomeone() -> impl IntoView {
    let desk: Desk = expect_context();
    let writing = desk.letters.writing;
    let escaped = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" {
            writing.back();
        }
    });
    on_cleanup(move || escaped.remove());
    let more = move || writing.naming.get() == Some(Naming::Reader);
    // Everyone who can get it and doesn't yet.
    let others = move || {
        let to = writing.readers();
        let here = readers(&desk.board()).into_iter().map(|(id, _)| id);
        let others = here.filter(|id| !to.contains(id) && writing.can_read(desk, *id));
        others.collect::<Vec<_>>()
    };
    let add_all = move |_| {
        let others = untrack(others);
        writing.change(|draft| draft.also.extend(others));
    };
    view! {
        <h2>{move || if more() { "Select more recipients" } else { "Select a player" }}</h2>
        <div class="actions">
            <Show when=more>
                <button
                    type="button"
                    class="quiet"
                    disabled=move || others().is_empty()
                    on:click=add_all
                >
                    "Select all"
                </button>
            </Show>
            <button type="button" class:quiet=move || !more() on:click=move |_| writing.back()>
                {move || if more() { "Done" } else { "Cancel" }}
            </button>
        </div>
    }
}

/// What a storyteller sends, or a player answers.
pub fn send(desk: Desk, command: Command) {
    let writing = desk.letters.writing;
    writing.sent_from.set_value(writing.about.get_untracked());
    writing.sending.send(command);
}
