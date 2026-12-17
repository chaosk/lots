//! A session, as storytellers, players and spectators see it. It is drawn only in
//! the browser, from what the server sends. See `seen` for what that is.

mod about;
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
mod geometry;
mod history;
mod keys;
mod lid;
mod link;
mod motion;
mod mutators;
mod night;
mod notices;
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
mod setup;
mod sheets;
mod sky;
mod slide;
mod timer;
mod trays;

use desk::{Desk, Picking, Tab, phase_name};
use leptos::html::{Aside, Section};
use leptos::prelude::*;
use leptos::web_sys::HtmlElement;
use leptos_meta::Title;
use link::{Link, State};
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use seen::Kind;
use slide::{Panel, Slides};
use wasm_bindgen::JsCast;

/// A session, from connecting to it until it is gone.
#[component]
pub fn Session(code: String) -> impl IntoView {
    let link = Link::open(code);
    let kind = Memo::new(move |_| link.seen.with(|seen| Some(seen.as_ref()?.you.kind)));
    let ready = Memo::new(move |_| kind.get().is_some());
    let out = Memo::new(move |_| link.state.get() == State::Out);
    move || {
        // Other files mean another board, with nothing kept from the last one.
        link.content.track();
        if out.get() {
            view! { <out::Out link/> }.into_any()
        } else if ready.get() {
            view! {
                <Pictures link/>
                {move || kind.get().map(|kind| view! { <Board link kind/> })}
            }
            .into_any()
        } else {
            view! { <p class="opening" role="status">"Opening the session…"</p> }.into_any()
        }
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
fn Board(link: Link, kind: Kind) -> impl IntoView {
    let desk = Desk::new(link, kind);
    provide_context(desk);
    provide_context(Slides::new());
    provide_context(seat::Phone::watch());
    keys::follow(desk);
    // The controls are for setting up. Once the game starts, they make way.
    let phase = desk.phase();
    let follow = move |phase| match phase {
        Phase::Setup => desk.show_controls(),
        _ => desk.hide(),
    };
    follow(phase.get_untracked());
    Effect::new(move |before: Option<Phase>| {
        let now = phase.get();
        if before.is_some_and(|before| before != now) {
            follow(now);
        }
        now
    });
    let revealing = desk.part(desk::revealing);
    let title = move || {
        let script = desk.content().script.name.clone();
        if script.is_empty() {
            "Session".into()
        } else {
            script
        }
    };
    view! {
        <Title text=move || format!("{} · LOTS", title())/>
        <div
            class="board"
            style:--seat=move || format!("{:.1}px", desk.token.get())
            class:night=desk.night()
            class:day=move || matches!(phase.get(), Phase::Day { .. })
            class:revealing=revealing
            class:naming=move || desk.letters.writing.naming.get().is_some()
        >
            <Table/>
            <seat::Sheet/>
            <chat::Passed/>
            <dialogs::Doubt/>
            <reminders::Choosing/>
            <characters::ChangeCharacter/>
            {desk.sees_all().then(|| view! { <night::Waking/> })}
            {desk.plays().then(|| view! { <received::Reading/> })}
            <keys::Help/>
            <about::About/>
            <reveal::Ending/>
        </div>
    }
}

/// The game while it is being played.
#[component]
fn Table() -> impl IntoView {
    let desk: Desk = expect_context();
    let locked = move || !desk.live();
    let ended = Memo::new(move |_| desk.ended());
    let picking = Memo::new(move |_| desk.picks());
    let pickable = motion::linger(Signal::derive(move || picking.get().is_some()));
    let picked = motion::last(move || picking.get());
    let (side, stage) = (NodeRef::<Aside>::new(), NodeRef::<Section>::new());
    let slides: Slides = expect_context();
    slides.watch(stage);
    let shown = Memo::new(move |_| desk.tab.get().is_some());
    let arranged = Memo::new(move |_| desk.arranges() && desk.chosen.get().is_some());
    desk.sheets.make_space(shown, move || desk.hide());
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
                <PhaseBar/>
                <Show when=move || !ended.get()>
                    <timer::Timer/>
                </Show>
            </Show>
        </Bar>
        <Show when=move || shown.get()>
            <aside class="side" node_ref=side aria-label="Controls">
                {slides.away(Panel::Side, side)}
                <Show
                    when=move || arranged.get()
                    fallback=move || view! { <Tabs/> }
                >
                    <fieldset disabled=locked>
                        <seat::SeatPanel/>
                    </fieldset>
                </Show>
            </aside>
        </Show>
        <faces::Tellers/>
        <trays::Trays/>
        <div class="notices">
            <Refused/>
            <notices::Notices/>
        </div>
        <section
            class="stage"
            node_ref=stage
            aria-label=move || if revealing.get() { "The final reveal" } else { "The circle" }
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
            <faces::Standing/>
        </section>
        <sheets::RightSheets/>
        {desk.sees_all().then(|| view! { <history::History/> })}
    }
}

/// Whether there is a keyboard, as opposed to one that covers half the screen.
fn has_keyboard() -> bool {
    let fine = window().match_media("(hover: hover) and (pointer: fine)");
    fine.ok().flatten().is_some_and(|query| query.matches())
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
    view! {
        <div class="bar">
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
            <div class="session">
                {desk.plays().then(|| view! { <day::AskToSpeak/> <received::Again/> })}
                <button type="button" class="quiet" on:click=move |_| desk.about.set(true)>
                    "Session"
                    <Show when=move || desk.shortcuts.get()>
                        <kbd aria-hidden="true">"L"</kbd>
                    </Show>
                </button>
                <button
                    type="button"
                    class="quiet"
                    aria-label="Keyboard shortcuts"
                    title="Keyboard shortcuts"
                    on:click=move |_| desk.help.set(true)
                >
                    "?"
                    <Show when=move || desk.shortcuts.get()>
                        <kbd aria-hidden="true">"/"</kbd>
                    </Show>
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
                    <button
                        type="button"
                        on:click=move |_| desk.send(Command::StartAnotherGame)
                    >
                        "Start another game"
                    </button>
                }
            }
        >
            <button
                type="button"
                disabled=move || no_files || voting.get()
                aria-keyshortcuts=move || desk.shortcuts.get().then_some("N")
                on:click=move |_| turn(desk)
            >
                {move || if night.get() { "Go to day" } else { "Go to night" }}
                <Show when=move || desk.shortcuts.get()>
                    <kbd aria-hidden="true">"N"</kbd>
                </Show>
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
                <Show when=move || desk.shortcuts.get()>
                    <kbd aria-hidden="true">"G"</kbd>
                </Show>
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
    let phase = desk.phase();
    let no_files = desk.content().is_none();
    let press = move |which: Tab| {
        desk.toggle(which);
        match desk.tab.get_untracked() {
            Some(Tab::Characters) => desk.picking.set(Some(Picking::Characters)),
            Some(_) => {}
            // The keyboard was on what has just gone.
            None => focus(CONTROLS),
        }
    };
    let tab = move |which: Tab, name: &'static str, key: &'static str| {
        let shown = move || desk.shortcuts.get().then_some(key);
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
            // A game that has ended stays as it is.
            <Show when=move || phase.get() != Phase::Ended>
                {tab(Tab::Circle, "Circle", "1")}
            </Show>
            {tab(Tab::Game, "Game", "2")}
            <Show when=move || phase.get() != Phase::Ended>
                {tab(Tab::Mutators, "Mutators", "4")}
            </Show>
            <Show when=move || phase.get() == Phase::Setup>
                {tab(Tab::Characters, "Characters", "5")}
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
