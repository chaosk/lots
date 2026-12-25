//! Sheets on the right of the circle: the characters of this script and the order
//! of the nights. Most open as a list of names, then with its text, then close.
//! This game's bluffs and mutators, and messages, are on the left, in `trays`.

use leptos::ev::MouseEvent;
use leptos::html::{Div, Section};
use leptos::prelude::*;
use leptos::web_sys::Element;
use lots_types::sessions::content::{Character, Content, NightStep, TypeKind};
use lots_types::sessions::game::{Change, Phase, TakenTurn, turns_taken};
use lots_types::sessions::view::Board;
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::desk::Desk;
use super::faces::Picture;
use super::keys::{self, Action};
use super::pairs::ScriptPairs;
use super::sky::{Dusk, Sunrise};
use super::slide::{Panel, Slides};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sheet {
    Characters,
    FirstNight,
    OtherNights,
}

impl Sheet {
    fn name(self) -> &'static str {
        match self {
            Self::Characters => "Characters",
            Self::FirstNight => "First night",
            Self::OtherNights => "Other nights",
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

/// Whether the circle keeps a useful size between a sheet and the trays. On
/// narrow screens they are below it.
fn has_space_for_both() -> bool {
    !(992.0..1200.0).contains(&width())
}

fn width() -> f64 {
    let width = window().inner_width().ok();
    width.and_then(|width| width.as_f64()).unwrap_or_default()
}

/// What is open beside the circle.
#[derive(Clone, Copy)]
pub struct Sheets {
    /// One at a time.
    pub(super) right: RwSignal<Option<Sheet>>,
    pub(super) wide: RwSignal<bool>,
    /// Each on its own.
    pub bluffs: RwSignal<bool>,
    pub mutators: RwSignal<bool>,
    pub voices: RwSignal<bool>,
    pub(super) texts: RwSignal<bool>,
}

impl Sheets {
    /// Besides those here, there is a tray for what people write.
    pub fn new(texts: RwSignal<bool>) -> Self {
        Self {
            right: RwSignal::new(None),
            wide: RwSignal::new(false),
            bluffs: RwSignal::new(false),
            mutators: RwSignal::new(false),
            voices: RwSignal::new(false),
            texts,
        }
    }

    fn open(self, sheet: Sheet, wide: bool) {
        self.right.set(Some(sheet));
        self.wide.set(wide);
        if !has_space_for_both() {
            self.bluffs.set(false);
            self.mutators.set(false);
            self.voices.set(false);
            self.texts.set(false);
        }
    }

    pub fn is_open(self, sheet: Sheet) -> bool {
        self.right.get() == Some(sheet)
    }

    /// Opens a sheet, then widens it, then closes it.
    pub fn press(self, sheet: Sheet) {
        let wide = if self.right.get_untracked() != Some(sheet) {
            false
        } else if self.wide.get_untracked() {
            self.right.set(None);
            return;
        } else {
            true
        };
        self.open(sheet, wide);
    }

    /// Opens or closes a tray.
    pub fn toggle(self, tray: RwSignal<bool>) {
        let open = !tray.get_untracked();
        tray.set(open);
        if !open {
            return;
        }
        if !has_space_for_both() {
            self.right.set(None);
        }
    }

    /// Opens a tray that nobody asked for, so not in place of a sheet that
    /// someone opened.
    pub fn offer(self, tray: RwSignal<bool>) {
        if has_space_for_both() || self.right.get_untracked().is_none() {
            tray.set(true);
        }
    }

    /// Messages or voices, the controls and a sheet leave too little for the circle unless
    /// the screen is wide. Opening messages then hides the controls, and opening
    /// one of the others closes the messages.
    pub fn make_space(
        self,
        controls: Memo<bool>,
        floats: super::floating::Floats,
        hide_controls: impl Fn() + 'static,
    ) {
        Effect::new(move |before: Option<bool>| {
            // Those taken out of their place take none beside the circle.
            let texts = self.texts.get() && !floats.texts.is_out();
            let voices = self.voices.get() && !floats.voices.is_out();
            let writing = texts || voices;
            let (controls, sheet) = (controls.get(), self.right.get().is_some());
            let most = match width() {
                ..992.0 | 1600.0.. => 3,
                ..1200.0 => 1,
                _ => 2,
            };
            if writing && 1 + usize::from(controls) + usize::from(sheet) > most {
                if before == Some(false) {
                    hide_controls();
                } else {
                    if voices {
                        self.voices.set(false);
                    }
                    if texts {
                        self.texts.set(false);
                    }
                }
            }
            writing
        });
    }

    /// Whoever has a night's order open sees the one for tonight. It neither
    /// opens nor closes by itself.
    fn follow(self, phase: Memo<Phase>) {
        Effect::new(move |_| {
            if let Phase::Night { number } = phase.get()
                && let tonight = Sheet::of_night(number)
                && let Some(open) = self.right.get_untracked()
                && open.is_night()
                && open != tonight
            {
                self.right.set(Some(tonight));
            }
        });
    }
}

#[component]
pub fn RightSheets() -> impl IntoView {
    let desk: Desk = expect_context();
    let phase = desk.phase();
    let has_files = !desk.content().is_none();
    let all = NodeRef::<Div>::new();
    expect_context::<Slides>().watch(all);
    let nights = has_files && desk.sees_all();
    if nights {
        desk.sheets.follow(phase);
    }
    // One key for both, so it is shown on the one that it opens now.
    let night_key = move |sheet| {
        Signal::derive(move || {
            let now = Sheet::of_phase(phase.get()) == sheet;
            now.then(|| keys::hint(desk, Action::NightOrder)).flatten()
        })
    };
    view! {
        <div class="sheets" node_ref=all class:open=move || desk.sheets.right.get().is_some() class:wide=desk.sheets.wide>
            <div class="rail" role="group" aria-label="Sheets">
                {has_files
                    .then(|| {
                        view! { <SheetTab sheet=Sheet::Characters key=Signal::derive(move || keys::hint(desk, Action::Script))/> }
                    })}
                {nights
                    .then(|| {
                        view! {
                            <SheetTab sheet=Sheet::FirstNight key=night_key(Sheet::FirstNight)/>
                            <SheetTab sheet=Sheet::OtherNights key=night_key(Sheet::OtherNights)/>
                        }
                    })}
            </div>
            <Opened/>
        </div>
    }
}

#[component]
fn SheetTab(sheet: Sheet, #[prop(optional)] key: Signal<Option<String>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let shown = move || key.get();
    view! {
        <button
            type="button"
            class="quiet"
            aria-expanded=move || desk.sheets.is_open(sheet).to_string()
            aria-keyshortcuts=shown
            on:click=move |_| desk.sheets.press(sheet)
        >
            <span>{sheet.name()}</span>
            {move || shown().map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })}
        </button>
    }
}

#[component]
fn Opened() -> impl IntoView {
    let desk: Desk = expect_context();
    // Anywhere on a sheet is like its tab, except on what does something else.
    let click = move |event: MouseEvent, sheet: Sheet| {
        let target = event.target();
        let target = target.and_then(|target| target.dyn_into::<Element>().ok());
        let busy = target.is_none_or(|target| {
            let own = target.closest("button").ok().flatten();
            own.is_some()
        });
        match sheet {
            _ if busy => {}
            sheet => desk.sheets.press(sheet),
        }
    };
    let right = desk.sheets.right;
    let slides: Slides = expect_context();
    let before = StoredValue::new(None);
    move || {
        let sheet = right.get();
        let other = before.get_value() != sheet;
        before.set_value(sheet);
        sheet.map(|sheet| {
            let drawn = NodeRef::<Section>::new();
            if other {
                // It can be the same element, scrolled to where the last sheet was.
                Effect::new(move |_| {
                    if let Some(drawn) = drawn.get() {
                        drawn.set_scroll_top(0);
                    }
                });
            }
            slides.away(Panel::Sheet, drawn);
            view! {
                <section
                    class="sheet"
                    node_ref=drawn
                    aria-label=sheet.name()
                    on:click=move |event| click(event, sheet)
                >
                    {match sheet {
                        Sheet::Characters => view! { <CharacterSheet/> }.into_any(),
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
    let wide = desk.sheets.wide;
    let footnote = desk.content().footnote.clone();
    let character_types = [TypeKind::Player, TypeKind::Traveller, TypeKind::Mutator];
    let character_types = character_types
        .into_iter()
        .flat_map(|kind| desk.character_types(kind));
    let character_types = character_types
        .map(|(character_type, mut characters)| {
            characters.retain(|character| character.on_script);
            view! { <Named character_type characters wide/> }
        })
        .collect_view();
    view! {
        {character_types}
        <ScriptPairs wide/>
        // It is about the characters' text, which only the wide sheet has.
        {footnote.map(|text| view! {
            <Show when=move || wide.get()>
                <p class="footnote">{text.clone()}</p>
            </Show>
        })}
    }
}

/// Characters by name, with their text once the sheet is wide.
#[component]
fn Named(
    character_type: String,
    characters: Vec<Character>,
    wide: RwSignal<bool>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let character = |character: Character| {
        let color = content
            .type_of(&character.id)
            .map(|character_type| character_type.color.clone());
        view! {
            <li style:--type=super::look::tint(color)>
                <Portrait character=character.clone()/>
                <strong>{character.name}</strong>
                <Show when=move || wide.get()>
                    <p>{character.ability.clone()}</p>
                </Show>
            </li>
        }
    };
    (!characters.is_empty()).then(|| {
        view! {
            <h2>{character_type}</h2>
            <ul>{characters.into_iter().map(character).collect_view()}</ul>
        }
    })
}

/// A character's picture, or its first letter without one.
#[component]
fn Portrait(character: Character) -> impl IntoView {
    let letter = initial(&character.name);
    let picture = Some((character, String::new()));
    view! {
        <span class="picture">
            <Picture character=Signal::stored(picture)/>
            <span class="letter" aria-hidden="true">{letter}</span>
        </span>
    }
}

fn initial(name: &str) -> String {
    let first = name.chars().next();
    first.into_iter().flat_map(char::to_uppercase).collect()
}

/// What stands beside a step of the night.
#[derive(Clone, PartialEq)]
enum Mark {
    Character(Box<Character>),
    /// The pack's own step that begins the night.
    Dusk,
    /// The one that ends it.
    Dawn,
    /// Any other step of the pack.
    Letter,
}

/// One step for one holder of its character, or for nobody.
#[derive(Clone, PartialEq)]
struct Line {
    mark: Mark,
    seat: Option<Uuid>,
    name: String,
    reminder: Option<String>,
    color: Option<String>,
    /// Whether its character is in play, or it is the pack's own step.
    here: bool,
    /// Whether that is worth saying, because no player's name does.
    mutator: bool,
    dead: bool,
    unannounced: Option<Change>,
    /// For a character waking at another's step: the seat whose step it is.
    turn_at: Option<Uuid>,
}

/// Every step of the script, whether or not its character is in play.
/// With `turns`, and the board's tokens, characters that wake at another's step
/// too.
fn lines(board: &Board, content: &Content, night: Sheet, turns: bool) -> Vec<Line> {
    let steps = if night == Sheet::FirstNight {
        &content.first_night
    } else {
        &content.other_night
    };
    let taken = if turns {
        turns_taken(content, &board.seats, steps)
    } else {
        Vec::new()
    };
    let mut lines = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        let character = content.character(&step.id).filter(|_| step.character);
        let mark = match character {
            Some(character) => Mark::Character(Box::new(character.clone())),
            None if at == 0 => Mark::Dusk,
            None if at + 1 == steps.len() => Mark::Dawn,
            None => Mark::Letter,
        };
        let holders = board.seats.iter();
        let holders =
            holders.filter(|seat| step.character && seat.character.as_ref() == Some(&step.id));
        let mut add = |seat: Option<&lots_types::sessions::game::Seat>, here, mutator| {
            lines.push(Line {
                mark: mark.clone(),
                seat: seat.map(|seat| seat.id),
                name: step.name.clone(),
                reminder: step.reminder.clone(),
                color: content
                    .type_of(&step.id)
                    .map(|character_type| character_type.color.clone()),
                here,
                mutator,
                dead: seat.is_some_and(|seat| seat.dead),
                unannounced: seat.and_then(|seat| seat.unannounced),
                turn_at: None,
            });
        };
        // A storyteller's is in play as a mutator is.
        let with_teller = board.held.values();
        let with_teller = with_teller
            .into_iter()
            .any(|held| held.character.as_ref() == Some(&step.id));
        let mutator = board.mutators.contains(&step.id) || with_teller;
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
        for turn in taken.iter().filter(|turn| turn.after == at) {
            lines.extend(taken_turn(board, content, steps, turn));
        }
    }
    lines
}

/// The lines of a character waking at another's step: one for each holder, or
/// one for nobody.
fn taken_turn(
    board: &Board,
    content: &Content,
    steps: &[NightStep],
    turn: &TakenTurn,
) -> Vec<Line> {
    let Some(character) = content.character(&turn.character) else {
        return Vec::new();
    };
    let own = steps
        .iter()
        .find(|step| step.character && step.id == turn.character);
    let holders = turn.holders.iter();
    let holders = holders.filter_map(|id| board.seats.iter().find(|seat| seat.id == *id));
    let line = |seat: Option<&lots_types::sessions::game::Seat>| Line {
        mark: Mark::Character(Box::new(character.clone())),
        seat: seat.map(|seat| seat.id),
        name: character.name.clone(),
        reminder: own.and_then(|step| step.reminder.clone()),
        color: content
            .type_of(&character.id)
            .map(|character_type| character_type.color.clone()),
        here: true,
        mutator: false,
        dead: seat.is_some_and(|seat| seat.dead),
        unannounced: seat.and_then(|seat| seat.unannounced),
        turn_at: Some(turn.at),
    };
    let mut lines: Vec<Line> = holders.map(|seat| line(Some(seat))).collect();
    if lines.is_empty() {
        lines.push(line(None));
    }
    lines
}

#[component]
fn NightSheet(night: Sheet) -> impl IntoView {
    let desk: Desk = expect_context();
    let lines = desk.part(move |board| lines(board, &desk.content(), night, desk.runs()));
    view! {
        <ol class="steps">
            {move || lines.get().into_iter().map(|line| view! { <Step line/> }).collect_view()}
        </ol>
    }
}

#[component]
fn Step(line: Line) -> impl IntoView {
    let desk: Desk = expect_context();
    let wide = desk.sheets.wide;
    let tag = |class, text: &str| view! { <span class=class>{text.to_string()}</span> };
    let secret = line.unannounced.map(|change| match change {
        Change::Death => "Died, secret",
        Change::Return => "Back, secret",
    });
    let holder = line.seat.map(|id| {
        view! {
            <button type="button" class="link" on:click=move |_| desk.chosen.set(Some(id))>
                {move || desk.name(id)}
            </button>
        }
    });
    // Waking at another's step: whose, which a link chooses too.
    let turn_at = line.turn_at.map(|id| {
        view! {
            <span class="tag turn">
                "At "
                <button type="button" class="link" on:click=move |_| desk.chosen.set(Some(id))>
                    {move || desk.name(id)}
                </button>
                "'s step"
            </span>
        }
    });
    let own = |drawing: AnyView| {
        view! { <span class="picture own" aria-hidden="true">{drawing}</span> }.into_any()
    };
    let mark = match line.mark {
        Mark::Character(character) => view! { <Portrait character=*character/> }.into_any(),
        Mark::Dusk => own(view! { <Dusk/> }.into_any()),
        Mark::Dawn => own(view! { <Sunrise/> }.into_any()),
        Mark::Letter => own(view! { <span class="letter">{initial(&line.name)}</span> }.into_any()),
    };
    view! {
        <li class:absent=!line.here style:--type=super::look::tint(line.color)>
            {mark}
            <div class="what">
                <strong>{line.name}</strong>
                <span class="who">
                    {holder} {line.mutator.then(|| tag("tag", "In play"))}
                    {turn_at}
                    {line.dead.then(|| tag("tag end", "Dead"))}
                    {secret.map(|secret| tag("tag secret", secret))}
                </span>
            </div>
            <Show when=move || wide.get()>
                <p>{line.reminder.clone()}</p>
            </Show>
        </li>
    }
}
