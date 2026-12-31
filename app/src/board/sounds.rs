//! Short sounds, made here from plain tones: a chime when the timer runs out,
//! the vote's countdown, its pointer, and each hand it counts, a call back to the
//! circle, and going into a chat and out again.

use std::cell::RefCell;
use std::collections::BTreeMap;

use leptos::prelude::*;
use leptos::web_sys::{AudioContext, AudioContextState, OscillatorType};
use serde::{Deserialize, Serialize};

use super::desk::{Desk, open_vote};

thread_local! {
    static CONTEXT: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
    static VOLUMES: RefCell<Option<Volumes>> = const { RefCell::new(None) };
}

/// Where this browser keeps how loud each sound is.
const STORED: &str = "lots-sounds";

/// Each sound there is, for its own volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Timer,
    Countdown,
    Start,
    Tick,
    Hand,
    Asked,
    Enter,
    Leave,
    CalledBack,
}

impl Sound {
    pub const ALL: [Self; 9] = [
        Self::Enter,
        Self::Leave,
        Self::Asked,
        Self::CalledBack,
        Self::Countdown,
        Self::Start,
        Self::Tick,
        Self::Hand,
        Self::Timer,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Enter => "Joining a chat",
            Self::Leave => "Leaving a chat",
            Self::Asked => "Asked to talk",
            Self::CalledBack => "Everyone called back",
            Self::Countdown => "Vote countdown",
            Self::Start => "Vote pointer sets off",
            Self::Tick => "Vote pointer moves on",
            Self::Hand => "A hand counted",
            Self::Timer => "Timer runs out",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Leave => "leave",
            Self::Asked => "asked",
            Self::CalledBack => "called-back",
            Self::Countdown => "countdown",
            Self::Start => "start",
            Self::Tick => "tick",
            Self::Hand => "hand",
            Self::Timer => "timer",
        }
    }
}

/// How loud the sounds are in this browser, in percent: all of them, and each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Volumes {
    pub all: u32,
    each: BTreeMap<String, u32>,
}

impl Default for Volumes {
    fn default() -> Self {
        Self {
            all: 100,
            each: BTreeMap::new(),
        }
    }
}

impl Volumes {
    pub fn of(&self, effect: Sound) -> u32 {
        self.each.get(effect.id()).copied().unwrap_or(100).min(100)
    }

    pub fn set(&mut self, effect: Sound, percent: u32) {
        self.each.insert(effect.id().into(), percent.min(100));
    }

    /// What is kept here.
    pub fn read() -> Self {
        VOLUMES.with_borrow_mut(|volumes| {
            volumes
                .get_or_insert_with(|| {
                    let storage = window().local_storage().ok().flatten();
                    let stored =
                        storage.and_then(|storage| storage.get_item(STORED).ok().flatten());
                    stored
                        .and_then(|stored| serde_json::from_str(&stored).ok())
                        .unwrap_or_default()
                })
                .clone()
        })
    }

    /// Keeps these here, from the next sound on.
    pub fn write(self) {
        let storage = window().local_storage().ok().flatten();
        if let (Some(storage), Ok(text)) = (storage, serde_json::to_string(&self)) {
            let _ = storage.set_item(STORED, &text);
        }
        VOLUMES.set(Some(self));
    }
}

/// How loud a sound is to be, from nothing to as made.
fn level(effect: Sound) -> f32 {
    let volumes = Volumes::read();
    (volumes.all.min(100) * volumes.of(effect)) as f32 / 10_000.0
}

/// Plays a sound, as loud as this browser has it.
pub fn play(effect: Sound) {
    let level = level(effect);
    if level <= 0.0 {
        return;
    }
    match effect {
        Sound::Timer => chime(level),
        Sound::Countdown => count(level),
        Sound::Start => go(level),
        Sound::Tick => tick(level),
        Sound::Hand => counted(level),
        Sound::Asked => asked(level),
        Sound::Enter => entered(level),
        Sound::Leave => left(level),
        Sound::CalledBack => called_back(level),
    }
}

/// The page's one audio context. Browsers let it play once the page has been
/// pressed, which anyone running or joining a game has done. A browser driven
/// by tests stays silent, so a test run doesn't beep at whoever started it.
fn context() -> Option<AudioContext> {
    let driven = js_sys::Reflect::get(&window().navigator(), &"webdriver".into());
    if driven.is_ok_and(|driven| driven.is_truthy()) {
        return None;
    }
    CONTEXT.with_borrow_mut(|context| {
        if context.is_none() {
            *context = AudioContext::new().ok();
        }
        let context = context.as_ref()?;
        if context.state() == AudioContextState::Suspended {
            let _ = context.resume();
        }
        Some(context.clone())
    })
}

/// One tone that fades out, `after` seconds from now.
fn tone(hertz: f32, after: f64, seconds: f64, loudness: f32, kind: OscillatorType) {
    shaped(hertz, after, seconds, loudness, kind, Rise::Quick);
}

/// How a tone gets to its loudness.
#[derive(Clone, Copy)]
enum Rise {
    /// In 8 ms, as a bell is struck.
    Quick,
    /// Evenly, in 20 ms.
    Soft,
}

fn shaped(hertz: f32, after: f64, seconds: f64, loudness: f32, kind: OscillatorType, rise: Rise) {
    let Some(context) = context() else {
        return;
    };
    let (Ok(oscillator), Ok(gain)) = (context.create_oscillator(), context.create_gain()) else {
        return;
    };
    let start = context.current_time() + after;
    oscillator.set_type(kind);
    oscillator.frequency().set_value(hertz);
    let level = gain.gain();
    match rise {
        Rise::Quick => {
            let _ = level.set_value_at_time(0.0001, start);
            let _ = level.exponential_ramp_to_value_at_time(loudness, start + 0.008);
        }
        Rise::Soft => {
            let _ = level.set_value_at_time(0.0, start);
            let _ = level.linear_ramp_to_value_at_time(loudness, start + 0.02);
        }
    }
    let _ = level.exponential_ramp_to_value_at_time(0.0001, start + seconds);
    let wired = oscillator
        .connect_with_audio_node(&gain)
        .and_then(|_| gain.connect_with_audio_node(&context.destination()));
    if wired.is_ok() {
        let _ = oscillator.start_with_when(start);
        let _ = oscillator.stop_with_when(start + seconds + 0.05);
    }
}

/// The timer has run out: three falling bell tones.
fn chime(level: f32) {
    for (step, hertz) in [1318.5, 1046.5, 784.0].into_iter().enumerate() {
        let after = step as f64 * 0.22;
        tone(hertz, after, 1.2, 0.22 * level, OscillatorType::Sine);
        tone(hertz * 2.0, after, 0.5, 0.05 * level, OscillatorType::Sine);
    }
}

/// Three, two, one.
fn count(level: f32) {
    tone(660.0, 0.0, 0.18, 0.2 * level, OscillatorType::Triangle);
}

/// The pointer sets off.
fn go(level: f32) {
    tone(990.0, 0.0, 0.35, 0.22 * level, OscillatorType::Triangle);
}

/// The pointer moves on to the next seat.
fn tick(level: f32) {
    tone(1800.0, 0.0, 0.03, 0.12 * level, OscillatorType::Square);
}

/// A hand the pointer has just counted.
fn counted(level: f32) {
    tone(880.0, 0.0, 0.25, 0.18 * level, OscillatorType::Sine);
    tone(1320.0, 0.07, 0.3, 0.14 * level, OscillatorType::Sine);
}

/// Someone asks to talk: two soft notes, the second higher, twice.
fn asked(level: f32) {
    for after in [0.0, 0.5] {
        tone(587.3, after, 0.3, 0.16 * level, OscillatorType::Sine);
        tone(880.0, after + 0.12, 0.4, 0.16 * level, OscillatorType::Sine);
    }
}

/// Into a chat: up a fifth.
fn entered(level: f32) {
    tone(523.3, 0.0, 0.25, 0.15 * level, OscillatorType::Sine);
    tone(784.0, 0.1, 0.35, 0.15 * level, OscillatorType::Sine);
}

/// The storyteller calls everyone back to the circle: two soft notes, falling.
fn called_back(level: f32) {
    for (after, hertz) in [(0.0, 523.25), (0.35, 392.0)] {
        shaped(
            hertz,
            after,
            1.2,
            0.35 * level,
            OscillatorType::Triangle,
            Rise::Soft,
        );
    }
}

/// Out of one: down again.
fn left(level: f32) {
    tone(784.0, 0.0, 0.25, 0.13 * level, OscillatorType::Sine);
    tone(523.3, 0.1, 0.35, 0.13 * level, OscillatorType::Sine);
}

/// How loud each sound is, in the settings. Letting go of a slider plays it.
#[component]
pub fn EffectSettings() -> impl IntoView {
    let volumes = RwSignal::new(Volumes::read());
    let keep = move |how: &dyn Fn(&mut Volumes)| {
        volumes.update(|volumes| how(volumes));
        volumes.with_untracked(|volumes| volumes.clone().write());
    };
    let slider = move |name: &'static str, now: Signal<u32>, set: Callback<u32>, heard: Sound| {
        let percent = move || format!("{}%", now.get());
        view! {
            <label class="setting speed">
                <span>{name}</span>
                <input
                    type="range"
                    min="0"
                    max="100"
                    step="5"
                    aria-valuetext=percent
                    prop:value=move || now.get().to_string()
                    on:input=move |event| {
                        if let Ok(chosen) = event_target_value(&event).parse::<u32>() {
                            set.run(chosen);
                        }
                    }
                    on:change=move |_| play(heard)
                />
                <output>{percent}</output>
            </label>
        }
    };
    let all = slider(
        "All sounds",
        Signal::derive(move || volumes.with(|volumes| volumes.all)),
        Callback::new(move |chosen: u32| keep(&|volumes| volumes.all = chosen.min(100))),
        Sound::Enter,
    );
    let each = Sound::ALL.map(|effect| {
        slider(
            effect.name(),
            Signal::derive(move || volumes.with(|volumes| volumes.of(effect))),
            Callback::new(move |chosen: u32| keep(&|volumes| volumes.set(effect, chosen))),
            effect,
        )
    });
    view! {
        <h3 class="heading">"Sound effects"</h3>
        <div class="group">{all}</div>
        <div class="group">{each.into_iter().collect_view()}</div>
        <p class="note">"Letting go of a slider plays its sound. These stay with this browser."</p>
    }
}

/// Where the open vote is, as far as anyone hears it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Heard {
    turn: usize,
    countdown: i64,
    counted: usize,
    running: bool,
}

/// Plays the vote for everyone who sees it, for as long as the board is there.
pub fn follow_votes(desk: Desk) {
    // Browsers only let a page play once it has been pressed, and the timer runs
    // out for players who may have pressed nothing since: any press readies it.
    let pressed = window_event_listener(leptos::ev::pointerdown, |_| drop(context()));
    let typed = window_event_listener(leptos::ev::keydown, |_| drop(context()));
    on_cleanup(move || {
        pressed.remove();
        typed.remove();
    });
    let heard = Memo::new(move |_| {
        let pointing = desk.pointing.get()?;
        let board = desk.board();
        let vote = open_vote(&board)?;
        let pointer = vote.pointer.as_ref()?;
        let voters = vote.voters.iter();
        // A secret vote's hands are heard only by those who see them all.
        let heard = !vote.secret || desk.sees_all();
        let counted = voters
            .filter(|seat| heard && pointer.is_locked(**seat))
            .count();
        Some(Heard {
            turn: pointing.turn,
            countdown: pointing.countdown,
            counted,
            running: !pointing.paused && !pointing.done,
        })
    });
    Effect::new(move |before: Option<Option<Heard>>| {
        let now = heard.get();
        let (Some(before), Some(now)) = (before.flatten(), now) else {
            // A vote that was running when the page opened starts out quiet.
            return now;
        };
        if now.counted > before.counted {
            play(Sound::Hand);
        } else if now.countdown > 0 && now.countdown < before.countdown && now.running {
            play(Sound::Countdown);
        } else if now.countdown == 0 && before.countdown > 0 {
            play(Sound::Start);
        } else if now.turn > before.turn && now.running {
            play(Sound::Tick);
        }
        Some(now)
    });
    // A fresh countdown is heard from its first number.
    Effect::new(move |before: Option<bool>| {
        let starts = heard
            .get()
            .is_some_and(|now| now.countdown > 0 && now.running);
        if starts && before == Some(false) {
            play(Sound::Countdown);
        }
        starts
    });
}
