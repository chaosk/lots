//! Sheets beside the circle. On its right are the characters of this script and
//! the order of the nights, and on its left this game's bluffs and mutators. Most
//! open as a list of names, then with its text, then close.

use leptos::ev::MouseEvent;
use leptos::prelude::*;
use leptos::web_sys::Element;
use lots_types::sessions::command::{Command, StepKey};
use lots_types::sessions::content::{Character, Content, TeamKind};
use lots_types::sessions::game::{Change, Phase};
use lots_types::sessions::view::Board;
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::chat;
use super::desk::{Desk, Picking};
use super::faces::{Picture, longest};
use super::fields::Check;
use super::pairs::ScriptPairs;
use super::seen::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Characters,
    FirstNight,
    OtherNights,
    /// What spectators and storytellers write.
    Chat,
    Bluffs,
    Mutators,
}

impl Sheet {
    fn name(self) -> &'static str {
        match self {
            Self::Characters => "Characters",
            Self::FirstNight => "First night",
            Self::OtherNights => "Other nights",
            Self::Chat => "Spectators",
            Self::Bluffs => "Bluffs",
            Self::Mutators => "Mutators",
        }
    }

    fn of_night(number: u32) -> Self {
        if number == 1 {
            Self::FirstNight
        } else {
            Self::OtherNights
        }
    }

    /// The order for tonight, or for the next night.
    pub fn of_phase(phase: Phase) -> Self {
        match phase {
            Phase::Setup => Self::FirstNight,
            Phase::Night { number } => Self::of_night(number),
            Phase::Day { .. } | Phase::Ended => Self::OtherNights,
        }
    }

    fn is_night(self) -> bool {
        matches!(self, Self::FirstNight | Self::OtherNights)
    }
}

/// Which sheet is open on one side of the circle, and how far.
#[derive(Clone, Copy)]
struct Column {
    open: RwSignal<Option<Sheet>>,
    wide: RwSignal<bool>,
}

impl Column {
    fn new() -> Self {
        Self {
            open: RwSignal::new(None),
            wide: RwSignal::new(false),
        }
    }
}

/// Whether the circle keeps a useful size between two open sheets. On narrow
/// screens they are below it. Bluffs take little space.
fn has_space_for_both(bluffs: bool) -> bool {
    let width = window().inner_width().ok();
    let width = width.and_then(|width| width.as_f64()).unwrap_or_default();
    let enough = if bluffs { 1200.0 } else { 1500.0 };
    !(992.0..enough).contains(&width)
}

#[derive(Clone, Copy)]
pub struct Sheets {
    left: Column,
    right: Column,
    /// How the storyteller last had a night's sheet.
    nights_wide: StoredValue<bool>,
}

impl Sheets {
    pub fn new() -> Self {
        Self {
            left: Column::new(),
            right: Column::new(),
            nights_wide: StoredValue::new(false),
        }
    }

    /// The column that a sheet is in, and the other one.
    fn columns(self, sheet: Sheet) -> (Column, Column) {
        match sheet {
            Sheet::Bluffs | Sheet::Mutators => (self.left, self.right),
            _ => (self.right, self.left),
        }
    }

    fn open(self, sheet: Sheet, wide: bool) {
        let (column, other) = self.columns(sheet);
        column.open.set(Some(sheet));
        column.wide.set(wide);
        let bluffs = self.left.open.get_untracked() == Some(Sheet::Bluffs);
        if !has_space_for_both(bluffs) {
            other.open.set(None);
        }
    }

    pub fn is_open(self, sheet: Sheet) -> bool {
        let (column, _) = self.columns(sheet);
        column.open.get() == Some(sheet)
    }

    /// Opens a sheet, then widens it, then closes it. Messages and bluffs have
    /// nothing more to show when wide.
    pub fn press(self, sheet: Sheet) {
        let (column, _) = self.columns(sheet);
        let wide = if column.open.get_untracked() != Some(sheet) {
            false
        } else if column.wide.get_untracked() || matches!(sheet, Sheet::Chat | Sheet::Bluffs) {
            column.open.set(None);
            return;
        } else {
            true
        };
        self.open(sheet, wide);
        if sheet.is_night() {
            self.nights_wide.set_value(wide);
        }
    }

    fn show_tonight(self, phase: Phase) {
        if let Phase::Night { number } = phase {
            self.open(Sheet::of_night(number), self.nights_wide.get_value());
        }
    }

    /// Tonight's sheet comes by itself, and goes in the morning.
    fn follow(self, phase: Memo<Phase>) {
        Effect::new(move |before: Option<Phase>| {
            let now = phase.get();
            let open = self.right.open;
            match now {
                _ if before == Some(now) => {}
                Phase::Night { .. } => self.show_tonight(now),
                _ if before.is_some() && open.get_untracked().is_some_and(Sheet::is_night) => {
                    open.set(None);
                }
                _ => {}
            }
            now
        });
    }
}

#[component]
pub fn RightSheets() -> impl IntoView {
    let desk: Desk = expect_context();
    let phase = desk.phase();
    let has_files = !desk.content().is_none();
    let nights = has_files && desk.sees_all();
    if nights {
        desk.sheets.follow(phase);
    }
    let unread = chat::unread(desk);
    let chats = chats(desk);
    let right = desk.sheets.right;
    Effect::new(move |_| {
        if !chats.get() && desk.sheets.is_open(Sheet::Chat) {
            right.open.set(None);
        }
    });
    // One key for both, so it is shown on the one that it opens now.
    let night_key =
        move |sheet| Signal::derive(move || (Sheet::of_phase(phase.get()) == sheet).then_some("O"));
    view! {
        <div class="sheets" class:open=is_open(desk.sheets.right) class:wide=desk.sheets.right.wide>
            <div class="rail" role="group" aria-label="Sheets">
                {has_files
                    .then(|| {
                        view! { <SheetTab sheet=Sheet::Characters key=Signal::stored(Some("C"))/> }
                    })}
                {nights
                    .then(|| {
                        view! {
                            <SheetTab sheet=Sheet::FirstNight key=night_key(Sheet::FirstNight)/>
                            <SheetTab sheet=Sheet::OtherNights key=night_key(Sheet::OtherNights)/>
                        }
                    })}
                <Show when=move || chats.get()>
                    <SheetTab sheet=Sheet::Chat unread/>
                </Show>
            </div>
            <Opened column=desk.sheets.right/>
        </div>
    }
}

/// Only what spectators write, for when the rest would give something away.
#[component]
pub fn ChatColumn() -> impl IntoView {
    let desk: Desk = expect_context();
    let column = desk.sheets.right;
    if !untrack(|| desk.sheets.is_open(Sheet::Chat)) {
        column.open.set(None);
    }
    let unread = chat::unread(desk);
    let chats = chats(desk);
    view! {
        <Show when=move || chats.get()>
            <div class="sheets" class:open=is_open(column)>
                <div class="rail" role="group" aria-label="Sheets">
                    <SheetTab sheet=Sheet::Chat unread/>
                </div>
                <Opened column/>
            </div>
        </Show>
    }
}

/// Whether there is anyone to write to. At a table there are no spectators.
fn chats(desk: Desk) -> Memo<bool> {
    Memo::new(move |_| match desk.kind {
        Kind::Player => false,
        Kind::Storyteller => {
            desk.board().spectators > 0 || desk.link.chat.with(|chat| !chat.is_empty())
        }
        Kind::Watcher | Kind::Spectator => true,
    })
}

/// Only there while this game has something for it.
#[component]
pub fn LeftSheets() -> impl IntoView {
    let desk: Desk = expect_context();
    let column = desk.sheets.left;
    let bluffs = Memo::new(move |_| desk.has_bluffs());
    let mutators = desk.part(|board| !board.mutators.is_empty());
    Effect::new(move |before: Option<bool>| {
        let now = bluffs.get();
        // They are the next thing to choose once everyone has a character. But
        // they don't take the place of a sheet that someone opened.
        let free = has_space_for_both(true) || desk.sheets.right.open.get_untracked().is_none();
        if now && before == Some(false) && free && desk.runs() {
            desk.sheets.open(Sheet::Bluffs, false);
        }
        now
    });
    Effect::new(move |_| {
        let gone = match column.open.get() {
            Some(Sheet::Bluffs) => !bluffs.get(),
            Some(Sheet::Mutators) => !mutators.get(),
            _ => false,
        };
        if gone {
            column.open.set(None);
        }
    });
    view! {
        <Show when=move || bluffs.get() || mutators.get()>
            <div class="sheets left" class:open=is_open(column) class:wide=column.wide>
                <div class="rail" role="group" aria-label="This game">
                    <Show when=move || bluffs.get()>
                        <SheetTab sheet=Sheet::Bluffs/>
                    </Show>
                    <Show when=move || mutators.get()>
                        <SheetTab sheet=Sheet::Mutators/>
                    </Show>
                </div>
                <Opened column/>
            </div>
        </Show>
    }
}

fn is_open(column: Column) -> impl Fn() -> bool {
    move || column.open.get().is_some()
}

#[component]
fn SheetTab(
    sheet: Sheet,
    #[prop(optional)] key: Signal<Option<&'static str>>,
    /// Messages that arrived since.
    #[prop(optional, into)]
    unread: Signal<usize>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let (column, _) = desk.sheets.columns(sheet);
    let shown = move || key.get().filter(|_| desk.shortcuts.get());
    view! {
        <button
            type="button"
            class="quiet"
            aria-expanded=move || (column.open.get() == Some(sheet)).to_string()
            aria-keyshortcuts=shown
            on:click=move |_| desk.sheets.press(sheet)
        >
            <span>{sheet.name()}</span>
            {move || {
                let count = unread.get();
                (count > 0)
                    .then(|| {
                        view! {
                            <strong class="unread" aria-label=format!("{count} new")>
                                {count}
                            </strong>
                        }
                    })
            }}
            {move || shown().map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })}
        </button>
    }
}

#[component]
fn Opened(column: Column) -> impl IntoView {
    let desk: Desk = expect_context();
    // Anywhere on a sheet is like its tab, except on what does something else.
    let click = move |event: MouseEvent, sheet: Sheet| {
        let target = event.target();
        let target = target.and_then(|target| target.dyn_into::<Element>().ok());
        let busy = target.is_none_or(|target| {
            let own = target.closest("button, label, input").ok().flatten();
            own.is_some()
        });
        match sheet {
            _ if busy => {}
            Sheet::Bluffs | Sheet::Chat => {}
            sheet => desk.sheets.press(sheet),
        }
    };
    move || {
        column.open.get().map(|sheet| {
            view! {
                <section
                    class="sheet"
                    class:tray=sheet == Sheet::Bluffs
                    class:talks=sheet == Sheet::Chat
                    aria-label=sheet.name()
                    on:click=move |event| click(event, sheet)
                >
                    {match sheet {
                        Sheet::Characters => view! { <CharacterSheet/> }.into_any(),
                        Sheet::Bluffs => view! { <BluffTray/> }.into_any(),
                        Sheet::Mutators => view! { <MutatorSheet/> }.into_any(),
                        Sheet::Chat => view! { <chat::ChatSheet/> }.into_any(),
                        night => view! { <NightSheet night/> }.into_any(),
                    }}
                </section>
            }
        })
    }
}

/// Only what is on the script, and nothing about this game, so that it can be
/// shown to anyone.
#[component]
fn CharacterSheet() -> impl IntoView {
    let desk: Desk = expect_context();
    let wide = desk.sheets.right.wide;
    let teams = [TeamKind::Player, TeamKind::Traveller, TeamKind::Mutator];
    let teams = teams.into_iter().flat_map(|kind| desk.teams(kind));
    let teams = teams
        .map(|(team, mut characters)| {
            characters.retain(|character| character.on_script);
            view! { <Named team characters wide/> }
        })
        .collect_view();
    view! {
        {teams}
        <ScriptPairs wide/>
    }
}

/// What a player is told that nobody has, as tokens. On a player's own screen,
/// they write down what they were told. Choosing happens in place of the circle.
#[component]
fn BluffTray() -> impl IntoView {
    let desk: Desk = expect_context();
    let bluffs = desk.part(|board| board.bluffs.clone());
    let wanted = desk.part(|board| board.bluffs_wanted as usize);
    let fixed = desk.kind == Kind::Watcher;
    let select = move |_| {
        desk.chosen.set(None);
        desk.picking.set(Some(Picking::Bluffs));
    };
    let token = move |id: &String| {
        let content = desk.content();
        let character = content.character(id)?.clone();
        let color = content.team_of(id).map(|team| team.color.clone());
        let name = character.name.clone();
        let ability = character.ability.clone();
        let label = format!("{name}, change bluffs");
        let picture = Signal::stored(Some((character, String::new())));
        Some(view! {
            <li>
                <button
                    type="button"
                    class="disc"
                    disabled=fixed
                    title=ability
                    aria-label=label
                    style:--team=color
                    on:click=select
                >
                    <Picture character=picture/>
                    <span class="character" style:--longest=longest(&name)>
                        {name.clone()}
                    </span>
                </button>
            </li>
        })
    };
    let tokens = move || bluffs.with(|bluffs| bluffs.iter().map(token).collect_view());
    let missing = move || {
        let missing = wanted.get().saturating_sub(bluffs.with(Vec::len));
        let empty = move |_| {
            view! {
                <button
                    type="button"
                    class="disc empty"
                    disabled=fixed
                    aria-label="Choose a bluff"
                    on:click=select
                >
                    <span aria-hidden="true">{(!fixed).then_some("+")}</span>
                </button>
            }
        };
        (0..missing).map(empty).collect_view()
    };
    view! {
        <ul>{tokens}</ul>
        {missing}
    }
}

/// The mutators in play, by type.
#[component]
fn MutatorSheet() -> impl IntoView {
    let desk: Desk = expect_context();
    let here = desk.part(|board| board.mutators.clone());
    move || {
        let here = here.get();
        desk.teams(TeamKind::Mutator)
            .into_iter()
            .map(|(team, mut characters)| {
                characters.retain(|character| here.contains(&character.id));
                view! { <Named team characters wide=desk.sheets.left.wide/> }
            })
            .collect_view()
    }
}

/// Characters by name, with their text once the sheet is wide.
#[component]
fn Named(
    #[prop(optional)] team: Option<String>,
    characters: Vec<Character>,
    wide: RwSignal<bool>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let character = |character: Character| {
        let color = content
            .team_of(&character.id)
            .map(|team| team.color.clone());
        let picture = Some((character.clone(), String::new()));
        view! {
            <li style:--team=color>
                <span class="picture">
                    <Picture character=Signal::stored(picture)/>
                </span>
                <strong>{character.name}</strong>
                <Show when=move || wide.get()>
                    <p>{character.ability.clone()}</p>
                </Show>
            </li>
        }
    };
    (!characters.is_empty()).then(|| {
        view! {
            {team.map(|team| view! { <h2>{team}</h2> })}
            <ul>{characters.into_iter().map(character).collect_view()}</ul>
        }
    })
}

/// One step for one holder of its character, or for nobody.
#[derive(Clone, PartialEq)]
struct Line {
    step: StepKey,
    name: String,
    reminder: Option<String>,
    color: Option<String>,
    /// Whether its character is in play, or it is the pack's own step.
    here: bool,
    /// Whether that is worth saying, because no player's name does.
    mutator: bool,
    /// Nothing, unless this is tonight and there is something to do.
    done: Option<bool>,
    dead: bool,
    unannounced: Option<Change>,
}

/// Every step of the script, whether or not its character is in play.
fn lines(board: &Board, content: &Content, night: Sheet) -> Vec<Line> {
    let steps = if night == Sheet::FirstNight {
        &content.first_night
    } else {
        &content.other_night
    };
    let tonight =
        matches!(board.phase, Phase::Night { number } if Sheet::of_night(number) == night);
    let mut lines = Vec::new();
    for step in steps {
        let holders = board.seats.iter();
        let holders =
            holders.filter(|seat| step.character && seat.character.as_ref() == Some(&step.id));
        let mut add = |seat: Option<&lots_types::sessions::game::Seat>, here, mutator| {
            let key = StepKey {
                id: step.id.clone(),
                seat: seat.map(|seat| seat.id),
            };
            let line = board.night.iter().find(|line| tonight && line.step == key);
            lines.push(Line {
                step: key,
                name: step.name.clone(),
                reminder: step.reminder.clone(),
                color: content.team_of(&step.id).map(|team| team.color.clone()),
                here,
                mutator,
                done: line.map(|line| line.done),
                dead: seat.is_some_and(|seat| seat.dead),
                unannounced: seat.and_then(|seat| seat.unannounced),
            });
        };
        let mutator = board.mutators.contains(&step.id);
        let mut held = false;
        for seat in holders {
            held = true;
            add(Some(seat), true, false);
        }
        let listed = content
            .character(&step.id)
            .is_none_or(|character| character.on_script);
        if !step.character || mutator {
            add(None, true, mutator);
        } else if !held && listed {
            add(None, false, false);
        }
    }
    lines
}

#[component]
fn NightSheet(night: Sheet) -> impl IntoView {
    let desk: Desk = expect_context();
    let lines = desk.part(move |board| lines(board, &desk.content(), night));
    let steps = Memo::new(move |_| {
        lines.with(|lines| {
            lines
                .iter()
                .map(|line| line.step.clone())
                .collect::<Vec<_>>()
        })
    });
    view! {
        <ol class="night">
            <For each=move || steps.get() key=|step| (step.id.clone(), step.seat) let(step)>
                <Step step lines/>
            </For>
        </ol>
    }
}

#[component]
fn Step(step: StepKey, lines: Memo<Vec<Line>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let wide = desk.sheets.right.wide;
    let seat: Option<Uuid> = step.seat;
    let key = StoredValue::new(step);
    let line = Memo::new(move |_| {
        key.with_value(|key| lines.with(|all| all.iter().find(|line| line.step == *key).cloned()))
    });
    let is = move |what: fn(&Line) -> bool| {
        Memo::new(move |_| line.with(|line| line.as_ref().is_some_and(what)))
    };
    let (due, done, here) = (
        is(|line| line.done.is_some()),
        is(|line| line.done == Some(true)),
        is(|line| line.here),
    );
    let name = Memo::new(move |_| line.get().map(|line| line.name));
    let tick = move |done: bool| {
        desk.send(Command::TickStep {
            step: key.get_value(),
            done,
        });
    };
    let state = move || {
        let line = line.get()?;
        let tag = |class, text: &str| view! { <span class=class>{text.to_string()}</span> };
        let secret = line.unannounced.map(|change| match change {
            Change::Death => "Died, secret",
            Change::Return => "Back, secret",
        });
        Some((
            line.mutator.then(|| tag("tag", "In play")),
            line.dead.then(|| tag("tag end", "Dead")),
            secret.map(|secret| tag("tag secret", secret)),
        ))
    };
    view! {
        <li
            class:done=done
            class:absent=move || !here.get()
            style:--team=move || line.get().and_then(|line| line.color)
        >
            <div class="what">
                <Show
                    when=move || due.get() && desk.runs()
                    fallback=move || view! { <strong>{name}</strong> }
                >
                    <label>
                        <Check checked=done change=tick/>
                        <strong>{name}</strong>
                    </label>
                </Show>
                <span class="who">
                    {seat
                        .map(|id| {
                            view! {
                                <button
                                    type="button"
                                    class="link"
                                    on:click=move |_| desk.chosen.set(Some(id))
                                >
                                    {move || desk.name(id)}
                                </button>
                            }
                        })}
                    {state}
                </span>
            </div>
            <Show when=move || wide.get()>
                <p>{move || line.get().and_then(|line| line.reminder)}</p>
            </Show>
        </li>
    }
}
