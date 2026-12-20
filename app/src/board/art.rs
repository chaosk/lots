//! Small drawings, all made for this app.

use std::sync::atomic::{AtomicUsize, Ordering};

use leptos::prelude::*;
use lots_types::sessions::command::Sign;
use lots_types::sessions::messages::Picture;

/// A raised hand, for votes and for asking for attention.
#[component]
pub fn RaisedHand() -> impl IntoView {
    view! {
        <svg class="art" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M6.4 13V6.6a1.2 1.2 0 0 1 2.4 0V11h.7V3.9a1.2 1.2 0 0 1 2.4 0V11h.7V4.4a1.2 1.2 0 0 1 2.4 0V11.6h.7V7a1.2 1.2 0 0 1 2.4 0v8.2c0 3.9-2.4 6.6-6 6.6-2.7 0-4.3-1.1-5.6-3.3l-3-5.2a1.25 1.25 0 0 1 2.1-1.3z"/>
        </svg>
    }
}

/// What a raised hand shows: a hand, or a sign for a game of chance.
#[component]
pub fn SignArt(sign: Sign) -> impl IntoView {
    match sign {
        Sign::Hand => view! { <RaisedHand/> }.into_any(),
        // A fist from the front: four curled fingers, apart like the fingers of
        // the raised hand, and the thumb at the side.
        Sign::Rock => view! {
            <svg class="art" viewBox="0 0 24 24" aria-hidden="true">
                <rect x="5.2" y="5.2" width="3.2" height="7.4" rx="1.6"/>
                <rect x="8.9" y="4.4" width="3.2" height="8.2" rx="1.6"/>
                <rect x="12.6" y="4.6" width="3.2" height="8" rx="1.6"/>
                <rect x="16.3" y="5.6" width="3" height="7" rx="1.5"/>
                <path d="M5.2 13.4h14.1v2.4c0 3.3-2.5 5.6-6.3 5.6h-.9c-3.9 0-6.9-2.5-6.9-5.9z"/>
                <rect x="2" y="9.6" width="2.8" height="6.8" rx="1.4" transform="rotate(-12 3.4 13)"/>
            </svg>
        }
        .into_any(),
        // A flat hand, fingers together, lying sideways.
        Sign::Paper => view! {
            <svg class="art" viewBox="0 0 24 24" aria-hidden="true">
                <rect x="10.6" y="6" width="10.6" height="2.6" rx="1.3"/>
                <rect x="10.6" y="9.1" width="11.6" height="2.6" rx="1.3"/>
                <rect x="10.6" y="12.2" width="11" height="2.6" rx="1.3"/>
                <rect x="10.6" y="15.3" width="9.4" height="2.6" rx="1.3"/>
                <path d="M10.1 6v11.9H6.4C4 17.9 2.4 16.3 2.4 14V9.9C2.4 7.6 4 6 6.4 6z"/>
                <rect x="6.2" y="1.6" width="2.6" height="6.6" rx="1.3" transform="rotate(38 7.5 4.9)"/>
            </svg>
        }
        .into_any(),
        // Two fingers apart, over the other two curled, and the thumb at the side.
        Sign::Scissors => view! {
            <svg class="art" viewBox="0 0 24 24" aria-hidden="true">
                <rect x="7.4" y="1.8" width="3.2" height="11.6" rx="1.6" transform="rotate(-14 9 13)"/>
                <rect x="13.4" y="1.8" width="3.2" height="11.6" rx="1.6" transform="rotate(14 15 13)"/>
                <path d="M6 13.4h12.6v2.6c0 3.1-2.3 5.4-5.8 5.4h-.8C8.4 21.4 6 19.1 6 16z"/>
                <rect x="2.8" y="11.2" width="2.8" height="6.4" rx="1.4" transform="rotate(-12 4.2 14.4)"/>
            </svg>
        }
        .into_any(),
    }
}

/// A raised hand with a line through it: a vote that is gone.
#[component]
pub fn NoHand() -> impl IntoView {
    view! {
        <svg class="art no-hand" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M6.4 13V6.6a1.2 1.2 0 0 1 2.4 0V11h.7V3.9a1.2 1.2 0 0 1 2.4 0V11h.7V4.4a1.2 1.2 0 0 1 2.4 0V11.6h.7V7a1.2 1.2 0 0 1 2.4 0v8.2c0 3.9-2.4 6.6-6 6.6-2.7 0-4.3-1.1-5.6-3.3l-3-5.2a1.25 1.25 0 0 1 2.1-1.3z"/>
            <path class="cross" d="M3.5 3.5l17 17"/>
        </svg>
    }
}

/// A hand that points up. Whoever draws it turns it to where it should point.
#[component]
pub fn PointingHand() -> impl IntoView {
    view! {
        <svg class="art" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M8.2 13.4V3.2a1.5 1.5 0 0 1 3 0v6.3h.8a1.35 1.35 0 0 1 2.5.4h.4a1.35 1.35 0 0 1 2.4.7 1.25 1.25 0 0 1 1.7 1.2v3.4c0 1.9-.9 2.7-1.2 4.1H8.6c-.5-2.2-3.3-3.6-4-5.9-.4-1.5 1.3-2.2 2.3-1.2z"/>
            <path d="M8.3 20.3H18v2.2H8.3z"/>
        </svg>
    }
}

/// Eyes in the dark, for a storyteller.
#[component]
pub fn Eyes() -> impl IntoView {
    view! {
        <svg class="art" viewBox="0 0 100 60" aria-hidden="true">
            <g class="eyes">
                <path class="teller-eye" d="M8 31Q23 13 43 27Q27 41 8 31z"/>
                <path class="teller-eye" d="M92 31Q77 13 57 27Q73 41 92 31z"/>
            </g>
        </svg>
    }
}

/// A skull over a token, whose player is about to be executed.
#[component]
pub fn Skull() -> impl IntoView {
    view! {
        <svg class="art" viewBox="0 0 100 100" aria-hidden="true">
            <path
                class="bone"
                fill-rule="evenodd"
                d="M50 8C28 8 13 23 13 43c0 11 5 19 12 24v10c0 4 3 7 7 7h4v-7h6v7h5v-7h6v7h5v-7h6v7h4c4 0 7-3 7-7V67c7-5 12-13 12-24C87 23 72 8 50 8zM35 37c6 0 11 5 11 11s-4 9-10 9-11-3-11-9 4-11 10-11zm30 0c6 0 10 5 10 11s-5 9-11 9-10-3-10-9 5-11 11-11zM50 58l6 10H44z"
            />
        </svg>
    }
}

/// A narrow banner that hangs from the top of a token, whose player is dead.
#[component]
pub fn Cloth() -> impl IntoView {
    view! {
        <svg class="cloth" viewBox="0 0 40 64" preserveAspectRatio="none" aria-hidden="true">
            <path class="drape" d="M1 1H39V63L20 49L1 63Z"/>
            <path class="fold" d="M6 5H34V52.5L20 42L6 52.5Z"/>
        </svg>
    }
}

/// Only storytellers see this.
#[component]
pub fn Eye() -> impl IntoView {
    view! {
        <svg class="art eye" viewBox="0 0 24 24" aria-hidden="true">
            <path
                fill-rule="evenodd"
                d="M12 5.5C6.8 5.5 3 9.4 1.5 12 3 14.6 6.8 18.5 12 18.5s9-3.9 10.5-6.5C21 9.4 17.2 5.5 12 5.5zM12 16.3a4.3 4.3 0 1 1 0-8.6 4.3 4.3 0 0 1 0 8.6z"
            />
            <circle cx="12" cy="12" r="2.2"/>
        </svg>
    }
}

/// What a button does, or what a part of a message says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Turn,
    Remove,
    Edit,
    ThumbUp,
    ThumbDown,
    Yes,
    No,
    Clockwise,
    Anticlockwise,
    Person,
    Chair,
    AddPerson,
    Mask,
    Bubble,
    Ring,
    Bin,
    Sent,
    Received,
    OpenEye,
    ClosedEye,
    Star,
    Down,
    Microphone,
    NoMicrophone,
    Camera,
    NoCamera,
    Sound,
    NoSound,
    Gear,
    Envelope,
    Back,
    Megaphone,
    Unplugged,
    WeakSignal,
    Shown(Picture),
}

#[component]
pub fn Small(icon: Icon) -> impl IntoView {
    let line = match icon {
        Icon::Turn => "M5 9a7.5 7.5 0 1 1-.6 5M5 3.5V9h5.5",
        Icon::Remove => "M6 6l12 12M18 6L6 18",
        Icon::Edit => "M4.5 19.5l1-4.5L16 4.5l3.5 3.5L9 18.5zM13.5 7l3.5 3.5",
        Icon::ThumbUp | Icon::ThumbDown => {
            "M7.5 11v9h-4v-9zM7.5 11l4-7.6a2 2 0 0 1 2.5 2.3l-.8 3.9h5.4a1.9 1.9 0 0 1 1.9 2.3l-1.4 6.5a2 2 0 0 1-2 1.6H7.5"
        }
        Icon::Yes => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM7.8 12.3l2.9 2.9 5.5-5.7",
        Icon::No => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM9 9l6 6M15 9l-6 6",
        // An open ring with the arrow at the top, going each way.
        Icon::Clockwise => "M18.5 8.25A7.5 7.5 0 1 1 12 4.5M9.3 2.25L12 4.5 9.3 6.75",
        Icon::Anticlockwise => "M5.5 8.25A7.5 7.5 0 1 0 12 4.5M14.7 2.25L12 4.5 14.7 6.75",
        Icon::Person => "M16 7.5a4 4 0 1 1-8 0 4 4 0 0 1 8 0zM4.5 20.5a7.5 7.5 0 0 1 15 0z",
        Icon::Chair => "M7.5 3.5v9.5M16.5 3.5v9.5M7.5 7.5h9M5.5 13h13M7 13v7.5M17 13v7.5",
        Icon::AddPerson => {
            "M13 8a3.8 3.8 0 1 1-7.6 0 3.8 3.8 0 0 1 7.6 0zM2.5 20a6.7 6.7 0 0 1 13.4 0zM19 7v6M16 10h6"
        }
        Icon::Mask => {
            "M4.5 5c5 1.6 10 1.6 15 0v6.5c0 4.8-3.4 8-7.5 9.3-4.1-1.3-7.5-4.5-7.5-9.3zM8 10.5h2.5M13.5 10.5H16M9 15c2 1.3 4 1.3 6 0"
        }
        Icon::Bubble => {
            "M12 4c5 0 9 3.1 9 7.2s-4 7.2-9 7.2c-1 0-1.9-.1-2.8-.3L5 20.5l.7-3.7c-1.7-1.3-2.7-3.3-2.7-5.6C3 7.1 7 4 12 4zM8 11.2h.01M12 11.2h.01M16 11.2h.01"
        }
        Icon::Ring => {
            "M12 3.5h.01M18 6h.01M20.5 12h.01M18 18h.01M12 20.5h.01M6 18h.01M3.5 12h.01M6 6h.01M15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0z"
        }
        Icon::Bin => "M4.5 7h15M9.5 7V4h5v3M6.5 7l.9 13h9.2l.9-13M10.3 11v5M13.7 11v5",
        Icon::Sent => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8 12h8M12.5 8.5L16 12l-3.5 3.5",
        Icon::Received => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM16 12H8M11.5 8.5L8 12l3.5 3.5",
        Icon::OpenEye | Icon::Shown(Picture::Eye) => {
            "M2.5 12C5 8 8.2 6 12 6s7 2 9.5 6c-2.5 4-5.7 6-9.5 6s-7-2-9.5-6zM14.8 12a2.8 2.8 0 1 1-5.6 0 2.8 2.8 0 0 1 5.6 0z"
        }
        Icon::ClosedEye => {
            "M2.5 12C5 8 8.2 6 12 6s7 2 9.5 6c-2.5 4-5.7 6-9.5 6s-7-2-9.5-6zM14.8 12a2.8 2.8 0 1 1-5.6 0 2.8 2.8 0 0 1 5.6 0zM5 20L19 4"
        }
        Icon::Microphone => {
            "M9 6a3 3 0 0 1 6 0v5.5a3 3 0 0 1-6 0zM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M8.5 21h7"
        }
        Icon::NoMicrophone => {
            "M9 6a3 3 0 0 1 6 0v5.5a3 3 0 0 1-6 0zM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M8.5 21h7M4 3.5l16 17"
        }
        Icon::Camera => {
            "M3 8a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM15 11l6-3.5v9L15 13"
        }
        Icon::NoCamera => {
            "M3 8a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM15 11l6-3.5v9L15 13M4 3.5l16 17"
        }
        Icon::NoSound => "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9.5l5 5M20.5 9.5l-5 5",
        Icon::Sound => {
            "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11"
        }
        Icon::Gear => {
            "M19.2 10.4L21.5 10.8L21.5 13.2L19.2 13.6L18.2 16.0L19.6 17.9L17.9 19.6L16.0 18.2L13.6 19.2L13.2 21.5L10.8 21.5L10.4 19.2L8.0 18.2L6.1 19.6L4.4 17.9L5.8 16.0L4.8 13.6L2.5 13.2L2.5 10.8L4.8 10.4L5.8 8.0L4.4 6.1L6.1 4.4L8.0 5.8L10.4 4.8L10.8 2.5L13.2 2.5L13.6 4.8L16.0 5.8L17.9 4.4L19.6 6.1L18.2 8.0zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z"
        }
        Icon::Unplugged => {
            "M9.5 14.5l-2.5 2.5a3 3 0 0 1-4.2-4.2l2.5-2.5M14.5 9.5l2.5-2.5a3 3 0 0 1 4.2 4.2l-2.5 2.5M8 3.5v3M3.5 8h3M16 20.5v-3M20.5 16h-3"
        }
        Icon::WeakSignal => "M4 20v-3M9 20v-6M14 20v-1M19 20v-1M14 4l6 6M20 4l-6 6",
        Icon::Envelope => "M3.5 6.5h17v11h-17zM3.5 6.5l8.5 7 8.5-7",
        Icon::Megaphone => {
            "M3.5 10v4h2.5l9 4.5v-13L6 10zM6 14l1.5 5h2.5l-1-4.2M18 9.5c1.3.7 1.3 4.3 0 5"
        }
        Icon::Down => "M6 9.5l6 6 6-6",
        // An arrow that turns back.
        Icon::Back => "M9 4.5L4 9.5l5 5M4 9.5h10.5a5.25 5.25 0 0 1 0 10.5H11",
        Icon::Star => "M12 3l2.7 5.7 6.2.8-4.5 4.3 1.1 6.2L12 17l-5.5 3 1.1-6.2L3.1 9.5l6.2-.8z",
        Icon::Shown(Picture::Spark) => {
            "M12 2.5l2.3 7.2 7.2 2.3-7.2 2.3L12 21.5l-2.3-7.2L2.5 12l7.2-2.3z"
        }
        Icon::Shown(Picture::Fork) => {
            "M12 21v-6c0-4.5-6-4-6-10M12 15c0-4.5 6-4 6-10M3.5 7.5L6 5l2.5 2.5M15.5 7.5L18 5l2.5 2.5"
        }
        Icon::Shown(Picture::Nobody) => {
            "M16 7.5a4 4 0 1 1-8 0 4 4 0 0 1 8 0zM4.5 20.5a7.5 7.5 0 0 1 15 0zM4 4l16 16"
        }
        Icon::Shown(Picture::Horns) => {
            "M18.5 14a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0zM6.8 9.8C5 8.5 4 6 4.5 3 5.5 5.5 7.5 7 10 7.8M17.2 9.8C19 8.5 20 6 19.5 3c-1 2.5-3 4-5.5 4.8M9 12.8l1.8.9M15 12.8l-1.8.9M10 17c1.3.8 2.7.8 4 0"
        }
        Icon::Shown(Picture::Pair) => {
            "M10.5 8.5a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM2 18.5a5.5 5.5 0 0 1 11 0zM19.5 8.5a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM15.5 13.2a5.5 5.5 0 0 1 6.5 5.3h-5.5"
        }
        Icon::Shown(Picture::Face) => {
            "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM9 9.5v.8M15 9.5v.8M8 14.5c2.3 2.5 5.7 2.5 8 0"
        }
        Icon::Shown(Picture::Target) => {
            "M19.5 12a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0zM14.5 12a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM12 2v4.5M12 17.5V22M2 12h4.5M17.5 12H22"
        }
    };
    // The same hand, the other way up.
    let turned = (icon == Icon::ThumbDown).then_some("matrix(1 0 0 -1 0 24)");
    view! {
        <svg class="line" viewBox="0 0 24 24" aria-hidden="true">
            <path d=line transform=turned/>
        </svg>
    }
}

/// The side of a die, up to five, or the number itself.
#[component]
pub fn Die(number: u32) -> impl IntoView {
    let dots: &[(u32, u32)] = match number {
        1 => &[(12, 12)],
        2 => &[(8, 8), (16, 16)],
        3 => &[(8, 8), (12, 12), (16, 16)],
        4 => &[(8, 8), (16, 8), (8, 16), (16, 16)],
        5 => &[(8, 8), (16, 8), (12, 12), (8, 16), (16, 16)],
        _ => &[],
    };
    let dots = dots.iter();
    let dots = dots.map(|(x, y)| view! { <circle cx=x.to_string() cy=y.to_string() r="1.3"/> });
    view! {
        <svg class="line" viewBox="0 0 24 24" aria-hidden="true">
            <rect x="3.5" y="3.5" width="17" height="17" rx="3"/>
            {dots.collect_view()}
        </svg>
    }
}

/// Each curve of words needs a name of its own on the page.
static ARCS: AtomicUsize = AtomicUsize::new(0);

/// How much of the arc along a token's bottom edge its words may take: about
/// 115 degrees, and for a long name up to about 150.
fn arc_for(letters: f64) -> f64 {
    (80.0 + 4.0 * (letters - 8.0).max(0.0)).min(104.0)
}

/// How much narrower the letters of a word this long are drawn, on a token:
/// not at all up to eight letters, and then a little more for each, to 0.72.
pub fn squeeze(letters: f64) -> f64 {
    (8.0 / letters).clamp(0.72, 1.0)
}

/// How much of the arc a name that keeps its size may take: about 165 degrees,
/// most of the lower half.
const STEADY_ARC: f64 = 115.0;

/// Words along the bottom edge of a round token, as large as fits. They keep to
/// the lower third of the rim, so a long name doesn't climb up the sides; or,
/// `steady`, they keep their size and a long name goes further round, up to most
/// of the lower half.
#[component]
pub fn Curved(
    #[prop(into)] text: Signal<String>,
    largest: f64,
    #[prop(optional)] steady: bool,
) -> impl IntoView {
    let arc = format!("arc-{}", ARCS.fetch_add(1, Ordering::Relaxed));
    let letters = move || text.with(|text| text.chars().count().max(1)) as f64;
    let room = move |letters: f64| {
        if steady { STEADY_ARC } else { arc_for(letters) }
    };
    // Until the browser has measured them, a guess: capitals in this face, with
    // their spacing, are about 0.8 as wide as they are high, and other letters
    // about 0.55.
    let wide = if steady { 0.55 } else { 0.8 };
    let guess = move || (room(letters()) / (wide * letters())).min(largest);
    // Then as large as the name, drawn as it is, fits: the letters keep their own
    // spacing, as squeezed or spread apart along a curve they look broken.
    let measured = RwSignal::new(None::<(String, f64)>);
    let size = move || {
        let now = text.with(|text| {
            let measured = measured.get()?;
            (measured.0 == *text).then_some(measured.1)
        });
        format!("{:.1}", now.unwrap_or_else(guess))
    };
    let node = NodeRef::<leptos::svg::Text>::new();
    #[cfg(feature = "hydrate")]
    measure(node, text, largest, measured, room);
    view! {
        <svg class="arc" viewBox="0 0 100 100" aria-hidden="true">
            <path id=arc.clone() d="M10 50A40 40 0 0 0 90 50" fill="none"/>
            <text font-size=size node_ref=node>
                <textPath href=format!("#{arc}") startOffset="50%" text-anchor="middle">
                    {move || text.get()}
                </textPath>
            </text>
        </svg>
    }
}

/// Measures the name as drawn, once it shows and again once the fonts are in,
/// and sizes it so that it takes as much of the rim as it may.
#[cfg(feature = "hydrate")]
fn measure(
    node: NodeRef<leptos::svg::Text>,
    text: Signal<String>,
    largest: f64,
    measured: RwSignal<Option<(String, f64)>>,
    room: impl Fn(f64) -> f64 + Copy + Send + Sync + 'static,
) {
    use wasm_bindgen::JsCast;
    use web_sys::SvgTextContentElement;

    // Whether it is done: measured, or gone. A token that isn't showing has no
    // length yet.
    let once = move || -> bool {
        let (Some(name), Some(element)) = (text.try_get_untracked(), node.try_get_untracked())
        else {
            return true;
        };
        let Some(element) = element else {
            return false;
        };
        let Ok(element) = element.dyn_into::<SvgTextContentElement>() else {
            return false;
        };
        let size: f64 = element
            .get_attribute("font-size")
            .and_then(|size| size.parse().ok())
            .unwrap_or(largest);
        let length = f64::from(element.get_computed_text_length());
        if length <= 0.0 || size <= 0.0 {
            return false;
        }
        let letters = name.chars().count().max(1) as f64;
        let fits = (size * room(letters) / length).min(largest);
        measured.try_set(Some((name, fits)));
        true
    };
    Effect::new(move |_| {
        text.track();
        if node.get().is_none() {
            return;
        }
        // After it is drawn; a few more tries while it is hidden, then again
        // once the fonts have come, as they change how wide it is.
        leptos::task::spawn_local(async move {
            for _ in 0..20 {
                a_moment().await;
                if once() {
                    break;
                }
            }
            if let Some(fonts) = web_sys::window()
                .and_then(|window| window.document())
                .map(|document| document.fonts())
                && let Ok(ready) = fonts.ready()
            {
                let _ = wasm_bindgen_futures::JsFuture::from(ready).await;
                once();
            }
        });
    });
}

/// Waits for the next frame, or a moment.
#[cfg(feature = "hydrate")]
async fn a_moment() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 100);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// A leaf on the edge of a token, for something about its character.
#[component]
pub fn Leaf() -> impl IntoView {
    view! {
        <svg class="leaf" viewBox="0 0 20 40" aria-hidden="true">
            <path class="blade" d="M10 1C17 10 18 26 10 39C2 26 3 10 10 1Z"/>
            <path class="rib" d="M10 7V35"/>
        </svg>
    }
}

/// A small flower on the edge of a token: its character changes the setup.
#[component]
pub fn Flower() -> impl IntoView {
    view! {
        <svg class="flower" viewBox="0 0 40 40" aria-hidden="true">
            <g class="petals">
                <ellipse cx="20" cy="9.5" rx="6" ry="8.5"/>
                <ellipse cx="20" cy="9.5" rx="6" ry="8.5" transform="rotate(72 20 20)"/>
                <ellipse cx="20" cy="9.5" rx="6" ry="8.5" transform="rotate(144 20 20)"/>
                <ellipse cx="20" cy="9.5" rx="6" ry="8.5" transform="rotate(216 20 20)"/>
                <ellipse cx="20" cy="9.5" rx="6" ry="8.5" transform="rotate(288 20 20)"/>
            </g>
            <circle class="heart" cx="20" cy="20" r="5"/>
        </svg>
    }
}

/// Two speech bubbles: talking.
#[component]
pub fn Bubbles() -> impl IntoView {
    view! {
        <svg class="art" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M4 3h9a2.5 2.5 0 0 1 2.5 2.5v5A2.5 2.5 0 0 1 13 13H8.5L5 16v-3H4a2.5 2.5 0 0 1-2.5-2.5v-5A2.5 2.5 0 0 1 4 3z"/>
            <path d="M17.5 8.5H20a2.5 2.5 0 0 1 2.5 2.5v5a2.5 2.5 0 0 1-2.5 2.5h-.5v3L16 18.5h-4.5A2.5 2.5 0 0 1 9 16v-1h4a4.5 4.5 0 0 0 4.5-4.5z"/>
        </svg>
    }
}

/// A letter: writing.
#[component]
pub fn Envelope() -> impl IntoView {
    view! {
        <svg class="art" viewBox="0 0 24 24" aria-hidden="true">
            <path
                fill-rule="evenodd"
                d="M3.5 4.5h17A1.5 1.5 0 0 1 22 6v.6l-10 6.6L2 6.6V6a1.5 1.5 0 0 1 1.5-1.5zM2 9l10 6.6L22 9v9a1.5 1.5 0 0 1-1.5 1.5h-17A1.5 1.5 0 0 1 2 18z"
            />
        </svg>
    }
}
