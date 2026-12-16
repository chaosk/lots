//! The countdown. Reaching zero changes nothing.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::game;

use super::desk::Desk;
use super::fields::Choose;

#[component]
pub fn Timer() -> impl IntoView {
    let desk: Desk = expect_context();
    let timer = desk.part(|board| board.timer);
    let stopped = Memo::new(move |_| timer.get() == game::Timer::Stopped);
    let paused = Memo::new(move |_| matches!(timer.get(), game::Timer::Paused { .. }));
    let left = Memo::new(move |_| {
        let left = match timer.get() {
            game::Timer::Stopped => 0,
            game::Timer::Paused { left_ms } => left_ms,
            game::Timer::Running { ends_at } => ends_at - desk.link.now.get(),
        };
        (left + 999).div_euclid(1000).max(0)
    });
    let start = move |seconds: String| {
        if let Ok(seconds) = seconds.parse() {
            desk.send(Command::StartTimer { seconds });
        }
    };
    let lengths = || {
        let minutes = [1, 2, 3, 4, 5, 6, 8, 15].map(|minutes| (minutes * 60, minutes, "min"));
        let all = [(3, 3, "s")].into_iter().chain(minutes);
        all.map(|(seconds, count, unit)| (seconds.to_string(), format!("{count} {unit}")))
            .collect::<Vec<_>>()
    };
    // Everyone sees it, and only storytellers change it.
    let time = move || {
        view! {
            <span class="left" class:over=move || left.get() == 0 role="timer">
                {move || format!("{}:{:02}", left.get() / 60, left.get() % 60)}
            </span>
        }
    };
    if !desk.runs() {
        return view! {
            <Show when=move || !stopped.get()>
                <div class="timer" role="group" aria-label="Timer">{time()}</div>
            </Show>
        }
        .into_any();
    }
    view! {
        <div class="timer" role="group" aria-label="Timer">
            <Show
                when=move || stopped.get()
                fallback=move || {
                    view! {
                        {time()}
                        <button
                            type="button"
                            class="quiet"
                            on:click=move |_| {
                                desk.send(
                                    if paused.get_untracked() {
                                        Command::ResumeTimer
                                    } else {
                                        Command::PauseTimer
                                    },
                                )
                            }
                        >
                            {move || if paused.get() { "Resume" } else { "Pause" }}
                        </button>
                        <button
                            type="button"
                            class="quiet"
                            on:click=move |_| desk.send(Command::ExtendTimer { seconds: 60 })
                        >
                            "+1 min"
                        </button>
                        <button
                            type="button"
                            class="quiet"
                            on:click=move |_| desk.send(Command::StopTimer)
                        >
                            "Stop"
                        </button>
                    }
                }
            >
                <Choose
                    prompt="Timer"
                    label="Start a timer"
                    options=Signal::derive(lengths)
                    choose=start
                />
            </Show>
        </div>
    }
    .into_any()
}
