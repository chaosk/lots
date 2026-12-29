//! What this browser remembers about sound: the devices, how quiet this person's
//! room is, and how loud they want each of the others.

use std::collections::BTreeMap;

use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const STORED: &str = "lots-voice";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    microphone: Option<String>,
    camera: Option<String>,
    /// What is quieter than this, in decibels, is the noise of the room.
    pub quiet: f64,
    /// Whether they have tried their microphone and camera here.
    pub checked: bool,
    pub looked: bool,
    /// Whether this browser may use the microphone and the camera at all.
    pub use_microphone: bool,
    pub use_camera: bool,
    /// Whether seats have a place for pictures.
    pub pictures: bool,
    /// Whether the numbers for debugging are shown.
    pub numbers: bool,
    /// Whether the cameras of a chat outside the circle are made small.
    pub small_gallery: bool,
    /// In percent, for those who aren't as loud as they are.
    pub volumes: BTreeMap<Uuid, u32>,
    /// How many lines the camera's pictures have, and how many a second.
    pub height: u32,
    pub rate: u32,
    /// What they last had on in the circle, to have again after a reload and in
    /// the next game.
    pub microphone_on: bool,
    pub camera_on: bool,
    pub deaf: bool,
    /// Whether the microphone is on only while its button or key is held.
    pub push_to_talk: bool,
}

/// The sizes and rates of pictures to choose from.
pub const HEIGHTS: [(u32, &str); 6] = [
    (360, "360p"),
    (480, "480p"),
    (720, "720p"),
    (1080, "1080p"),
    (1440, "1440p"),
    (2160, "4K"),
];
pub const RATES: [u32; 4] = [15, 24, 30, 60];

impl Default for Kept {
    fn default() -> Self {
        Self {
            microphone: None,
            camera: None,
            quiet: -45.0,
            checked: false,
            looked: false,
            use_microphone: true,
            use_camera: true,
            pictures: true,
            numbers: false,
            small_gallery: false,
            volumes: BTreeMap::new(),
            height: 720,
            rate: 30,
            microphone_on: false,
            camera_on: false,
            deaf: false,
            push_to_talk: false,
        }
    }
}

impl Kept {
    pub fn read() -> Self {
        let storage = window().local_storage().ok().flatten();
        let stored = storage.and_then(|storage| storage.get_item(STORED).ok().flatten());
        stored
            .and_then(|stored| serde_json::from_str(&stored).ok())
            .unwrap_or_default()
    }

    pub fn write(&self) {
        let storage = window().local_storage().ok().flatten();
        if let (Some(storage), Ok(text)) = (storage, serde_json::to_string(self)) {
            let _ = storage.set_item(STORED, &text);
        }
    }

    pub fn chosen(&self, camera: bool) -> Option<String> {
        let chosen = if camera {
            &self.camera
        } else {
            &self.microphone
        };
        chosen.clone()
    }

    pub fn choose(&mut self, camera: bool, device: Option<String>) {
        if camera {
            self.camera = device;
        } else {
            self.microphone = device;
        }
    }

    pub fn turn(&mut self, who: Uuid, level: u32) {
        if level == 100 {
            self.volumes.remove(&who);
        } else {
            self.volumes.insert(who, level);
        }
    }

    pub fn volume(&self, who: Uuid) -> u32 {
        self.volumes.get(&who).copied().unwrap_or(100)
    }
}

/// From 0 to 1, as sound is measured.
pub fn from_decibels(decibels: f64) -> f64 {
    10f64.powf(decibels / 20.0)
}

pub fn decibels(level: f64) -> f64 {
    20.0 * level.max(1e-5).log10()
}
