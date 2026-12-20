//! What someone should answer or know about sound, beside the other notices.

use leptos::prelude::*;
use leptos::task::spawn_local;
use lots_types::sessions::VoiceState;
use lots_types::sessions::command::Command;
use lots_types::sessions::talk::{Outcome, Request, Wants};
use lots_types::sessions::view::Talking;
use uuid::Uuid;

use super::{Adapter, Note, Refusal, Voice, adapter};
use crate::board::art::{Icon, Small};
use crate::board::desk::Desk;
use crate::board::dialogs::listed;
use crate::board::seen::Kind;
use crate::board::sounds;

/// Someone's name, or what stands for it once they have left.
pub fn name(talking: &Talking, who: Uuid) -> String {
    let mut people = talking.people.iter();
    let name = people.find(|one| one.id == who).map(|one| one.name.clone());
    name.filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Someone".into())
}

/// Who else is in a night chat, for one of them.
pub fn company(talking: &Talking) -> Option<Vec<String>> {
    let you = &talking.you;
    let chat = you.nights.iter().find(|chat| chat.has(you.id))?;
    let everyone = chat.tellers.iter().chain([&chat.player]);
    let others = everyone.filter(|who| **who != you.id);
    Some(others.map(|who| name(talking, *who)).collect())
}

#[component]
pub fn Asks() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    // Requests are answered in the voice tray, which opens when one arrives.
    let count = voice.part(|talking| talking.you.asks.len());
    Effect::new(move |before: Option<usize>| {
        let now = count.get();
        if before.is_some_and(|before| now > before) {
            desk.sheets.voices.set(true);
            sounds::play(sounds::Sound::Asked);
        }
        now
    });
    // Going into a chat away from the circle, and back, is heard.
    let at = voice.part(|talking| talking.you.at);
    Effect::new(move |before: Option<Option<Uuid>>| {
        let now = at.get();
        match before {
            Some(before) if before != now && now.is_some() => {
                sounds::play(sounds::Sound::Enter);
            }
            Some(Some(_)) if now.is_none() => sounds::play(sounds::Sound::Leave),
            _ => {}
        }
        now
    });
    view! {
        <HeldBack voice/>
        <Private/>
        <Own/>
        <Notes voice/>
    }
}

/// Browsers make no sound before the page was used.
#[component]
fn HeldBack(voice: Voice) -> impl IntoView {
    let press = move |_| {
        spawn_local(async {
            let _ = adapter::allow_sound().await;
        });
    };
    view! {
        <Show when=move || voice.held_back.get() && voice.works()>
            <div class="ask" role="status">
                <p>"Your browser is holding back the sound."</p>
                <button type="button" class="large" on:click=press>
                    "Hear the others"
                </button>
            </div>
        </Show>
    }
}

/// Reminds them who hears them, for as long as it lasts.
#[component]
fn Private() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let with = voice.part(company);
    let joined = voice.aside.joined;
    view! {
        <Show when=move || with.get().is_some()>
            <div class="ask private" role="status">
                <p>
                    {move || {
                        let names = listed(&with.get().unwrap_or_default());
                        if joined.with(Option::is_some) {
                            format!("You're talking with {names} in private.")
                        } else {
                            format!("Connecting you with {names}…")
                        }
                    }}
                </p>
                <button type="button" on:click=move |_| desk.send(Command::LeaveNightChat)>
                    "Back to the circle"
                </button>
            </div>
        </Show>
    }
}

fn asks_for(talking: &Talking, request: &Request, kind: Kind) -> (String, &'static str) {
    let who = name(talking, request.from);
    match request.wants {
        Wants::Company { chat: None, .. } => (format!("{who} sent you a chat request."), "Talk"),
        Wants::Company { chat: Some(_), .. } => {
            (format!("{who} invites you to their private chat."), "Join")
        }
        Wants::In { .. } => (
            format!("{who} would like to join your private chat."),
            "Let them in",
        ),
        Wants::Storyteller => (format!("{who} sent you a chat request."), "Talk"),
        Wants::Player { to } if kind == Kind::Storyteller && to == talking.you.id => {
            (format!("{who} sent you a chat request."), "Talk")
        }
        Wants::Player { to } if kind == Kind::Storyteller => {
            // Another storyteller asked. This one sees it too.
            let to = name(talking, to);
            (format!("{who} is asking {to} to talk."), "Talk")
        }
        Wants::Player { .. } => (format!("{who} sent you a chat request."), "Talk"),
    }
}

/// Requests from others, at the top of the voice tray, the oldest first. Each
/// stays until it is answered or goes by itself.
#[component]
pub fn Received() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let asks = voice.part(move |talking| {
        let mut asks: Vec<&Request> = talking.you.asks.iter().collect();
        // All last equally long, so the one that goes first came first.
        asks.sort_by_key(|one| one.until);
        let asks = asks.into_iter();
        let asks = asks.map(|one| (one.id, asks_for(talking, one, desk.kind())));
        asks.collect::<Vec<_>>()
    });
    view! {
        <Show when=move || asks.with(|asks| !asks.is_empty())>
            <ul class="requests" aria-label="Chat requests">
                <For each=move || asks.get() key=Clone::clone let((request, (text, yes)))>
                    {
                        let answer = move |yes| desk.send(Command::AnswerRequest { request, yes });
                        view! {
                            <li>
                                <p>{text}</p>
                                <div class="actions">
                                    <button type="button" on:click=move |_| answer(true)>
                                        {yes}
                                    </button>
                                    <button type="button" class="quiet" on:click=move |_| answer(false)>
                                        "Not now"
                                    </button>
                                </div>
                            </li>
                        }
                    }
                </For>
            </ul>
        </Show>
    }
}

/// Their own request, and what became of it.
#[component]
fn Own() -> impl IntoView {
    let desk: Desk = expect_context();
    let asked = desk.voice.part(|talking| {
        let asked = talking.you.asked?;
        let whom = match asked.wants {
            Wants::Company { to, .. } | Wants::Player { to } => name(talking, to),
            Wants::In { .. } => "them".into(),
            Wants::Storyteller => "a storyteller".into(),
        };
        Some((asked, whom))
    });
    let text = move || {
        let (asked, whom) = asked.get()?;
        Some(match asked.outcome {
            None => format!("Waiting for {whom} to answer."),
            Some(Outcome::NoAnswer) => "Nobody answered.".into(),
            Some(Outcome::Declined) => "They can't talk right now.".into(),
            Some(Outcome::Ended) => "Something else came up.".into(),
        })
    };
    let waits = move || asked.get().filter(|(asked, _)| asked.outcome.is_none());
    let withdraw = move |_| {
        if let Some((asked, _)) = asked.get_untracked() {
            desk.send(Command::WithdrawRequest { request: asked.id });
        }
    };
    view! {
        <Show when=move || asked.get().is_some()>
            <div class="ask" role="status">
                <p>{text}</p>
                <Show when=move || waits().is_some()>
                    <button type="button" class="quiet" on:click=withdraw>
                        "Cancel"
                    </button>
                </Show>
            </div>
        </Show>
    }
}

/// Why a microphone or camera didn't open, and what to do about it.
pub fn explain(camera: bool, refusal: Refusal) -> String {
    let name = crate::site_name();
    let said = match (camera, refusal) {
        (false, Refusal::Denied) => {
            return format!(
                "Your browser doesn't let {name} use the microphone. Allow it beside the address, then try again."
            );
        }
        (true, Refusal::Denied) => {
            return format!(
                "Your browser doesn't let {name} use the camera. Allow it beside the address, then try again."
            );
        }
        (false, Refusal::NotFound) => "No microphone was found.",
        (true, Refusal::NotFound) => "No camera was found.",
        (false, Refusal::Busy) => "Something else is using the microphone.",
        (true, Refusal::Busy) => "Something else is using the camera.",
        (false, Refusal::Impossible) => "This browser can't use a microphone here.",
        (true, Refusal::Impossible) => "This browser can't use a camera here.",
    };
    said.into()
}

/// What has just happened, or what is wrong.
#[component]
fn Notes(voice: Voice) -> impl IntoView {
    let desk: Desk = expect_context();
    let there = voice.is_there();
    let note = move || {
        voice.note.get().map(|note| match note {
            Note::BackInTheCircle(false) => "You're back in the circle, with your microphone off.",
            Note::BackInTheCircle(true) => "You're back in the circle, with your microphone on.",
            Note::MicrophoneGone => "Your microphone was disconnected.",
            Note::CameraGone => "Your camera was disconnected.",
            Note::NotSent => "Your sound or picture didn't get through. Turn it off and on again.",
            Note::NoLongerFollowing => "You're no longer following anyone.",
            Note::CalledBack => "The storyteller calls everyone back.",
        })
    };
    let called = move || voice.note.get() == Some(Note::CalledBack);
    let away = voice.part(|talking| talking.you.at.is_some());
    // It is in the window for checking them already, while that is open.
    let refused = move || {
        let refusal = voice
            .refusal
            .get()
            .filter(|_| voice.checking.get().is_none());
        refusal.map(|(camera, refusal)| explain(camera, refusal))
    };
    let state = move || {
        if !there.get() {
            return None;
        }
        match (voice.adapter.get(), voice.state.get()) {
            (Adapter::Failed, _) => Some("Voice couldn't be loaded. Load the page again to try."),
            (_, Some(VoiceState::Missing)) => {
                Some("Voice isn't working right now. Everything else is.")
            }
            (Adapter::Ready, Some(VoiceState::Working)) if voice.shaky.get() => {
                Some("The sound is having trouble getting through.")
            }
            _ => None,
        }
    };
    let elsewhere = move || there.get() && voice.state.get() == Some(VoiceState::Elsewhere);
    let go_back = move |_| {
        voice.note.set(None);
        desk.send(Command::GoTo { to: None });
    };
    view! {
        <Show when=elsewhere>
            <div class="ask" role="status">
                <p>"You have the sound on another page."</p>
                <button type="button" on:click=move |_| voice.take_over()>
                    "Use it here"
                </button>
            </div>
        </Show>
        <p class="notice" role="status">{state}</p>
        <p class="notice trouble" role="alert">{refused}</p>
        <Show when=move || note().is_some()>
            <div class="ask" class:called-back=called role="status">
                <Show when=called>
                    <Small icon=Icon::Megaphone/>
                </Show>
                <p>{note}</p>
                <Show when=move || called() && away.get()>
                    <button type="button" on:click=go_back>
                        "Go back"
                    </button>
                </Show>
            </div>
        </Show>
    }
}
