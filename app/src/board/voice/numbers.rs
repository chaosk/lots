//! Connection statistics for sound and pictures, for whoever turns them on in the
//! settings: how loud each person is, what their sound and pictures cost, and what this
//! browser sends and receives. Admins also see the voice server's traffic. Players
//! don't, as it would tell them when others talk somewhere else, such as at night.

use std::time::Duration;

use leptos::prelude::*;
use uuid::Uuid;

use super::adapter;
use super::{Adapter, Line, Voice, part};
use crate::Person;
use crate::board::art::{Icon, Small};
use crate::board::desk::Desk;

/// How often admins ask the server, while the numbers are shown.
const SERVER_EVERY: Duration = Duration::from_secs(2);

/// Bits per second, short.
fn bits(bits: Option<f64>) -> String {
    match bits {
        None => "–".into(),
        Some(bits) if bits >= 1e6 => format!("{:.1} Mb/s", bits / 1e6),
        Some(bits) => format!("{:.0} kb/s", bits / 1e3),
    }
}

/// What is sent, and in what: "48 kb/s opus".
fn stream(bits_per_second: Option<f64>, codec: Option<&String>) -> String {
    let bits = bits(bits_per_second);
    codec.map_or(bits.clone(), |codec| format!("{bits} {codec}"))
}

/// How large the pictures are, and how many a second.
fn picture(numbers: &adapter::Numbers) -> String {
    match (numbers.width, numbers.height) {
        (Some(width), Some(height)) => {
            let fps = numbers
                .fps
                .map(|fps| {
                    if fps < 0.5 {
                        " paused".into()
                    } else {
                        format!(" {fps:.0} fps")
                    }
                })
                .unwrap_or_default();
            format!("{width}×{height}{fps}")
        }
        _ => "–".into(),
    }
}

fn millis(millis: Option<f64>) -> String {
    millis.map_or_else(|| "–".into(), |millis| format!("{millis:.0} ms"))
}

fn decibels(decibels: Option<f64>) -> String {
    match decibels {
        None => "–".into(),
        Some(decibels) if decibels <= -100.0 => "silent".into(),
        Some(decibels) => format!("{decibels:.0} dB"),
    }
}

/// What the panel and its switch are called.
pub const STATISTICS: &str = "Connection statistics";

#[component]
pub fn Numbers() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let there = voice.is_there();
    let wanted = Memo::new(move |_| there.get() && voice.kept.with(|kept| kept.numbers));
    Effect::new(move |_| {
        if voice.adapter.get() == Adapter::Ready {
            adapter::numbers(wanted.get());
        }
    });
    on_cleanup(move || {
        if voice.adapter.try_get_untracked() == Some(Adapter::Ready) {
            adapter::numbers(false);
        }
    });
    let close = move |_| {
        voice.kept.update(|kept| kept.numbers = false);
        voice.kept.with_untracked(super::kept::Kept::write);
    };
    view! {
        <Show when=move || wanted.get()>
            <aside class="numbers" aria-label=STATISTICS>
                <button
                    type="button"
                    class="quiet close"
                    aria-label="Close the connection statistics"
                    title="Close"
                    on:click=close
                >
                    <Small icon=Icon::Remove/>
                </button>
                <Conversation voice line=voice.here title="Here"/>
                <Conversation voice line=voice.aside title="Private chat"/>
                <p>
                    <strong>{format!("{} server", crate::site_name())}</strong>
                    {move || {
                        let trip = voice.link.round_trip.get().map(|trip| trip as f64);
                        format!(" round trip {}", millis(trip))
                    }}
                </p>
                <Server/>
            </aside>
        </Show>
    }
}

#[component]
fn Conversation(voice: Voice, line: Line, title: &'static str) -> impl IntoView {
    let names = part(voice.link, |talking| {
        let people = talking.people.iter();
        people
            .map(|one| (one.id, one.name.clone()))
            .collect::<Vec<_>>()
    });
    let name = move |who: Uuid| {
        names.with(|names| {
            let mut names = names.iter();
            let found = names.find(|(one, _)| *one == who);
            found.map_or_else(|| "Someone".into(), |(_, name)| name.clone())
        })
    };
    let rows = move || {
        line.counted.with(|counted| {
            let people = counted.iter().flat_map(|counts| counts.people.iter());
            people
                .map(|(who, numbers)| (*who, numbers.clone()))
                .collect::<Vec<_>>()
        })
    };
    let totals = move || {
        line.counted.with(|counted| {
            let Some(counts) = counted else {
                return Vec::new();
            };
            vec![
                (
                    "Sending",
                    format!(
                        "audio {}, video {} {}",
                        stream(counts.sent.audio, counts.sent.audio_codec.as_ref()),
                        stream(counts.sent.video, counts.sent.video_codec.as_ref()),
                        picture(&counts.sent),
                    ),
                ),
                (
                    "This browser",
                    format!("up {}, down {}", bits(counts.up), bits(counts.down)),
                ),
                (
                    "Voice server",
                    format!("round trip {}", millis(counts.trip)),
                ),
            ]
        })
    };
    view! {
        <Show when=move || line.counted.with(Option::is_some)>
            <table>
                <caption>{title}</caption>
                <thead>
                    <tr>
                        <th scope="col">"Who"</th>
                        <th scope="col">"Level"</th>
                        <th scope="col">"Audio"</th>
                        <th scope="col">"Video"</th>
                        <th scope="col" title="How large their pictures are here, and how many a second">
                            "Picture"
                        </th>
                        <th scope="col" title="How long their sound waits in this browser before it plays">
                            "Buffer"
                        </th>
                    </tr>
                </thead>
                <tbody>
                    {move || {
                        rows()
                            .into_iter()
                            .map(|(who, numbers)| {
                                view! {
                                    <tr>
                                        <th scope="row">{name(who)}</th>
                                        <td>{decibels(numbers.decibels)}</td>
                                        <td>{stream(numbers.audio, numbers.audio_codec.as_ref())}</td>
                                        <td>{stream(numbers.video, numbers.video_codec.as_ref())}</td>
                                        <td>{picture(&numbers)}</td>
                                        <td>{millis(numbers.buffer)}</td>
                                    </tr>
                                }
                            })
                            .collect_view()
                    }}
                </tbody>
                <tfoot>
                    {move || {
                        totals()
                            .into_iter()
                            .map(|(what, numbers)| {
                                view! {
                                    <tr>
                                        <th scope="row">{what}</th>
                                        <td colspan="5">{numbers}</td>
                                    </tr>
                                }
                            })
                            .collect_view()
                    }}
                </tfoot>
            </table>
        </Show>
    }
}

/// What the voice server carries for everyone on it, for admins only.
#[component]
fn Server() -> impl IntoView {
    let admin = use_context::<Person>().is_some_and(|Person(person)| {
        person.with_untracked(|me| me.as_ref().is_some_and(|me| me.admin))
    });
    // Bits per second received and sent, and the count it came from.
    let rates = RwSignal::new(None::<Option<(f64, f64)>>);
    #[cfg(feature = "hydrate")]
    if admin {
        let before = StoredValue::new(None::<(f64, lots_types::VoiceTraffic)>);
        let ask = move || {
            leptos::task::spawn_local(async move {
                let now = js_sys::Date::now();
                let Ok(Some(traffic)) = crate::api::voice_traffic().await else {
                    rates.try_set(Some(None));
                    return;
                };
                if let Some(Some((then, last))) = before.try_get_value() {
                    let seconds = (now - then) / 1000.0;
                    let rate =
                        |now: u64, then: u64| now.saturating_sub(then) as f64 * 8.0 / seconds;
                    if seconds > 0.0 {
                        let received = rate(traffic.received, last.received);
                        let sent = rate(traffic.sent, last.sent);
                        rates.try_set(Some(Some((received, sent))));
                    }
                }
                before.try_set_value(Some((now, traffic)));
            });
        };
        ask();
        if let Ok(every) = set_interval_with_handle(ask, SERVER_EVERY) {
            on_cleanup(move || every.clear());
        }
    }
    admin.then(|| {
        view! {
            <p>
                <strong>"Voice server, all games"</strong>
                " "
                {move || match rates.get() {
                    None => "counting…".into(),
                    Some(None) => "doesn't say".into(),
                    Some(Some((received, sent))) => {
                        format!("in {}, out {}", bits(Some(received)), bits(Some(sent)))
                    }
                }}
            </p>
        }
    })
}
