//! The game as a whole: its files and its extra rules.

use leptos::prelude::*;
use lots_types::sessions::VoteSettings;
use lots_types::sessions::content::About;
use lots_types::sessions::game::PACE_MS;

use super::desk::Desk;
use super::fields::Check;
use super::files::FilesPanel;
use super::pairs::GamePairs;
use crate::api;
use crate::pages::{Task, Trouble};

/// How long the pointer stays at each player, in words.
fn each_player(ms: u32) -> String {
    format!("{} s for each player", f64::from(ms) / 1000.0)
}

/// How this storyteller runs votes, in every session.
#[component]
pub fn Pace() -> impl IntoView {
    let desk: Desk = expect_context();
    let pace = desk.pace;
    let task = Task::new();
    let change = move |with: &dyn Fn(&mut VoteSettings)| {
        let mut new = pace.get_untracked();
        with(&mut new);
        pace.set(new);
        task.run_latest(api::change_vote_settings(new), move |saved| pace.set(saved));
    };
    // What the slider shows while it moves; saved once it is let go.
    let sliding = RwSignal::new(None::<u32>);
    let speed = move || sliding.get().unwrap_or_else(|| pace.get().per_seat_ms);
    let slide = move |event: leptos::ev::Event| {
        sliding.set(event_target_value(&event).parse().ok());
    };
    let set_speed = move |event: leptos::ev::Event| {
        if let Ok(ms) = event_target_value(&event).parse() {
            change(&|pace| pace.per_seat_ms = ms);
        }
        sliding.set(None);
    };
    view! {
        <section>
            <h3 class="heading">"Votes that you run"</h3>
            <div class="group">
                <label class="setting speed">
                    <span>"Speed of the pointer"</span>
                    <input
                        type="range"
                        min=PACE_MS.start().to_string()
                        max=PACE_MS.end().to_string()
                        step="100"
                        aria-valuetext=move || each_player(speed())
                        prop:value=move || speed().to_string()
                        on:input=slide
                        on:change=set_speed
                    />
                    <output>{move || each_player(speed())}</output>
                </label>
                <label class="setting">
                    <span>"Count down from 3 first"</span>
                    <Check
                        checked=Signal::derive(move || pace.get().countdown)
                        change=move |countdown| change(&|pace| pace.countdown = countdown)
                    />
                </label>
            </div>
            <Trouble task/>
        </section>
    }
}

#[component]
pub fn Rules() -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    if content.is_none() {
        return view! {
            <FilesPanel/>
        }
        .into_any();
    }
    let by = |about: &About| match about.author.as_deref() {
        None | Some("") => about.name.clone(),
        Some(author) => format!("{} by {author}", about.name),
    };
    let listed = |title: &'static str, lines: &[String]| {
        (!lines.is_empty()).then(|| {
            let lines = lines.iter().cloned();
            let lines = lines.map(|line| view! { <li>{line}</li> }).collect_view();
            view! {
                <section>
                    <h3>{title}</h3>
                    <ul>{lines}</ul>
                </section>
            }
        })
    };
    view! {
        <h2>{by(&content.script)}</h2>
        <p>{format!("Played with the rules pack {}.", by(&content.pack))}</p>
        <FilesPanel/>
        {listed("Extra rules", &content.extra_rules)}
        <GamePairs/>
        {listed("Not supported yet", &content.unsupported)}
    }
    .into_any()
}
