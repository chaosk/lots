//! How the board looks in this browser: how large its parts are, and colours for
//! those who tell some apart less well. Kept here rather than with the account,
//! as what suits one screen doesn't suit another.

use leptos::prelude::*;
use lots_types::sessions::content::{Side, TypeKind};
use serde::{Deserialize, Serialize};

use super::desk::Desk;

const STORED: &str = "lots-look";

/// The sizes to choose from, in percent of the usual.
pub const SMALLEST: u32 = 60;
pub const LARGEST: u32 = 150;

/// Colours for some who see some apart less well than others do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Colors {
    /// The rules pack's own.
    #[default]
    Usual,
    /// For those who tell red from green less well, the most common.
    RedGreen,
    /// For those who tell blue from yellow less well.
    BlueYellow,
}

impl Colors {
    pub const ALL: [Self; 3] = [Self::Usual, Self::RedGreen, Self::BlueYellow];

    pub fn name(self) -> &'static str {
        match self {
            Self::Usual => "The rules pack's",
            Self::RedGreen => "Red and green apart",
            Self::BlueYellow => "Blue and yellow apart",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Usual => "usual",
            Self::RedGreen => "red-green",
            Self::BlueYellow => "blue-yellow",
        }
    }

    /// Colours for character types of each kind, in the order the pack lists them. They
    /// are from Okabe and Ito's set, which is made to be told apart, or near
    /// them.
    fn of(self, kind: Kind) -> &'static [&'static str] {
        match (self, kind) {
            (Self::Usual, _) => &[],
            (Self::RedGreen, Kind::Good) => &["#0072b2", "#56b4e9", "#3b4cc0"],
            (Self::RedGreen, Kind::Evil) => &["#d55e00", "#e69f00", "#a6511c"],
            (Self::RedGreen, Kind::Traveller) => &["#cc79a7"],
            (Self::RedGreen, Kind::Other) => &["#009e73", "#8a8a8a"],
            (Self::BlueYellow, Kind::Good) => &["#00838f", "#4db6ac", "#2e6f73"],
            (Self::BlueYellow, Kind::Evil) => &["#c2185b", "#f06292", "#8e1046"],
            (Self::BlueYellow, Kind::Traveller) => &["#8d6e63"],
            (Self::BlueYellow, Kind::Other) => &["#6d6d6d", "#a0a0a0"],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Good,
    Evil,
    Traveller,
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// In percent of the usual: the seats' tokens, the pictures behind them, and
    /// reminder tokens.
    pub tokens: u32,
    pub pictures: u32,
    pub reminders: u32,
    pub colors: Colors,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            tokens: 100,
            pictures: 100,
            reminders: 100,
            colors: Colors::Usual,
        }
    }
}

impl Look {
    pub fn read() -> Self {
        #[cfg(feature = "hydrate")]
        {
            let storage = window().local_storage().ok().flatten();
            let stored = storage.and_then(|storage| storage.get_item(STORED).ok().flatten());
            let look: Option<Self> = stored.and_then(|stored| serde_json::from_str(&stored).ok());
            look.unwrap_or_default().within()
        }
        #[cfg(not(feature = "hydrate"))]
        Self::default()
    }

    pub fn write(&self) {
        #[cfg(feature = "hydrate")]
        {
            let storage = window().local_storage().ok().flatten();
            if let (Some(storage), Ok(text)) = (storage, serde_json::to_string(self)) {
                let _ = storage.set_item(STORED, &text);
            }
        }
        let _ = STORED;
    }

    /// The same, with every size one there is to choose.
    fn within(mut self) -> Self {
        for size in [&mut self.tokens, &mut self.pictures, &mut self.reminders] {
            *size = (*size).clamp(SMALLEST, LARGEST);
        }
        self
    }

    pub fn scale(size: u32) -> f64 {
        f64::from(size) / 100.0
    }
}

/// A character type's colour as this browser shows it: the pack's, or in other colours
/// one of the same kind, good, evil, travellers or the rest, in its order.
fn shown(desk: Desk, color: &str) -> String {
    let colors = desk.look.with(|look| look.colors);
    if colors == Colors::Usual {
        return color.to_string();
    }
    let content = desk.content();
    let kind = |character_type: &lots_types::sessions::content::CharacterType| match (
        character_type.kind,
        character_type.side,
    ) {
        (TypeKind::Player, Some(Side::Good)) => Kind::Good,
        (TypeKind::Player, Some(Side::Evil)) => Kind::Evil,
        (TypeKind::Traveller, _) => Kind::Traveller,
        _ => Kind::Other,
    };
    let Some(character_type) = content
        .character_types
        .iter()
        .find(|character_type| character_type.color == color)
    else {
        return color.to_string();
    };
    let this = kind(character_type);
    let at = content
        .character_types
        .iter()
        .filter(|other| kind(other) == this)
        .position(|other| other.id == character_type.id)
        .unwrap_or_default();
    let choices = colors.of(this);
    choices
        .get(at % choices.len().max(1))
        .map_or_else(|| color.to_string(), |chosen| (*chosen).to_string())
}

/// A character type colour for a style, which follows the colours chosen here.
pub fn tint(color: impl Into<Option<String>>) -> impl Fn() -> Option<String> + Clone + 'static {
    let color = color.into();
    let desk = use_context::<Desk>();
    move || {
        let color = color.clone()?;
        Some(desk.map_or_else(|| color.clone(), |desk| shown(desk, &color)))
    }
}

/// The same, for a colour that changes.
pub fn tint_with(
    color: impl Fn() -> Option<String> + Clone + 'static,
) -> impl Fn() -> Option<String> + Clone + 'static {
    let desk = use_context::<Desk>();
    move || {
        let color = color()?;
        Some(desk.map_or_else(|| color.clone(), |desk| shown(desk, &color)))
    }
}
