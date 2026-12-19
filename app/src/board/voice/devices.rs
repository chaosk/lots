//! Trying the microphone and camera, before anyone else hears or sees them.

use leptos::ev::Event;
use leptos::html::Video;
use leptos::prelude::*;
use leptos::web_sys::HtmlElement;

use super::asks::explain;
use super::kept::decibels;
use super::{Device, On, Voice, adapter};
use crate::board::desk::Desk;
use crate::board::dialogs::Ask;

/// What the bar for the voice begins and ends with, in decibels.
const SILENT: f64 = -70.0;
const LOUD: f64 = -10.0;
/// Between the noise of a room and a voice.
const ABOVE_NOISE: f64 = 8.0;
/// So many measurements, about two seconds of them, say how quiet a room is.
const ENOUGH: usize = 40;

#[component]
pub fn Check() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let open = Signal::derive(move || voice.checking.get().is_some());
    Effect::new(move |_| {
        // The noise of the room is whatever is there in the quietest moments.
        let Some(checking) = voice.checking.get() else {
            return;
        };
        if checking.microphone {
            adapter::measure(true);
        }
    });
    listen(voice);
    let close = move |()| voice.stop_checking();
    view! {
        <Ask open close label="Microphone and camera">
            <div class="devices">
                <Show when=move || voice.checking.get().is_some_and(|on| on.microphone)>
                    <Microphone voice/>
                </Show>
                <Show when=move || voice.checking.get().is_some_and(|on| on.camera)>
                    <Camera voice/>
                </Show>
                <p class="trouble" role="alert">
                    {move || voice.refusal.get().map(|(camera, refusal)| explain(camera, refusal))}
                </p>
                <div class="actions">
                    {move || {
                        let on = voice.is_on();
                        let checking = voice.checking.get()?;
                        let missing = checking.microphone && !on.microphone
                            || checking.camera && !on.camera;
                        Some(
                            if missing {
                                view! {
                                    <button
                                        type="button"
                                        disabled=move || voice.refusal.get().is_some()
                                        on:click=move |_| voice.accept()
                                    >
                                        {if checking.microphone && checking.camera {
                                            "Turn both on"
                                        } else if checking.camera {
                                            "Turn my camera on"
                                        } else {
                                            "Turn my microphone on"
                                        }}
                                    </button>
                                    <button type="button" class="quiet" on:click=move |_| close(())>
                                        "Leave it off"
                                    </button>
                                }
                                    .into_any()
                            } else {
                                view! {
                                    <button type="button" on:click=move |_| close(())>
                                        "Done"
                                    </button>
                                }
                                    .into_any()
                            },
                        )
                    }}
                </div>
            </div>
        </Ask>
    }
}

/// Finds out how quiet the room is, from the quietest fifth of what there was.
fn listen(voice: Voice) {
    let heard = StoredValue::new(Vec::<f64>::new());
    Effect::new(move |_| {
        let level = voice.level.get();
        let looking =
            voice.checking.with_untracked(Option::is_some) || voice.previewing.get_untracked();
        if !looking || level <= 0.0 {
            return;
        }
        let quiet = heard.try_update_value(|heard| {
            heard.push(decibels(level));
            if heard.len() < ENOUGH {
                return None;
            }
            let mut sorted = std::mem::take(heard);
            sorted.sort_by(f64::total_cmp);
            Some((sorted[sorted.len() / 5] + ABOVE_NOISE).clamp(-60.0, -35.0))
        });
        if let Some(quiet) = quiet.flatten() {
            voice.kept.update(|kept| kept.quiet = quiet);
        }
    });
}

/// The microphone and camera, chosen and tried in the settings. Both are open
/// while this is there, and nobody else hears or sees more than before.
#[component]
pub fn Devices() -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    voice.refusal.set(None);
    voice.previewing.set(true);
    adapter::measure(true);
    listen(voice);
    on_cleanup(move || {
        _ = voice.previewing.try_set(false);
        if voice
            .checking
            .try_with_untracked(Option::is_none)
            .unwrap_or(true)
        {
            adapter::measure(false);
        }
        voice.kept.try_with_untracked(super::kept::Kept::write);
    });
    view! {
        <div class="devices inline">
            <Microphone voice/>
            <Show when=move || voice.kept.with(|kept| kept.pictures)>
                <Camera voice/>
            </Show>
            <p class="trouble" role="alert">
                {move || voice.refusal.get().map(|(camera, refusal)| explain(camera, refusal))}
            </p>
        </div>
    }
}

#[component]
fn Microphone(voice: Voice) -> impl IntoView {
    let part = move || {
        let level = decibels(voice.level.get());
        let part = (level - SILENT) / (LOUD - SILENT);
        format!("{:.2}", part.clamp(0.0, 1.0))
    };
    view! {
        <section>
            <h2>"Microphone"</h2>
            <Choose voice camera=false/>
            <Show when=move || !voice.is_on().microphone>
                <p class="note">"Your microphone is off: nobody hears you."</p>
            </Show>
            <div class="loud" aria-hidden="true">
                <span style:--part=part></span>
            </div>
        </section>
    }
}

#[component]
fn Camera(voice: Voice) -> impl IntoView {
    view! {
        <section>
            <h2>"Camera"</h2>
            <Choose voice camera=true/>
            <Quality voice/>
            <Show when=move || !voice.is_on().camera>
                <p class="note">"Your camera is off: nobody sees you."</p>
            </Show>
            <OwnPicture/>
        </section>
    }
}

/// How this person looks, like in a mirror.
#[component]
pub fn OwnPicture() -> impl IntoView {
    let element = NodeRef::<Video>::new();
    frame(element, Signal::stored(None));
    view! { <video class="mirrored" node_ref=element autoplay muted playsinline></video> }
}

/// Puts someone's picture into an element for as long as that is there.
pub fn frame(element: NodeRef<Video>, who: Signal<Option<uuid::Uuid>>) {
    let framed = StoredValue::new_local(None::<(Option<uuid::Uuid>, HtmlElement)>);
    let empty = move || {
        if let Some((who, element)) = framed.try_update_value(Option::take).flatten() {
            adapter::unframe(who, &element);
        }
    };
    Effect::new(move |_| {
        let who = who.get();
        let Some(element) = element.get() else {
            return;
        };
        empty();
        let element: HtmlElement = element.into();
        // Leptos writes an attribute, which is only where it begins.
        let _ = js_sys::Reflect::set(&element, &"muted".into(), &true.into());
        adapter::frame(who, &element);
        framed.set_value(Some((who, element)));
    });
    on_cleanup(empty);
}

#[component]
fn Choose(voice: Voice, camera: bool) -> impl IntoView {
    let devices = move || {
        let devices = voice.devices.get().into_iter();
        let devices =
            devices.filter(move |one: &Device| one.camera == camera && !one.name.is_empty());
        devices.collect::<Vec<_>>()
    };
    let chosen = move || {
        voice
            .kept
            .with(|kept| kept.chosen(camera))
            .unwrap_or_default()
    };
    let change = move |event: Event| {
        let id = event_target_value(&event);
        voice.choose(camera, (!id.is_empty()).then_some(id));
    };
    let label = if camera { "Camera" } else { "Microphone" };
    view! {
        <Show when=move || !devices().is_empty()>
            <select aria-label=label on:change=change prop:value=chosen>
                <option value="">"As your browser chooses"</option>
                {move || {
                    devices()
                        .into_iter()
                        .map(|one| {
                            let selected = chosen() == one.id;
                            view! { <option value=one.id selected=selected>{one.name}</option> }
                        })
                        .collect_view()
                }}
            </select>
        </Show>
    }
}

/// How large and smooth this person's picture is. Others get smaller copies where
/// they show it small, so more mostly costs this person's upload.
#[component]
fn Quality(voice: Voice) -> impl IntoView {
    let height = move || voice.kept.with(|kept| kept.height);
    let rate = move || voice.kept.with(|kept| kept.rate);
    let change = move |with: &dyn Fn(&mut super::kept::Kept)| {
        voice.kept.update(|kept| with(kept));
        voice.kept.with_untracked(super::kept::Kept::write);
        let chosen = voice.kept.with_untracked(|kept| kept.chosen(true));
        voice.choose(true, chosen);
    };
    let sizes = super::kept::HEIGHTS.map(|(lines, name)| {
        view! { <option value=lines.to_string() selected=move || height() == lines>{name}</option> }
    });
    let rates = super::kept::RATES.map(|one| {
        view! { <option value=one.to_string() selected=move || rate() == one>{format!("{one} fps")}</option> }
    });
    view! {
        <div class="quality">
            <select
                aria-label="Picture size"
                prop:value=move || height().to_string()
                on:change=move |event| {
                    if let Ok(lines) = event_target_value(&event).parse() {
                        change(&|kept| kept.height = lines);
                    }
                }
            >
                {sizes}
            </select>
            <select
                aria-label="Pictures a second"
                prop:value=move || rate().to_string()
                on:change=move |event| {
                    if let Ok(one) = event_target_value(&event).parse() {
                        change(&|kept| kept.rate = one);
                    }
                }
            >
                {rates}
            </select>
        </div>
        <p class="note">
            "If your camera can't do it, it does what is nearest. Others get a smaller copy where your picture is small."
        </p>
    }
}

impl Voice {
    fn stop_checking(self) {
        adapter::measure(false);
        self.refusal.set(None);
        self.checking.set(None);
        self.kept.with_untracked(super::kept::Kept::write);
    }

    /// What was tried is good, so others may hear or see it.
    fn accept(self) {
        let Some(On { microphone, camera }) = self.checking.get_untracked() else {
            return;
        };
        self.kept.update(|kept| {
            kept.checked |= microphone;
            kept.looked |= camera;
        });
        if microphone {
            self.turn_microphone(true);
        }
        if camera {
            self.turn_camera(true);
        }
        self.stop_checking();
    }

    fn choose(self, camera: bool, device: Option<String>) {
        self.kept.update(|kept| kept.choose(camera, device));
        self.kept.with_untracked(super::kept::Kept::write);
        self.refusal.set(None);
        // The new one takes the place of the last.
        self.opened.update(|opened| {
            if camera {
                opened.camera = false;
            } else {
                opened.microphone = false;
            }
        });
        self.open(camera, true);
    }
}
