//! The countdown. Reaching zero changes nothing.

use leptos::ev;
use leptos::prelude::*;
use leptos::web_sys::Element;
use lots_types::sessions::command::Command;
use lots_types::sessions::game;

use wasm_bindgen::JsCast;

use super::art::{Icon, Small};
use super::desk::Desk;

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
    // Everyone hears it run out. Stopping it is silent.
    Effect::new(move |before: Option<i64>| {
        let now = left.get();
        let running = matches!(timer.get_untracked(), game::Timer::Running { .. });
        if before.is_some_and(|before| before > 0) && now == 0 && running {
            super::sounds::play(super::sounds::Sound::Timer);
        }
        now
    });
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
                <Lengths/>
            </Show>
        </div>
    }
    .into_any()
}

/// How long it can run, in a list that opens from a button.
#[component]
fn Lengths() -> impl IntoView {
    let desk: Desk = expect_context();
    let open = RwSignal::new(false);
    let beside = window_event_listener(ev::pointerdown, move |event| {
        let target = event.target();
        let target = target.and_then(|target| target.dyn_into::<Element>().ok());
        let inside = target.and_then(|target| target.closest(".lengths").ok().flatten());
        if inside.is_none() {
            open.set(false);
        }
    });
    on_cleanup(move || beside.remove());
    let minutes = [1, 2, 3, 4, 5, 6, 8, 15].map(|minutes| (minutes * 60, minutes, "min"));
    let all = [(3, 3, "s")].into_iter().chain(minutes);
    let all = all.collect::<Vec<(u32, u32, &str)>>();
    let length = move |(seconds, count, unit): (u32, u32, &'static str)| {
        let start = move |_| {
            open.set(false);
            desk.send(Command::StartTimer { seconds });
        };
        view! {
            <li>
                <button type="button" on:click=start>
                    {format!("{count} {unit}")}
                </button>
            </li>
        }
    };
    let escaped = move |event: ev::KeyboardEvent| {
        if event.key() == "Escape" && open.get_untracked() {
            event.stop_propagation();
            open.set(false);
        }
    };
    view! {
        <div class="lengths" on:keydown=escaped>
            <button
                type="button"
                class="quiet"
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|open| *open = !*open)
            >
                "Timer"
                <Small icon=Icon::Down/>
            </button>
            <Show when=move || open.get()>
                <ul aria-label="Start a timer">
                    {all.iter().copied().map(length).collect_view()}
                </ul>
            </Show>
        </div>
    }
}
