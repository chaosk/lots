//! A session, as storytellers, players and spectators see it. It is drawn only in
//! the browser, from what the server sends. See `seen` for what that is.

mod about;
mod chat;
mod circle;
mod clock;
mod day;
mod desk;
mod dialogs;
mod faces;
mod fields;
mod files;
mod geometry;
mod history;
mod keys;
mod link;
mod markers;
mod mutators;
mod notices;
mod out;
mod own;
mod pairs;
mod people;
mod pointer;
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
use leptos::html::Aside;
use leptos::prelude::*;
use leptos::web_sys::HtmlElement;
use leptos_meta::Title;
use link::{Link, State};
use lots_types::sessions::command::Command;
use lots_types::sessions::game::Phase;
use seen::Kind;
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
    let pictures = on_script
        .filter_map(|character| character.image.clone())
        .map(|image| view! { <img referrerpolicy="no-referrer" src=image alt=""/> })
        .collect_view();
    view! { <div hidden>{pictures}</div> }
}

#[component]
fn Board(link: Link, kind: Kind) -> impl IntoView {
    let desk = Desk::new(link, kind);
    provide_context(desk);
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
            class:night=move || matches!(phase.get(), Phase::Night { .. })
            class:day=move || matches!(phase.get(), Phase::Day { .. })
        >
            {move || {
                if revealing.get() {
                    view! { <reveal::RevealScreen/> }.into_any()
                } else {
                    view! { <Table/> }.into_any()
                }
            }}
            <chat::Passed/>
            <dialogs::Doubt/>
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
    let side = NodeRef::<Aside>::new();
    let shown = Memo::new(move |_| desk.tab.get().is_some() || desk.chosen.get().is_some());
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
    view! {
        <Bar>
            <PhaseBar/>
            <Show when=move || !ended.get()>
                <timer::Timer/>
            </Show>
        </Bar>
        <Show when=move || shown.get()>
            <aside class="side" node_ref=side aria-label="Controls">
                {slide::away(side, move || !shown.get_untracked())}
                <Show
                    when=move || desk.chosen.get().is_some()
                    fallback=move || view! { <Tabs/> }
                >
                    <fieldset disabled=locked>
                        <seat::SeatPanel/>
                    </fieldset>
                </Show>
            </aside>
        </Show>
        <trays::Trays/>
        <section class="stage" aria-label="The circle">
            <div class="notices">
                <Refused/>
                <notices::Notices/>
            </div>
            {move || {
                match picking.get() {
                    Some(picking) => view! { <setup::Picker picking/> }.into_any(),
                    None => view! { <faces::Seats/> }.into_any(),
                }
            }}
            <faces::Standing/>
        </section>
        <sheets::RightSheets/>
        <history::History/>
    }
}

/// The button that opens the controls.
const CONTROLS: &str = "controls";

/// The top of the screen, in place of the one that other pages have. `children`
/// need the connection, and the rest doesn't.
#[component]
fn Bar(children: Children) -> impl IntoView {
    let desk: Desk = expect_context();
    let open = move || desk.tab.get().is_some() && desk.chosen.get().is_none();
    view! {
        <div class="bar">
            {desk
                .runs()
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

#[component]
fn PhaseBar() -> impl IntoView {
    let desk: Desk = expect_context();
    let phase = desk.phase();
    let voting = desk.part(desk::voting);
    let no_files = desk.content().is_none();
    let night = Memo::new(move |_| matches!(phase.get(), Phase::Night { .. }));
    // Pressed by mistake, it goes the other way again for a while. Once there is
    // something to lose in this phase, it was meant.
    let used = desk.part(|board| {
        let voted = matches!(board.phase, Phase::Day { number }
            if board.votes.iter().any(|vote| vote.day == number));
        voted || board.night.iter().any(|line| line.done)
    });
    let mistaken = Memo::new(move |_| {
        !used.get() && desk.way_back().is_some_and(|phase| phase != Phase::Setup)
    });
    let turn = move |_| {
        desk.send(if mistaken.get_untracked() {
            Command::GoBack
        } else {
            Command::Advance
        });
    };
    let votes = move || {
        view! {
            <button type="button" class="quiet" on:click=move |_| desk.history.set(true)>
                "Votes"
            </button>
        }
    };
    if !desk.runs() {
        return view! {
            <h1 class="unseen">{move || phase_name(phase.get())}</h1>
            <Show when=move || phase.get() != Phase::Setup>{votes()}</Show>
            <Show when=move || phase.get() != Phase::Ended>
                <notices::BoardRequest/>
            </Show>
        }
        .into_any();
    }
    view! {
        <h1 class="unseen">{move || phase_name(phase.get())}</h1>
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
                on:click=turn
            >
                {move || if night.get() { "Go to day" } else { "Go to night" }}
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
