//! The tray about voice: where everyone is, going there, and how loud each is.

use leptos::prelude::*;
use lots_types::sessions::command::Command;
use uuid::Uuid;

use super::asks::name;
use super::{Adapter, adapter, may_speak};
use crate::board::art::{Eye, Icon, Small};
use crate::board::desk::{Desk, voting};
use crate::board::dialogs::listed;
use crate::board::seen::Kind;

/// How many people wait for an answer.
pub fn waiting(desk: Desk) -> Memo<usize> {
    desk.voice.part(|talking| talking.you.asks.len())
}

#[component]
pub fn VoicePane() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let night = voice.night();
    view! {
        <div class="voices">
            <super::asks::Received/>
            <Show when=move || night.get() fallback=|| view! { <Places/> }>
                <Night/>
            </Show>
        </div>
    }
}

/// What each person sets for voice in this browser, in the settings.
#[component]
pub fn SoundSettings() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let there = voice.is_there();
    let speaks = may_speak(desk.kind());
    let pictures = move || voice.kept.with(|kept| kept.pictures);
    let turn_pictures = move |event| {
        let on = event_target_checked(&event);
        voice.kept.update(|kept| kept.pictures = on);
        voice.kept.with_untracked(super::kept::Kept::write);
    };
    let numbers = move || voice.kept.with(|kept| kept.numbers);
    let turn_numbers = move |event| {
        let on = event_target_checked(&event);
        voice.kept.update(|kept| kept.numbers = on);
        voice.kept.with_untracked(super::kept::Kept::write);
    };
    view! {
        <Show
            when=move || there.get()
            fallback=|| view! { <p class="note">"This session has no voice."</p> }
        >
            <div class="sound">
            {speaks
                .then(|| {
                    view! {
                        <Show when=move || voice.adapter.get() == Adapter::Ready>
                            <super::devices::Devices/>
                        </Show>
                    }
                })}
            <h2 class="heading">"On the board"</h2>
            <div class="group">
                <label class="setting">
                    <span>"Cameras at the seats"</span>
                    <input type="checkbox" prop:checked=pictures on:change=turn_pictures/>
                </label>
                <label class="setting">
                    <span>{super::numbers::STATISTICS}</span>
                    <input type="checkbox" prop:checked=numbers on:change=turn_numbers/>
                </label>
            </div>
            </div>
        </Show>
    }
}

/// A conversation by day, as a line in the list. The circle isn't one: Backspace
/// goes back there, and so does pressing where this person is.
#[derive(Clone, PartialEq)]
struct Row {
    to: Uuid,
    name: String,
    private: bool,
    people: Vec<String>,
    watched: bool,
    here: bool,
}

#[component]
fn Places() -> impl IntoView {
    let desk: Desk = expect_context();
    let rows = desk.voice.part(|talking| {
        let who = |at: Option<Uuid>| {
            let people = talking.people.iter().filter(|one| one.at == at);
            people.map(|one| one.name.clone()).collect::<Vec<_>>()
        };
        let places = talking.places.iter().map(|place| Row {
            to: place.id,
            name: place.name.clone().unwrap_or_else(|| "Private chat".into()),
            private: place.name.is_none(),
            people: who(Some(place.id)),
            watched: place.watched,
            here: talking.you.at == Some(place.id),
        });
        // Private chats first.
        let mut rows = places.collect::<Vec<_>>();
        rows.sort_by_key(|row| !row.private);
        rows
    });
    let voting = desk.part(voting);
    // Away from the circle, a way back to it, in the corner.
    let away = desk.voice.part(|talking| talking.you.at.is_some());
    let row = move |row: Row| {
        let Row { to, private, .. } = row;
        let now =
            Memo::new(move |_| rows.with(|rows| rows.iter().find(|row| row.to == to).cloned()));
        let watched = move || now.with(|now| now.as_ref().is_some_and(|row| row.watched));
        let here = Memo::new(move |_| now.with(|now| now.as_ref().is_some_and(|row| row.here)));
        let people = move || now.with(|now| now.as_ref().map(|row| listed(&row.people)));
        let asks = move || private && desk.kind() == Kind::Player;
        let text = move || match desk.kind() {
            _ if asks() => "Ask to join",
            Kind::Spectator | Kind::Watcher => "Listen",
            _ if private => "Join",
            _ => "Go there",
        };
        // Said before the name, so that what the button does is in its name, and
        // all that shows is too.
        let doing = move || {
            if here.get() {
                "Back to the circle from ".to_string()
            } else {
                format!("{}: ", text())
            }
        };
        let press = move |_| {
            desk.send(if here.get_untracked() {
                Command::GoTo { to: None }
            } else if asks() {
                Command::AskToJoin { chat: to }
            } else {
                Command::GoTo { to: Some(to) }
            });
        };
        view! {
            <li class:here=move || here.get()>
                <button
                    type="button"
                    class="place"
                    aria-pressed=move || here.get().to_string()
                    disabled=move || !desk.live()
                    on:click=press
                >
                    <span class="unseen">{doing}</span>
                    <strong>{row.name}</strong>
                    <Show when=watched>
                        <span
                            class="watched"
                            role="img"
                            aria-label="Spectators are listening"
                            title="Spectators are listening"
                        >
                            <Eye/>
                        </span>
                    </Show>
                    <small>{people}</small>
                    {move || asks().then(|| view! { <small class="asks">"Ask to join"</small> })}
                </button>
            </li>
        }
    };
    view! {
        <Show when=move || away.get()>
            <button
                type="button"
                class="quiet icon-only back"
                aria-label="Back to the circle"
                title="Back to the circle"
                disabled=move || !desk.live()
                on:click=move |_| desk.send(Command::GoTo { to: None })
            >
                <Small icon=Icon::Back/>
            </button>
        </Show>
        <ul class="places">
            <For
                each=move || rows.get()
                key=|row| (row.to, row.name.clone())
                children=row
            />
        </ul>
        <Show when=move || rows.with(Vec::is_empty)>
            <p class="note">"No rooms yet."</p>
        </Show>
        <Show when=move || voting.get()>
            <p class="note">"A nomination calls everyone back. You may still step out."</p>
        </Show>
    }
}

/// For storytellers by day, in the top corner: everyone back to the circle.
#[component]
pub fn CallBack() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let (there, night) = (voice.is_there(), voice.night());
    let shown = move || desk.runs() && there.get() && !night.get();
    // For a few seconds after, the button says that it was done.
    let called = voice.part(|talking| talking.called_at);
    let fresh = move || {
        called
            .get()
            .is_some_and(|at| desk.link.now.get() - at < CALLED_SHOWN_MS)
    };
    view! {
        <Show when=shown>
            <button
                type="button"
                class="quiet call-back"
                class:called=fresh
                disabled=move || !desk.live()
                on:click=move |_| desk.send(Command::CallBack)
            >
                <Small icon=Icon::Megaphone/>
                <span>{move || if fresh() { "Everyone called back" } else { "Call everyone back" }}</span>
            </button>
        </Show>
    }
}

/// How long the call back shows on its button.
const CALLED_SHOWN_MS: i64 = 5_000;

/// What there is at night. Only storytellers see night chats that they aren't in.
#[component]
fn Night() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let chats = voice.part(|talking| {
        let chats = talking.you.nights.iter().map(|chat| {
            let tellers = chat.tellers.iter().map(|who| name(talking, *who));
            let people: Vec<_> = std::iter::once(name(talking, chat.player))
                .chain(tellers)
                .collect();
            (chat.id, listed(&people), chat.has(talking.you.id))
        });
        chats.collect::<Vec<_>>()
    });
    let asked = voice.part(|talking| talking.you.asked.is_some_and(|one| one.outcome.is_none()));
    let idle = move || chats.with(Vec::is_empty) && !asked.get();
    let unasked = voice.part(|talking| talking.you.asks.is_empty());
    // Players have their button. Everyone else would see nothing.
    let quiet = move || !desk.plays() && chats.with(Vec::is_empty) && unasked.get();
    let note = if desk.runs() {
        "The rooms are closed at night. A player who asks for a storyteller shows here."
    } else {
        "The rooms are closed at night, and open again by day."
    };
    view! {
        <Show when=quiet>
            <p class="note">{note}</p>
        </Show>
        {move || {
            desk.plays()
            .then(|| {
                view! {
                    <Show when=idle>
                        <button
                            type="button"
                            on:click=move |_| desk.send(Command::AskForStoryteller)
                        >
                            "Ask for a storyteller"
                        </button>
                    </Show>
                }
            })
        }}
        {desk
            .runs()
            .then(|| {
                // The same as a private chat by day.
                let row = move |(chat, people, here): (Uuid, String, bool)| {
                    let press = move |_| {
                        desk.send(if here {
                            Command::LeaveNightChat
                        } else {
                            Command::JoinNightChat { chat }
                        });
                    };
                    let doing = if here { "Back to the circle from " } else { "Join: " };
                    view! {
                        <li class:here=here>
                            <button
                                type="button"
                                class="place"
                                aria-pressed=here.to_string()
                                disabled=move || !desk.live()
                                on:click=press
                            >
                                <span class="unseen">{doing}</span>
                                <strong>"Private chat"</strong>
                                <small>{people}</small>
                            </button>
                        </li>
                    }
                };
                view! {
                    <Show when=move || !chats.with(Vec::is_empty)>
                        <ul class="places">
                            <For each=move || chats.get() key=Clone::clone children=row/>
                        </ul>
                    </Show>
                }
            })}
    }
}

/// What can be done about someone's voice, wherever people are listed: spectators
/// follow players, and storytellers mute anyone.
#[component]
pub fn VoiceActions(who: Uuid, plays: bool) -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let there = voice.part(move |talking| {
        talking.you.id != who && talking.people.iter().any(|one| one.id == who)
    });
    let following = voice.part(move |talking| talking.you.following == Some(who));
    let follows = move || plays && !desk.plays() && !desk.runs();
    view! {
        <Show when=move || there.get()>
            {move || {
                follows()
                .then(|| {
                    view! {
                        <button
                            type="button"
                            class="quiet"
                            on:click=move |_| {
                                desk.send(if following.get_untracked() {
                                    Command::StopFollowing
                                } else {
                                    Command::Follow { person: who }
                                });
                            }
                        >
                            {move || if following.get() { "Stop following" } else { "Follow" }}
                        </button>
                    }
                })
            }}
        </Show>
    }
}

/// How loud someone is in this browser, wherever people are listed. Only for
/// others who talk here.
#[component]
pub fn Loudness(who: Uuid, #[prop(into)] name: String) -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let there = voice.part(move |talking| {
        talking.you.id != who && talking.people.iter().any(|one| one.id == who)
    });
    let volume = move || voice.kept.with(|kept| kept.volume(who));
    let turn = move |event| {
        let Ok(level) = event_target_value(&event).parse::<u32>() else {
            return;
        };
        voice.kept.update(|kept| kept.turn(who, level));
        voice.kept.with_untracked(super::kept::Kept::write);
        if voice.adapter.get_untracked() == Adapter::Ready {
            adapter::volume(who, f64::from(level) / 100.0);
        }
    };
    let loudness = format!("How loud {name} is for you");
    view! {
        <Show when=move || there.get()>
            <label class="volume">
                <Small icon=Icon::Sound/>
                <input
                    type="range"
                    min="0"
                    max="100"
                    step="5"
                    aria-label=loudness.clone()
                    prop:value=move || volume().to_string()
                    on:input=turn
                />
            </label>
        </Show>
    }
}
