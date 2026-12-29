//! A session, as storytellers, players and spectators see it. It is drawn only in
//! the browser, from what the server sends. See `seen` for what that is.

mod about;
mod actions;
mod arrows;
mod art;
mod blocks;
mod characters;
mod chat;
mod circle;
mod clock;
mod compose;
mod copy;
mod day;
mod desk;
mod dialogs;
mod faces;
mod fields;
mod files;
mod floating;
mod geometry;
mod history;
mod kept_open;
mod keys;
mod lid;
mod link;
mod look;
mod motion;
mod mutators;
mod night;
mod notices;
mod one_line;
mod out;
mod pairs;
mod people;
mod pointer;
mod received;
mod reminders;
mod reveal;
mod rules;
mod seat;
mod seen;
mod settings;
mod setup;
mod sheets;
mod sky;
mod slide;
mod sounds;
mod timer;
mod trays;
mod voice;

use art::{Icon, Small};
use desk::{Desk, Picking, Tab, phase_name};
use leptos::html::{Aside, Section};
use leptos::prelude::*;
use leptos::web_sys::HtmlElement;
use leptos_meta::Title;
use link::{Link, State};
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use lots_types::sessions::view::Sitter;
use seen::Kind;
use slide::{Panel, Slides};
use voice::Voice;
use wasm_bindgen::JsCast;

/// A session, from connecting to it until it is gone.
#[component]
pub fn Session(code: String) -> impl IntoView {
    let link = Link::open(code);
    // It stays connected while boards come and go.
    let voice = Voice::new(link);
    let kind = Memo::new(move |_| link.seen.with(|seen| Some(seen.as_ref()?.you.kind)));
    let ready = Memo::new(move |_| kind.get().is_some());
    let out = Memo::new(move |_| link.state.get() == State::Out);
    move || {
        // Other files keep the board, and what it shows comes from them; see
        // `with_files`.
        if out.get() {
            view! { <out::Out link/> }.into_any()
        } else if ready.get() {
            view! {
                {move || {
                    link.content.track();
                    view! { <Pictures link/> }
                }}
                {
                    // The same board, whatever part they have; see `with_part`.
                    let kind = Signal::derive(move || kind.get().unwrap_or(Kind::Spectator));
                    view! { <Board link voice kind/> }
                }
            }
            .into_any()
        } else {
            view! { <crate::pages::session::Opening/> }.into_any()
        }
    }
}

/// Drawn again when other files are chosen, for what reads them once. The circle
/// isn't: it stays, and only what is on it changes.
pub fn with_files<V: IntoView + 'static>(
    desk: Desk,
    draw: impl Fn() -> V + Send + Sync + 'static,
) -> impl IntoView {
    move || {
        desk.link.content.track();
        draw()
    }
}

/// Drawn again when someone sees more or less of the board, for what reads that
/// once: what is around the circle. The circle stays.
pub fn with_part<V: IntoView + 'static>(
    desk: Desk,
    draw: impl Fn() -> V + Send + Sync + 'static,
) -> impl IntoView {
    move || {
        desk.sight.track();
        draw()
    }
}

/// Asks for every picture on the script at once. Otherwise the sites that have
/// them could tell from a single request which character someone has.
#[component]
fn Pictures(link: Link) -> impl IntoView {
    let content = link.content.get_untracked();
    let characters = content.iter().flat_map(|content| &content.characters);
    let on_script = characters.filter(|character| character.on_script);
    // Every side's picture, so that asking for one later says nothing.
    let pictures = on_script
        .flat_map(|character| {
            let mut links = character.images.clone();
            if links.is_empty() {
                links.extend(character.image.clone());
            }
            links
        })
        .map(|image| view! { <img referrerpolicy="no-referrer" src=image alt=""/> })
        .collect_view();
    view! { <div hidden>{pictures}</div> }
}

#[component]
fn Board(link: Link, voice: Voice, kind: Signal<Kind>) -> impl IntoView {
    let desk = Desk::new(link, voice, kind);
    provide_context(desk);
    provide_context(Slides::new());
    provide_context(seat::Phone::watch());
    keys::follow(desk);
    seat::follow_offers(desk);
    sounds::follow_votes(desk);
    // The controls are for setting up. Once the game starts, they make way.
    let phase = desk.phase();
    let follow = move |phase| match phase {
        Phase::Setup => desk.show_controls(),
        _ => desk.hide(),
    };
    // Once characters are assigned, the circle is what to look at, also when the
    // page is opened again. A reload keeps what was open instead.
    let dealt = untrack(|| {
        let board = desk.board();
        let mut seats = board.seats.iter();
        seats.any(|seat| !seat.traveller && seat.character.is_some())
    });
    if !desk.kept && !(phase.get_untracked() == Phase::Setup && dealt) {
        follow(phase.get_untracked());
    }
    // Other files, or a new game, take it back to setting up, but whoever chose
    // that stays where they were.
    let game = desk.part(|board| board.number);
    Effect::new(move |before: Option<(Phase, u32)>| {
        let now = (phase.get(), game.get());
        if before.is_some_and(|before| before.0 != now.0 && before.1 == now.1) {
            follow(now.0);
        }
        now
    });
    // Someone who sees the board otherwise now has nothing open from before, and
    // reads where they would start.
    Effect::new(move |before: Option<Kind>| {
        let now = desk.sight.get();
        if before.is_some_and(|before| before != now) {
            desk.picking.set(None);
            desk.chosen.set(None);
            desk.changing.set(None);
            desk.texts.start_over(desk.kind());
            // The controls are for running the game, so they close for whoever
            // stepped down.
            if desk.runs() {
                follow(phase.get_untracked());
            } else {
                desk.hide();
            }
        }
        now
    });
    // What was being picked came from the other files.
    Effect::new(move |before: Option<()>| {
        desk.link.content.track();
        if before.is_some() {
            desk.picking.set(None);
        }
    });
    let revealing = desk.part(desk::revealing);
    let title = move || {
        let script = desk.link.content.with(|content| {
            content
                .as_ref()
                .map(|content| content.script.name.clone())
                .unwrap_or_default()
        });
        if script.is_empty() {
            "Session".into()
        } else {
            script
        }
    };
    view! {
        <Title text=move || crate::titled(&title())/>
        <div
            class="board"
            style:--seat=move || format!("{:.1}px", desk.teller_size())
            class:night=desk.night()
            class:no-hints=move || !desk.key_hints.get()
            class:colors-red-green=move || desk.look.with(|look| look.colors == look::Colors::RedGreen)
            class:colors-blue-yellow=move || {
                desk.look.with(|look| look.colors == look::Colors::BlueYellow)
            }
            style:--reminder-scale=move || {
                format!("{:.2}", look::Look::scale(desk.look.with(|look| look.reminders)))
            }
            class:day=move || matches!(phase.get(), Phase::Day { .. })
            class:revealing=revealing
            class:naming=move || desk.letters.writing.naming.get().is_some()
        >
            <Table/>
            {with_part(desk, move || view! {
                <seat::Sheet/>
                <chat::Passed/>
                <dialogs::Doubt/>
                <reminders::Choosing/>
                <characters::ChangeCharacter/>
                {desk.sees_all().then(|| view! { <night::Waking/> })}
                {move || desk.plays().then(|| view! { <received::Reading/> })}
                <settings::Settings/>
                <about::About/>
                <reveal::Ending/>
                <voice::Check/>
                <voice::Numbers/>
            })}
        </div>
    }
}

/// The game while it is being played.
#[component]
fn Table() -> impl IntoView {
    let desk: Desk = expect_context();
    let locked = move || !desk.live();
    let picking = Memo::new(move |_| desk.picks());
    let pickable = motion::linger(Signal::derive(move || picking.get().is_some()));
    let picked = motion::last(move || picking.get());
    let (side, stage) = (NodeRef::<Aside>::new(), NodeRef::<Section>::new());
    let slides: Slides = expect_context();
    slides.watch(stage);
    let shown = Memo::new(move |_| desk.tab.get().is_some());
    let arranged = Memo::new(move |_| desk.arranges() && desk.chosen.get().is_some());
    desk.sheets
        .make_space(shown, desk.floats, move || desk.hide());
    // On a phone they open below the circle.
    Effect::new(move |before: Option<bool>| {
        let open = desk.tab.get().is_some();
        if before == Some(false)
            && open
            && let Some(side) = side.get_untracked()
        {
            side.scroll_into_view();
        }
        open
    });
    // Something else to read starts at its top.
    let phase = desk.phase();
    Effect::new(move |_| {
        desk.tab.track();
        desk.chosen.track();
        phase.track();
        if let Some(side) = side.get() {
            side.set_scroll_top(0);
        }
    });
    // In the final reveal everything stays where it is, so that the circle does too,
    // and the styles hide what would give something away.
    let revealing = desk.part(desk::revealing);
    Effect::new(move |_| {
        if revealing.get() {
            desk.chosen.set(None);
            desk.talking.set(false);
            desk.opened.close();
        }
    });
    view! {
        <Bar>
            <Show when=move || !revealing.get() fallback=|| view! { <reveal::Steps/> }>
                {with_part(desk, move || with_files(desk, || view! { <PhaseBar/> }))}
                {with_part(desk, || view! { <timer::Timer/> })}
            </Show>
        </Bar>
        {with_part(desk, move || view! { <Show when=move || shown.get()>
            <aside class="side" node_ref=side aria-label="Controls">
                {slides.away(Panel::Side, side)}
                <Show
                    when=move || arranged.get()
                    fallback=move || with_files(desk, || view! { <Tabs/> })
                >
                    <fieldset disabled=locked>
                        <seat::SeatPanel/>
                    </fieldset>
                </Show>
            </aside>
        </Show> })}
        <faces::Tellers/>
        {with_part(desk, move || with_files(desk, || view! { <trays::Trays/> }))}
        <div class="notices">
            <Refused/>
            {with_part(desk, || view! {
                <notices::Notices/>
                <voice::Asks/>
            })}
        </div>
        <section
            class="stage"
            node_ref=stage
            aria-label=move || {
                if revealing.get() {
                    "The final reveal".to_string()
                } else {
                    let content = desk.link.content.get();
                    let circle = content.as_ref().map_or("Circle", |content| content.terms.circle());
                    format!("The {}", desk::in_sentence(circle))
                }
            }
        >
            // What is chosen from lies over it, and then nothing under that can be pressed.
            <div class="ring-under" inert=move || picking.get().is_some()>
                <faces::Seats/>
            </div>
            <Show when=move || pickable.get()>
                <div class="choosing-over" class:going=move || picking.get().is_none()>
                    {move || picked.get().map(|picking| view! { <setup::Picker picking/> })}
                </div>
            </Show>
            <voice::Gallery/>
            {with_part(desk, move || with_files(desk, || view! { <faces::Standing/> }))}
        </section>
        {with_part(desk, move || with_files(desk, || view! { <sheets::RightSheets/> }))}
        {with_part(desk, move || desk.sees_all().then(|| view! { <history::History/> }))}
    }
}

/// Whether there is a keyboard, as opposed to one that covers half the screen.
fn has_keyboard() -> bool {
    let fine = window().match_media("(hover: hover) and (pointer: fine)");
    fine.ok().flatten().is_some_and(|query| query.matches())
}

/// The session's details, with how many people are connected to it.
#[component]
fn SessionButton() -> impl IntoView {
    let desk: Desk = expect_context();
    let here = desk.part(|board| {
        let tellers = board.storytellers.iter().filter(|one| !one.away).count();
        let sitting = board.sitters.values();
        let players = sitting.filter(|one| matches!(one, Sitter::Here)).count();
        tellers + players + board.spectators.len()
    });
    view! {
        <button
            type="button"
            class="quiet people-here"
            title="The session and who is in it"
            aria-keyshortcuts=move || keys::hint(desk, keys::Action::Session)
            on:click=move |_| desk.about.set(true)
        >
            <Small icon=Icon::Person/>
            // Named by what it shows, so that the name has the number in it as seen.
            <span class="unseen">"Session, "</span>
            <span>{here}</span>
            <span class="unseen">
                {move || if here.get() == 1 { " person here" } else { " people here" }}
            </span>
            {move || {
                keys::hint(desk, keys::Action::Session)
                    .map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })
            }}
        </button>
    }
}

/// The button that opens the controls.
const CONTROLS: &str = "controls";

/// The top of the screen, in place of the one that other pages have. `children`
/// need the connection, and the rest doesn't.
#[component]
fn Bar(children: Children) -> impl IntoView {
    let desk: Desk = expect_context();
    let open = move || desk.tab.get().is_some();
    let sets_up = desk.part(move |board| desk.runs() && !desk::revealing(board));
    let bar = NodeRef::new();
    one_line::keep(bar);
    view! {
        <div class="bar" node_ref=bar>
            {move || sets_up
                .get()
                .then(|| {
                    view! {
                        <button
                            type="button"
                            id=CONTROLS
                            class="quiet"
                            aria-expanded=move || open().to_string()
                            on:click=move |_| {
                                if untrack(open) { desk.hide() } else { desk.show_controls() }
                            }
                        >
                            "Setup"
                        </button>
                    }
                })}
            <fieldset disabled=move || !desk.live()>{children()}</fieldset>
            // Beside the timer, which often says it is time.
            <voice::CallBack/>
            <div class="session">
                {move || desk.plays().then(|| view! { <received::Again/> })}
                <button
                    type="button"
                    class="quiet town"
                    aria-pressed=move || desk.town.get().to_string()
                    aria-keyshortcuts=move || keys::hint(desk, keys::Action::Town)
                    title="Every token turned over: who lives, and who still has a vote"
                    on:click=move |_| desk.town.update(|town| *town = !*town)
                >
                    "Town square"
                    {move || {
                        keys::hint(desk, keys::Action::Town)
                            .map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })
                    }}
                </button>
                {move || (desk.plays() || desk.runs()).then(|| view! { <day::AskToSpeak/> })}
                <voice::Controls/>
                <SessionButton/>
                <button
                    type="button"
                    class="quiet icon-only"
                    aria-label="Settings"
                    title=move || match keys::hint(desk, keys::Action::Settings) {
                        Some(key) => format!("Settings ({key})"),
                        None => "Settings".to_string(),
                    }
                    aria-keyshortcuts=move || keys::hint(desk, keys::Action::Settings)
                    on:click=move |_| settings::open(desk)
                >
                    <Small icon=Icon::Gear/>
                </button>
            </div>
        </div>
    }
}

/// Why the last command was refused.
#[component]
fn Refused() -> impl IntoView {
    let desk: Desk = expect_context();
    view! { <p class="notice trouble" role="alert">{move || desk.link.refused.get()}</p> }
}

/// Whether the last change of phase can still be taken back. Pressed by mistake,
/// the button goes the other way again for a while. Once there is something to
/// lose in this phase, it was meant.
fn mistaken(desk: Desk) -> bool {
    let board = desk.board();
    let voted = matches!(board.phase, Phase::Day { number }
        if board.votes.iter().any(|vote| vote.day == number));
    let used = voted || night::wrote_tonight(&board);
    !used && desk.way_back().is_some_and(|phase| phase != Phase::Setup)
}

/// Goes to the night, or to the day.
fn turn(desk: Desk) {
    desk.send(if untrack(|| mistaken(desk)) {
        Command::GoBack
    } else {
        Command::Advance
    });
}

#[component]
fn PhaseBar() -> impl IntoView {
    let desk: Desk = expect_context();
    let phase = desk.phase();
    let voting = desk.part(desk::voting);
    let no_files = desk.content().is_none();
    let night = desk.night();
    let name = desk.part(phase_name);
    let votes = move || {
        view! {
            <button type="button" class="quiet" on:click=move |_| desk.history.set(true)>
                "Votes"
            </button>
        }
    };
    if !desk.runs() {
        return view! {
            <h1 class="unseen">{move || name.get()}</h1>
            // Players and others keep track themselves.
            <Show when=move || desk.sees_all() && phase.get() != Phase::Setup>{votes()}</Show>
            <Show when=move || phase.get() != Phase::Ended>
                <notices::BoardRequest/>
            </Show>
        }
        .into_any();
    }
    view! {
        <h1 class="unseen">{move || name.get()}</h1>
        <Show
            when=move || phase.get() != Phase::Ended
            fallback=move || {
                view! {
                    // The board stays until characters are assigned again, or it is cleared.
                    <button
                        type="button"
                        on:click=move |event| {
                            // Pressing beside the picker puts it away, and this is
                            // beside it.
                            event.stop_propagation();
                            desk.again.set(true);
                            desk.show(Tab::Characters);
                            desk.picking.set(Some(Picking::Characters));
                        }
                    >
                        "Start another game"
                    </button>
                }
            }
        >
            <button
                type="button"
                disabled=move || no_files || voting.get()
                aria-keyshortcuts=move || keys::hint(desk, keys::Action::Night)
                on:click=move |_| turn(desk)
            >
                {move || if night.get() { "Go to day" } else { "Go to night" }}
                {move || {
                    keys::hint(desk, keys::Action::Night)
                        .map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })
                }}
            </button>
        </Show>
        <Show when=move || !matches!(phase.get(), Phase::Setup | Phase::Ended)>
            <button
                type="button"
                class="quiet"
                disabled=voting
                on:click=move |_| desk.ending.set(true)
            >
                "End game"
                {move || {
                    keys::hint(desk, keys::Action::End)
                        .map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })
                }}
            </button>
        </Show>
        <Show when=move || phase.get() != Phase::Setup>{votes()}</Show>
    }
    .into_any()
}

/// Everything for setting up. Pressing the open one again puts them all away.
#[component]
fn Tabs() -> impl IntoView {
    let desk: Desk = expect_context();
    let no_files = desk.content().is_none();
    let over = desk.part(|board| board.phase == Phase::Ended);
    // Once the next game is set up, or the board cleared, the next end is new.
    Effect::new(move |_| {
        if !over.get() {
            desk.again.set(false);
        }
    });
    let ended = Signal::derive(move || over.get() && !desk.again.get());
    let press = move |which: Tab| {
        desk.toggle(which);
        match desk.tab.get_untracked() {
            Some(Tab::Characters) => desk.picking.set(Some(Picking::Characters)),
            Some(_) => {}
            // The keyboard was on what has just gone.
            None => focus(CONTROLS),
        }
    };
    let tab = move |which: Tab, name: String, action: keys::Action| {
        let shown = move || keys::hint(desk, action);
        view! {
            <button
                type="button"
                aria-pressed=move || (desk.tab.get() == Some(which)).to_string()
                aria-keyshortcuts=shown
                on:click=move |_| press(which)
            >
                {name}
                {move || shown().map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })}
            </button>
        }
    };
    view! {
        <div class="switch" role="group" aria-label="Show">
            // A game that has ended stays as it is, until another is set up.
            <Show when=move || !ended.get()>
                {tab(Tab::Circle, desk.terms().circle().to_string(), keys::Action::Circle)}
            </Show>
            {tab(Tab::Game, "Game".into(), keys::Action::Rules)}
            <Show when=move || !ended.get()>
                {tab(Tab::Mutators, desk.terms().mutators().to_string(), keys::Action::Mutators)}
                {tab(Tab::Characters, "Characters".into(), keys::Action::Characters)}
            </Show>
        </div>
        <fieldset disabled=move || !desk.live()>
            {move || match desk.tab.get()? {
                Tab::Characters | Tab::Mutators if no_files => {
                    Some(
                        view! { <p class="note">"Choose a rules pack and a script first."</p> }
                            .into_any(),
                    )
                }
                Tab::Characters => Some(view! { <setup::Setup/> }.into_any()),
                Tab::Circle => Some(view! { <people::People/> }.into_any()),
                Tab::Mutators => Some(view! { <mutators::Mutators/> }.into_any()),
                Tab::Game => Some(view! { <rules::Rules/> }.into_any()),
            }}
        </fieldset>
    }
}

fn focus(id: &str) {
    let element = document().get_element_by_id(id);
    if let Some(element) = element.and_then(|element| element.dyn_into::<HtmlElement>().ok()) {
        let _ = element.focus();
    }
}
