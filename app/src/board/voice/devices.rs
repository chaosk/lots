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
                    <Microphone voice switch=false/>
                </Show>
                <Show when=move || voice.checking.get().is_some_and(|on| on.camera)>
                    <Camera voice switch=false/>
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
            <Microphone voice switch=true/>
            <Show when=move || voice.kept.with(|kept| kept.pictures)>
                <Camera voice switch=true/>
            </Show>
            <p class="trouble" role="alert">
                {move || voice.refusal.get().map(|(camera, refusal)| explain(camera, refusal))}
            </p>
        </div>
    }
}

/// Whether this browser may use the microphone or the camera at all.
fn allowed(voice: Voice, camera: bool) -> bool {
    voice.kept.with(|kept| {
        if camera {
            kept.use_camera
        } else {
            kept.use_microphone
        }
    })
}

/// The switch that lets this browser use the microphone or the camera at all.
fn switch(voice: Voice, camera: bool) -> impl IntoView {
    view! {
        <label class="setting">
            <span>{if camera { "Use my camera" } else { "Use my microphone" }}</span>
            <input
                type="checkbox"
                prop:checked=move || allowed(voice, camera)
                on:change=move |event| voice.allow(camera, event_target_checked(&event))
            />
        </label>
    }
}

/// The switch that has the microphone on only while its button or key is held.
fn push_to_talk(voice: Voice) -> impl IntoView {
    view! {
        <label class="setting">
            <span>"Push to talk"</span>
            <input
                type="checkbox"
                prop:checked=move || voice.pushes_to_talk()
                on:change=move |event| voice.push_to_talk(event_target_checked(&event))
            />
        </label>
    }
}

#[component]
fn Microphone(voice: Voice, switch: bool) -> impl IntoView {
    let part = move || {
        let level = decibels(voice.level.get());
        let part = (level - SILENT) / (LOUD - SILENT);
        format!("{:.2}", part.clamp(0.0, 1.0))
    };
    view! {
        <section>
            <h2 class="heading">"Microphone"</h2>
            <div class="group">
                {switch.then(|| self::switch(voice, false))}
                <Show when=move || !switch || allowed(voice, false)>
                    {switch.then(|| push_to_talk(voice))}
                    <Choose voice camera=false/>
                    <div class="setting">
                        <span>"Level"</span>
                        <div class="loud" aria-hidden="true">
                            <span style:--part=part></span>
                        </div>
                    </div>
                </Show>
            </div>
            <Show
                when=move || !switch || allowed(voice, false)
                fallback=|| view! { <p class="note">"Nobody hears you, and the button for it is off."</p> }
            >
                <Show when=move || !voice.is_on().microphone>
                    <p class="note">
                        {move || {
                            if switch && voice.pushes_to_talk() {
                                "Others hear you only while you hold the microphone button or its key."
                            } else {
                                "Your microphone is off: nobody hears you."
                            }
                        }}
                    </p>
                </Show>
            </Show>
        </section>
    }
}

#[component]
fn Camera(voice: Voice, switch: bool) -> impl IntoView {
    view! {
        <section>
            <h2 class="heading">"Camera"</h2>
            <div class="group">
                {switch.then(|| self::switch(voice, true))}
                <Show when=move || !switch || allowed(voice, true)>
                    <div class="preview">
                        <OwnPicture/>
                    </div>
                    <Choose voice camera=true/>
                    <Quality voice/>
                </Show>
            </div>
            <Show
                when=move || !switch || allowed(voice, true)
                fallback=|| view! { <p class="note">"Nobody sees you, and the button for it is off."</p> }
            >
                <Show when=move || !voice.is_on().camera>
                    <p class="note">"Your camera is off: nobody sees you."</p>
                </Show>
                <p class="note">"If your camera can't do it, it does what is nearest."</p>
            </Show>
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
            <label class="setting">
            <span>"Device"</span>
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
            </label>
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
    // Only what the camera can do, where the browser says, and the nearest of
    // those for what was chosen.
    let most = move || voice.can.get().unwrap_or((u32::MAX, u32::MAX));
    let heights = move || within(&super::kept::HEIGHTS.map(|(lines, _)| lines), most().0);
    let rates_here = move || within(&super::kept::RATES, most().1);
    let shown_height = move || nearest(&heights(), height());
    let shown_rate = move || nearest(&rates_here(), rate());
    let sizes = move || {
        super::kept::HEIGHTS
            .into_iter()
            .filter(|(lines, _)| heights().contains(lines))
            .map(|(lines, name)| {
                view! {
                    <option value=lines.to_string() selected=move || shown_height() == lines>
                        {name}
                    </option>
                }
            })
            .collect_view()
    };
    let rates = move || {
        rates_here()
            .into_iter()
            .map(|one| {
                view! {
                    <option value=one.to_string() selected=move || shown_rate() == one>
                        {format!("{one} fps")}
                    </option>
                }
            })
            .collect_view()
    };
    view! {
        <label class="setting">
            <span>"Resolution"</span>
            <select
                aria-label="Resolution"
                prop:value=move || shown_height().to_string()
                on:change=move |event| {
                    if let Ok(lines) = event_target_value(&event).parse() {
                        change(&|kept| kept.height = lines);
                    }
                }
            >
                {sizes}
            </select>
        </label>
        <label class="setting">
            <span>"Framerate"</span>
            <select
                aria-label="Framerate"
                prop:value=move || shown_rate().to_string()
                on:change=move |event| {
                    if let Ok(one) = event_target_value(&event).parse() {
                        change(&|kept| kept.rate = one);
                    }
                }
            >
                {rates}
            </select>
        </label>
    }
}

/// Those up to the most, or the least of them if none is.
fn within(all: &[u32], most: u32) -> Vec<u32> {
    let some: Vec<u32> = all.iter().copied().filter(|one| *one <= most).collect();
    if some.is_empty() {
        all.iter().copied().min().into_iter().collect()
    } else {
        some
    }
}

/// The largest of them up to the one wanted, or the least.
fn nearest(some: &[u32], wanted: u32) -> u32 {
    let below = some.iter().copied().filter(|one| *one <= wanted).max();
    below
        .or_else(|| some.iter().copied().min())
        .unwrap_or(wanted)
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
        // With push to talk, it is on only while held, and nobody holds it now.
        if microphone && !self.kept.with_untracked(|kept| kept.push_to_talk) {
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
