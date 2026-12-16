//! The game as a whole: its files and its extra rules.

use leptos::prelude::*;
use lots_types::sessions::VoteSettings;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::About;
use lots_types::sessions::game::Phase;

use super::desk::Desk;
use super::fields::{Check, Select};
use super::files::FilesPanel;
use super::pairs::GamePairs;
use crate::api;
use crate::pages::{Task, Trouble};

/// How this storyteller runs votes, in every session.
#[component]
fn Pace() -> impl IntoView {
    let desk: Desk = expect_context();
    let pace = desk.pace;
    let task = Task::new();
    let change = move |with: &dyn Fn(&mut VoteSettings)| {
        let mut new = pace.get_untracked();
        with(&mut new);
        pace.set(new);
        task.run_latest(api::change_vote_settings(new), move |saved| pace.set(saved));
    };
    let speeds = || {
        let speeds = [500, 600, 700, 800, 1000, 1250, 1500, 2000, 3000];
        let name = |ms: u32| format!("{} s for each player", f64::from(ms) / 1000.0);
        speeds.map(|ms| (ms.to_string(), name(ms))).to_vec()
    };
    let set_speed = move |value: String| {
        if let Ok(ms) = value.parse() {
            change(&|pace| pace.per_seat_ms = ms);
        }
    };
    view! {
        <section>
            <h3>"Votes that you run"</h3>
            <div class="pairs">
                <label>
                    <span>"Speed of the pointer"</span>
                    <Select
                        value=Signal::derive(move || pace.get().per_seat_ms.to_string())
                        change=set_speed
                        options=Signal::derive(speeds)
                    />
                </label>
                <label class="check">
                    <Check
                        checked=Signal::derive(move || pace.get().countdown)
                        change=move |countdown| change(&|pace| pace.countdown = countdown)
                    />
                    <span>"Count down from 3 first"</span>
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
    let setting_up = desk.part(|board| board.phase == Phase::Setup);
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
        <Show when=move || setting_up.get()>
            <FilesPanel/>
        </Show>
        {listed("Extra rules", &content.extra_rules)}
        <GamePairs/>
        {listed("Not supported yet", &content.unsupported)}
        <Pace/>
        <Show when=move || !setting_up.get()>
            <details>
                <summary>"Start over, or change the files"</summary>
                <button
                    type="button"
                    class="quiet"
                    on:click=move |_| desk.send(Command::StartAnotherGame)
                >
                    "Start another game with the same files"
                </button>
                <FilesPanel/>
            </details>
        </Show>
    }
    .into_any()
}
