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
mod timer;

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
    let revealing = desk.part(|board| board.reveal.is_some());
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
        <div class="board">
            {move || {
                if revealing.get() {
                    view! { <reveal::RevealScreen/> }.into_any()
                } else {
                    view! { <Table/> }.into_any()
                }
            }}
            <dialogs::Doubt/>
            <keys::Help/>
            <keys::Leaving/>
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
    let picking = Memo::new(move |_| desk.picks());
    let has_files = !desk.content().is_none();
    let side = NodeRef::<Aside>::new();
    let shown = Memo::new(move |_| desk.tab.get().is_some() || desk.chosen.get().is_some());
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
            <timer::Timer/>
        </Bar>
        <Show when=move || shown.get()>
            <aside class="side" node_ref=side aria-label="Controls">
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
        {has_files.then(|| view! { <sheets::LeftSheets/> })}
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
    let hint = move |key: &'static str| {
        let shown = move || desk.shortcuts.get();
        view! {
            <Show when=shown>
                <kbd aria-hidden="true">{key}</kbd>
            </Show>
        }
    };
    view! {
        <div class="bar">
            <fieldset disabled=move || !desk.live()>{children()}</fieldset>
            <div class="session" role="group" aria-label="This session">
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
                <button type="button" class="quiet" on:click=move |_| desk.about.set(true)>
                    "Session"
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
                <button
                    type="button"
                    class="quiet"
                    on:click=move |_| desk.leaving.set(true)
                >
                    "Leave"
                    <span class="session-word">" session"</span>
                    {hint("L")}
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
    let next = move || match phase.get() {
        Phase::Setup => "Start the first night".into(),
        Phase::Night { number } => format!("Start day {number}"),
        Phase::Day { number } => format!("Start night {}", number + 1),
        Phase::Ended => String::new(),
    };
    let voting = desk.part(desk::voting);
    let no_files = desk.content().is_none();
    // Seconds left to go back, while there are any.
    let way_back = desk.part(|board| board.way_back);
    let back = Memo::new(move |_| {
        let back = way_back.get()?;
        let left = (back.until - desk.link.now.get() + 999).div_euclid(1000);
        (left > 0).then_some((back.phase, left))
    });
    let votes = move || {
        view! {
            <button type="button" class="quiet" on:click=move |_| desk.history.set(true)>
                "Votes"
            </button>
        }
    };
    if !desk.runs() {
        return view! {
            <h1>{move || phase_name(phase.get())}</h1>
            <Show when=move || phase.get() != Phase::Setup>{votes()}</Show>
            <notices::BoardRequest/>
        }
        .into_any();
    }
    view! {
        <h1>{move || phase_name(phase.get())}</h1>
        <button type="button" disabled=move || no_files || voting.get() on:click=move |_| desk.send(Command::Advance)>
            {next}
        </button>
        {move || {
            back.get()
                .map(|(phase, left)| {
                    let to = match phase {
                        Phase::Setup => "setting up".into(),
                        phase => phase_name(phase).to_lowercase(),
                    };
                    view! {
                        <button
                            type="button"
                            class="quiet"
                            disabled=voting
                            on:click=move |_| desk.send(Command::GoBack)
                        >
                            {format!("Back to {to} ({left})")}
                        </button>
                    }
                })
        }}
        <Show when=move || phase.get() != Phase::Setup>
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
            {votes()}
        </Show>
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
            {tab(Tab::Circle, "Circle", "1")}
            {tab(Tab::Game, "Game", "2")}
            {tab(Tab::Mutators, "Mutators", "4")}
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
