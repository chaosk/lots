//! The browser's side of sound and pictures, which is JavaScript: see
//! `voice/adapter.js`. Nothing else calls it.

use std::collections::BTreeMap;

use leptos::prelude::*;
use leptos::web_sys::HtmlElement;
use serde::Deserialize;
use uuid::Uuid;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// One of the two conversations that someone can be connected to at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The main circle, a location or a chat by day.
    Here,
    /// A night chat.
    Aside,
    /// The main circle's cameras, from elsewhere by day.
    Watch,
}

impl Slot {
    fn name(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Aside => "aside",
            Self::Watch => "watch",
        }
    }
}

/// What happens there.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    Connected {
        conversation: String,
    },
    /// The line is bad, and may come back by itself.
    Shaky {
        conversation: String,
    },
    Lost {
        conversation: String,
    },
    /// These are speaking, and nobody else.
    Speaking {
        conversation: String,
        who: Vec<Uuid>,
    },
    /// How loud each of them is, from 0 to 1. Many times a second.
    Loudness {
        conversation: String,
        levels: BTreeMap<Uuid, f64>,
    },
    /// The numbers for debugging, once a second while they are shown.
    Numbers {
        conversation: String,
        people: BTreeMap<Uuid, Numbers>,
        /// Bits per second this browser sends and receives there, with everything
        /// that goes along.
        up: Option<f64>,
        down: Option<f64>,
        /// Milliseconds to the voice server and back.
        trip: Option<f64>,
        /// Bits per second of this browser's own sound and pictures.
        sent: Numbers,
    },
    /// What each of the others sends, whether they hear anyone, and how their line is.
    Status {
        conversation: String,
        people: BTreeMap<Uuid, Status>,
    },
    /// Pictures of these can be shown.
    Pictures {
        conversation: String,
        who: Vec<Uuid>,
    },
    /// Whether the browser wants a press before it makes sounds.
    HeldBack {
        held_back: bool,
    },
    /// How loud this person is, from 0 to 1.
    Level {
        level: f64,
    },
    MicrophoneGone,
    CameraGone,
    NotSent,
}

/// What someone else does, as far as this browser sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Status {
    pub microphone: bool,
    pub camera: bool,
    /// They hear nobody.
    pub deaf: bool,
    /// Their browser holds back the sound, so they hear nobody yet.
    #[serde(default)]
    pub held: bool,
    /// They chose to be muted.
    pub muted: bool,
    /// Their line is bad.
    pub poor: bool,
}

/// One person's numbers, as far as this browser knows them.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Numbers {
    /// How loud they are right now, below the loudest there can be.
    pub decibels: Option<f64>,
    /// Bits per second of their sound and pictures: what comes in, or for this
    /// person what goes out.
    pub audio: Option<f64>,
    pub video: Option<f64>,
    /// Milliseconds their sound waits here before it is played.
    pub buffer: Option<f64>,
    /// Such as opus and vp8.
    #[serde(default)]
    pub audio_codec: Option<String>,
    #[serde(default)]
    pub video_codec: Option<String>,
    /// The pictures: how large, and how many a second.
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fps: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Device {
    pub camera: bool,
    pub id: String,
    /// Empty until they have let LOTS use one.
    pub name: String,
}

mod js {
    use super::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn start(told: &Closure<dyn FnMut(String)>);
        #[wasm_bindgen(js_namespace = lotsVoice, catch)]
        pub async fn devices() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_namespace = lotsVoice, js_name = openMicrophone, catch)]
        pub async fn open_microphone(device: Option<String>) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = lotsVoice, js_name = closeMicrophone)]
        pub fn close_microphone();
        #[wasm_bindgen(js_namespace = lotsVoice, js_name = openCamera, catch)]
        pub async fn open_camera(
            device: Option<String>,
            height: u32,
            rate: u32,
        ) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = lotsVoice, js_name = closeCamera)]
        pub fn close_camera();
        #[wasm_bindgen(js_namespace = lotsVoice, js_name = cameraCan)]
        pub fn camera_can() -> String;
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn frame(who: Option<String>, element: &HtmlElement);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn unframe(who: Option<String>, element: &HtmlElement);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn measure(on: bool);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn numbers(on: bool);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn deaf(on: bool);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn gate(on: bool, open: f64);
        #[wasm_bindgen(js_namespace = lotsVoice, catch)]
        pub async fn connect(
            slot: &str,
            name: String,
            url: String,
            pass: String,
        ) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn leave(slot: &str);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn speak(slot: &str, on: bool);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn show(slot: &str, on: bool);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn hear(slot: &str, on: bool);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn mute(slot: &str, on: bool);
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn volume(who: String, level: f64);
        #[wasm_bindgen(js_namespace = lotsVoice, js_name = allowSound, catch)]
        pub async fn allow_sound() -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = lotsVoice, catch)]
        pub async fn ring() -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = lotsVoice)]
        pub fn stop();
    }
}

pub use js::{
    allow_sound, close_camera, close_microphone, deaf, gate, measure, numbers, ring, stop,
};

/// Why a microphone or camera didn't open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The person or their browser said no.
    Denied,
    /// There is none, or not the one they chose.
    NotFound,
    /// Something else has it.
    Busy,
    /// Such as a page without HTTPS.
    Impossible,
}

impl From<JsValue> for Refusal {
    fn from(error: JsValue) -> Self {
        let name = js_sys::Reflect::get(&error, &"name".into()).ok();
        match name.and_then(|name| name.as_string()).as_deref() {
            Some("NotAllowedError" | "SecurityError") => Self::Denied,
            Some("NotFoundError" | "OverconstrainedError") => Self::NotFound,
            Some("NotReadableError" | "AbortError") => Self::Busy,
            _ => Self::Impossible,
        }
    }
}

/// Passes on everything that happens, for as long as what this returns is kept.
pub fn start(told: impl Fn(Event) + 'static) -> super::Told {
    let told = Closure::<dyn FnMut(String)>::new(move |text: String| {
        if let Ok(event) = serde_json::from_str(&text) {
            told(event);
        }
    });
    js::start(&told);
    told
}

pub async fn devices() -> Vec<Device> {
    let listed = js::devices().await.ok();
    let listed = listed.and_then(|listed| listed.as_string());
    listed
        .and_then(|listed| serde_json::from_str(&listed).ok())
        .unwrap_or_default()
}

/// Opens the chosen one, or without it the browser's own choice.
pub async fn open_microphone(device: Option<String>) -> Result<(), Refusal> {
    match js::open_microphone(device.clone())
        .await
        .map_err(Refusal::from)
    {
        Err(Refusal::NotFound) if device.is_some() => Ok(js::open_microphone(None).await?),
        answer => answer,
    }
}

pub async fn open_camera(device: Option<String>, height: u32, rate: u32) -> Result<(), Refusal> {
    let opened = js::open_camera(device.clone(), height, rate).await;
    match opened.map_err(Refusal::from) {
        Err(Refusal::NotFound) if device.is_some() => {
            Ok(js::open_camera(None, height, rate).await?)
        }
        answer => answer,
    }
}

/// The most lines and pictures a second the open camera can do, where the
/// browser says.
pub fn camera_can() -> Option<(u32, u32)> {
    let (lines, rate): (f64, f64) = serde_json::from_str(&js::camera_can()).ok()?;
    Some((lines as u32, rate.round() as u32))
}

/// Shows someone's picture in a `<video>`, or without anyone this person's own.
pub fn frame(who: Option<Uuid>, element: &HtmlElement) {
    js::frame(who.map(|who| who.to_string()), element);
}

pub fn unframe(who: Option<Uuid>, element: &HtmlElement) {
    js::unframe(who.map(|who| who.to_string()), element);
}

/// What comes of it is an event.
pub async fn connect(slot: Slot, name: String, url: String, pass: String) {
    let _ = js::connect(slot.name(), name, url, pass).await;
}

pub fn leave(slot: Slot) {
    js::leave(slot.name());
}

pub fn speak(slot: Slot, on: bool) {
    js::speak(slot.name(), on);
}

pub fn show(slot: Slot, on: bool) {
    js::show(slot.name(), on);
}

pub fn hear(slot: Slot, on: bool) {
    js::hear(slot.name(), on);
}

/// Whether the others there are told that this person is muted.
pub fn mute(slot: Slot, on: bool) {
    js::mute(slot.name(), on);
}

/// From 0 to 1.
pub fn volume(who: Uuid, level: f64) {
    js::volume(who.to_string(), level);
}

/// Loads it, and says whether that worked. A script from a script may run, because
/// the page's policy trusts what its own scripts add.
pub fn load(done: impl FnOnce(bool) + 'static) {
    let there = js_sys::Reflect::has(&window(), &"lotsVoice".into());
    if there == Ok(true) {
        return done(true);
    }
    let Some(script) = document()
        .create_element("script")
        .ok()
        .and_then(|script| script.dyn_into::<HtmlElement>().ok())
    else {
        return done(false);
    };
    let _ = script.set_attribute("type", "module");
    let _ = script.set_attribute("src", "/voice.js");
    let done = std::rc::Rc::new(std::cell::Cell::new(Some(done)));
    let finish = |worked: bool| {
        let done = done.clone();
        Closure::once_into_js(move || {
            if let Some(done) = done.take() {
                done(worked);
            }
        })
    };
    script.set_onload(Some(finish(true).unchecked_ref()));
    script.set_onerror(Some(finish(false).unchecked_ref()));
    if let Some(body) = document().body() {
        let _ = body.append_child(&script);
    }
}
