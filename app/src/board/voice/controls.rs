//! This person's microphone and camera in the bar, and asking others to talk.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::may_speak;
use crate::board::art::{Bubbles, Icon, Small};
use crate::board::desk::Desk;
use crate::board::keys::{self, Action};
use crate::board::seen::Kind;

#[component]
pub fn Controls() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let there = voice.is_there();
    let night = voice.night();
    let on = Memo::new(move |_| voice.is_on());
    let works = Memo::new(move |_| voice.works());
    let private = voice.private;
    let words = move |what: &'static str, on: bool| {
        if !works.get() {
            return "Voice isn't working right now".to_string();
        }
        let does = if on { "off" } else { "on" };
        let whom = if private.get() {
            ", only for your private chat"
        } else {
            ""
        };
        format!("Turn your {what} {does}{whom}")
    };
    // In the dark a camera is only for a private chat.
    let dark = Memo::new(move |_| night.get() && !private.get());
    let deaf = voice.deaf;
    view! {
        <Show when=move || there.get() && may_speak(desk.kind())>
            <button
                type="button"
                class="sends"
                class:on=move || on.get().microphone
                class:private=move || private.get()
                aria-label="Microphone"
                aria-pressed=move || on.get().microphone.to_string()
                aria-keyshortcuts=move || keys::hint(desk, Action::Microphone)
                title=move || {
                    if !voice.kept.with(|kept| kept.use_microphone) {
                        "Your microphone is off in your settings".to_string()
                    } else if !works.get() {
                        words("microphone", false)
                    } else if voice.pushes_to_talk() {
                        "Hold to talk".to_string()
                    } else if deaf.get() {
                        "Turn your microphone on, and hear everyone again".to_string()
                    } else {
                        words("microphone", on.get().microphone)
                    }
                }
                disabled=move || !works.get() || !voice.kept.with(|kept| kept.use_microphone)
                // With push to talk, it is on while held, by pointer or by Enter.
                on:click=move |_| {
                    if !voice.kept.with_untracked(|kept| kept.push_to_talk) {
                        voice.toggle_microphone();
                    }
                }
                on:pointerdown=move |event| {
                    if event.is_primary() && event.button() == 0 {
                        if let Some(button) = event
                            .current_target()
                            .and_then(|target| target.dyn_into::<leptos::web_sys::Element>().ok())
                        {
                            let _ = button.set_pointer_capture(event.pointer_id());
                        }
                        voice.hold_microphone(true);
                    }
                }
                on:pointerup=move |_| voice.hold_microphone(false)
                on:pointercancel=move |_| voice.hold_microphone(false)
                on:lostpointercapture=move |_| voice.hold_microphone(false)
                on:keydown=move |event| {
                    if event.key() == "Enter" && voice.kept.with_untracked(|kept| kept.push_to_talk) {
                        event.prevent_default();
                        if !event.repeat() {
                            voice.hold_microphone(true);
                        }
                    }
                }
                on:keyup=move |event| {
                    if event.key() == "Enter" {
                        voice.hold_microphone(false);
                    }
                }
                on:blur=move |_| voice.hold_microphone(false)
            >
                {move || {
                    let icon = if on.get().microphone { Icon::Microphone } else { Icon::NoMicrophone };
                    view! { <Small icon/> }
                }}
                {move || {
                    keys::hint(desk, Action::Microphone)
                        .map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })
                }}
            </button>
            <button
                type="button"
                class="sends"
                class:on=move || on.get().camera && !dark.get()
                class:private=move || private.get()
                aria-label="Camera"
                aria-pressed=move || on.get().camera.to_string()
                aria-keyshortcuts=move || keys::hint(desk, Action::Camera)
                title=move || {
                    if !voice.kept.with(|kept| kept.use_camera) {
                        "Your camera is off in your settings".to_string()
                    } else if !voice.kept.with(|kept| kept.pictures) {
                        "Cameras at the seats are off in your settings".to_string()
                    } else if dark.get() {
                        "At night, nobody sees any camera in the circle".to_string()
                    } else {
                        words("camera", on.get().camera)
                    }
                }
                disabled=move || {
                    !works.get() || dark.get()
                        || !voice.kept.with(|kept| kept.pictures && kept.use_camera)
                }
                on:click=move |_| voice.toggle_camera()
            >
                {move || {
                    let icon = if on.get().camera { Icon::Camera } else { Icon::NoCamera };
                    view! { <Small icon/> }
                }}
                {move || {
                    keys::hint(desk, Action::Camera)
                        .map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })
                }}
            </button>
        </Show>
        <Show when=move || there.get()>
            <button
                type="button"
                class="sends deafen"
                class:deaf=move || deaf.get()
                aria-label="Deafen"
                aria-pressed=move || deaf.get().to_string()
                aria-keyshortcuts=move || keys::hint(desk, Action::Deafen)
                title=move || {
                    if deaf.get() {
                        "Hear everyone again"
                    } else {
                        "Hear nobody, and mute yourself"
                    }
                }
                on:click=move |_| voice.toggle_deaf()
            >
                {move || {
                    let icon = if deaf.get() { Icon::NoSound } else { Icon::Sound };
                    view! { <Small icon/> }
                }}
                {move || {
                    keys::hint(desk, Action::Deafen)
                        .map(|key| view! { <kbd aria-hidden="true">{key}</kbd> })
                }}
            </button>
        </Show>
    }
}

/// How to ask someone to talk in private, or why that isn't possible now.
fn asking(desk: Desk, who: Uuid, plays: bool) -> Result<Command, &'static str> {
    let voice = desk.voice;
    if !voice.works() {
        return Err("Voice isn't working right now");
    }
    if talks_with(desk, who) {
        return Err("You're already talking with them");
    }
    if voice.night().get() {
        return match (desk.kind(), plays) {
            (Kind::Storyteller, _) => Ok(Command::AskToChat { person: who }),
            (Kind::Player, false) => Ok(Command::AskForStoryteller),
            _ => Err("At night, players talk only with storytellers"),
        };
    }
    Ok(Command::InviteToChat { person: who })
}

/// Whether this person is in a chat with them already, at night or by day
/// outside the circle.
fn talks_with(desk: Desk, who: Uuid) -> bool {
    desk.voice.link.seen.with(|seen| {
        let talking = seen.as_ref().and_then(|seen| seen.board.talking.as_ref());
        let Some(talking) = talking else {
            return false;
        };
        let me = talking.you.id;
        let mut nights = talking.you.nights.iter();
        let at_night = nights.any(|chat| chat.has(me) && chat.has(who));
        let at = talking.you.at;
        let mut people = talking.people.iter();
        let by_day = at.is_some() && people.any(|one| one.id == who && one.at == at);
        at_night || by_day
    })
}

/// The speech bubbles over someone's token, after Enter.
#[component]
pub fn Invite(
    #[prop(into)] who: Signal<Option<Uuid>>,
    /// Whether they are a player.
    plays: bool,
    name: String,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let there = desk.voice.is_there();
    let how = Memo::new(move |_| who.get().map(|who| asking(desk, who, plays)));
    let press = move |_| {
        if let Some(Ok(command)) = how.get_untracked() {
            desk.talking.set(false);
            desk.send(command);
        }
    };
    view! {
        <Show when=move || there.get() && who.get().is_some()>
            <button
                type="button"
                aria-disabled=move || (!matches!(how.get(), Some(Ok(_)))).to_string()
                aria-label=format!("Voice chat with {name}")
                title=move || match how.get() {
                    Some(Err(why)) => why,
                    _ => "Voice chat",
                }
                on:click=press
            >
                <Bubbles/>
            </button>
        </Show>
    }
}

/// The same in a seat's details, and beside someone's name.
/// Whether this person can ask whoever sits there to talk in private.
pub fn may_ask(desk: Desk, seat: Uuid) -> bool {
    let who = desk.link.seen.with(|seen| {
        let talking = seen.as_ref()?.board.talking.as_ref()?;
        let sitter = talking.people.iter().find(|one| one.seat == Some(seat))?;
        (sitter.id != talking.you.id).then_some(sitter.id)
    });
    who.is_some_and(|who| may_speak(desk.kind()) && asking(desk, who, true).is_ok())
}

#[component]
pub fn InviteFrom(#[prop(into)] who: Signal<Option<Uuid>>, plays: bool) -> impl IntoView {
    let desk: Desk = expect_context();
    let me = desk.voice.part(|talking| Some(talking.you.id));
    let command = Memo::new(move |_| {
        let who = who.get().filter(|who| Some(*who) != me.get())?;
        if !may_speak(desk.kind()) {
            return None;
        }
        asking(desk, who, plays).ok()
    });
    let press = move |_| {
        if let Some(command) = command.get_untracked() {
            desk.chosen.set(None);
            desk.send(command);
        }
    };
    view! {
        <Show when=move || command.get().is_some()>
            <button type="button" class="quiet one-line" on:click=press>
                "Ask to talk in private"
            </button>
        </Show>
    }
}
