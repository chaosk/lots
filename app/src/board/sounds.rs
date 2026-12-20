//! Short sounds, made here from plain tones: a chime when the timer runs out,
//! and the vote's countdown, its pointer, and each hand it counts.

use std::cell::RefCell;

use leptos::prelude::*;
use leptos::web_sys::{AudioContext, AudioContextState, OscillatorType};

use super::desk::{Desk, open_vote};

thread_local! {
    static CONTEXT: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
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
    let _ = level.set_value_at_time(0.0001, start);
    let _ = level.exponential_ramp_to_value_at_time(loudness, start + 0.008);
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
pub fn chime() {
    for (step, hertz) in [1318.5, 1046.5, 784.0].into_iter().enumerate() {
        let after = step as f64 * 0.22;
        tone(hertz, after, 1.2, 0.22, OscillatorType::Sine);
        tone(hertz * 2.0, after, 0.5, 0.05, OscillatorType::Sine);
    }
}

/// Three, two, one.
fn count() {
    tone(660.0, 0.0, 0.18, 0.2, OscillatorType::Triangle);
}

/// The pointer sets off.
fn go() {
    tone(990.0, 0.0, 0.35, 0.22, OscillatorType::Triangle);
}

/// The pointer moves on to the next seat.
fn tick() {
    tone(1800.0, 0.0, 0.03, 0.12, OscillatorType::Square);
}

/// A hand the pointer has just counted.
fn counted() {
    tone(880.0, 0.0, 0.25, 0.18, OscillatorType::Sine);
    tone(1320.0, 0.07, 0.3, 0.14, OscillatorType::Sine);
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
            counted();
        } else if now.countdown > 0 && now.countdown < before.countdown && now.running {
            count();
        } else if now.countdown == 0 && before.countdown > 0 {
            go();
        } else if now.turn > before.turn && now.running {
            tick();
        }
        Some(now)
    });
    // A fresh countdown is heard from its first number.
    Effect::new(move |before: Option<bool>| {
        let starts = heard
            .get()
            .is_some_and(|now| now.countdown > 0 && now.running);
        if starts && before == Some(false) {
            count();
        }
        starts
    });
}
