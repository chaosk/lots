//! Sheets on the right of the circle: the characters of this script and the order
//! of the nights. Most open as a list of names, then with its text, then close.
//! This game's bluffs and mutators, and messages, are on the left, in `trays`.

use leptos::ev::MouseEvent;
use leptos::html::Section;
use leptos::prelude::*;
use leptos::web_sys::Element;
use lots_types::sessions::command::{Command, StepKey};
use lots_types::sessions::content::{Character, Content, TeamKind};
use lots_types::sessions::game::{Change, Phase};
use lots_types::sessions::view::Board;
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::desk::Desk;
use super::faces::Picture;
use super::fields::Check;
use super::pairs::ScriptPairs;
use super::slide;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    right: RwSignal<Option<Sheet>>,
    wide: RwSignal<bool>,
    /// Each on its own.
    pub bluffs: RwSignal<bool>,
    pub mutators: RwSignal<bool>,
    texts: RwSignal<bool>,
}

impl Sheets {
    pub fn new(texts: RwSignal<bool>) -> Self {
        Self {
            right: RwSignal::new(None),
            wide: RwSignal::new(false),
            bluffs: RwSignal::new(false),
            mutators: RwSignal::new(false),
            texts,
        }
    }

    fn open(self, sheet: Sheet, wide: bool) {
        self.right.set(Some(sheet));
        self.wide.set(wide);
        if !has_space_for_both() {
            self.bluffs.set(false);
            self.mutators.set(false);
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
        if open && !has_space_for_both() {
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

    /// Messages, the controls and a sheet leave too little for the circle unless
    /// the screen is wide. Opening messages then hides the controls, and opening
    /// one of the others closes the messages.
    pub fn make_space(self, controls: Memo<bool>, hide_controls: impl Fn() + 'static) {
        Effect::new(move |before: Option<bool>| {
            let texts = self.texts.get();
            let (controls, sheet) = (controls.get(), self.right.get().is_some());
            let most = match width() {
                ..992.0 | 1600.0.. => 3,
                ..1200.0 => 1,
                _ => 2,
            };
            if texts && 1 + usize::from(controls) + usize::from(sheet) > most {
                if before == Some(false) {
                    hide_controls();
                } else {
                    self.texts.set(false);
                }
            }
            texts
        });
    }

    fn show_tonight(self, phase: Phase) {
        if let Phase::Night { number } = phase {
            self.open(Sheet::of_night(number), false);
        }
    }

    /// Tonight's sheet comes by itself, with names only, and goes in the morning.
    fn follow(self, phase: Memo<Phase>) {
        Effect::new(move |before: Option<Phase>| {
            let now = phase.get();
            let open = self.right;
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
    // One key for both, so it is shown on the one that it opens now.
    let night_key =
        move |sheet| Signal::derive(move || (Sheet::of_phase(phase.get()) == sheet).then_some("O"));
    view! {
        <div class="sheets" class:open=move || desk.sheets.right.get().is_some() class:wide=desk.sheets.wide>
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
            </div>
            <Opened/>
        </div>
    }
}

#[component]
fn SheetTab(sheet: Sheet, #[prop(optional)] key: Signal<Option<&'static str>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let shown = move || key.get().filter(|_| desk.shortcuts.get());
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
            let own = target.closest("button, label, input").ok().flatten();
            own.is_some()
        });
        match sheet {
            _ if busy => {}
            sheet => desk.sheets.press(sheet),
        }
    };
    let right = desk.sheets.right;
    move || {
        right.get().map(|sheet| {
            let drawn = NodeRef::<Section>::new();
            // Another sheet just takes its place.
            slide::away(drawn, move || right.get_untracked().is_none());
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

/// Characters by name, with their text once the sheet is wide.
#[component]
fn Named(team: String, characters: Vec<Character>, wide: RwSignal<bool>) -> impl IntoView {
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
            <h2>{team}</h2>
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
        <ol class="steps">
            <For each=move || steps.get() key=|step| (step.id.clone(), step.seat) let(step)>
                <Step step lines/>
            </For>
        </ol>
    }
}

#[component]
fn Step(step: StepKey, lines: Memo<Vec<Line>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let wide = desk.sheets.wide;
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
