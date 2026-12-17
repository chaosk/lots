//! Small drawings, all made for this app.

use std::sync::atomic::{AtomicUsize, Ordering};

use leptos::prelude::*;

/// A raised hand, for votes and for asking for attention.
#[component]
pub fn RaisedHand() -> impl IntoView {
    view! {
        <svg class="art" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M6.4 13V6.6a1.2 1.2 0 0 1 2.4 0V11h.7V3.9a1.2 1.2 0 0 1 2.4 0V11h.7V4.4a1.2 1.2 0 0 1 2.4 0V11.6h.7V7a1.2 1.2 0 0 1 2.4 0v8.2c0 3.9-2.4 6.6-6 6.6-2.7 0-4.3-1.1-5.6-3.3l-3-5.2a1.25 1.25 0 0 1 2.1-1.3z"/>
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

/// What a small round button does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Turn,
    Remove,
    Edit,
}

#[component]
pub fn Small(icon: Icon) -> impl IntoView {
    let line = match icon {
        Icon::Turn => "M5 9a7.5 7.5 0 1 1-.6 5M5 3.5V9h5.5",
        Icon::Remove => "M6 6l12 12M18 6L6 18",
        Icon::Edit => "M4.5 19.5l1-4.5L16 4.5l3.5 3.5L9 18.5zM13.5 7l3.5 3.5",
    };
    view! {
        <svg class="line" viewBox="0 0 24 24" aria-hidden="true">
            <path d=line/>
        </svg>
    }
}

/// Each curve of words needs a name of its own on the page.
static ARCS: AtomicUsize = AtomicUsize::new(0);

/// Words along the bottom edge of a round token, as large as fits.
#[component]
pub fn Curved(#[prop(into)] text: Signal<String>, largest: f64) -> impl IntoView {
    let arc = format!("arc-{}", ARCS.fetch_add(1, Ordering::Relaxed));
    let size = move || {
        let letters = text.with(|text| text.chars().count().max(1)) as f64;
        format!("{:.1}", (112.0 / (0.62 * letters)).min(largest))
    };
    view! {
        <svg class="arc" viewBox="0 0 100 100" aria-hidden="true">
            <path id=arc.clone() d="M9 50A41 41 0 0 0 91 50" fill="none"/>
            <text font-size=size>
                <textPath href=format!("#{arc}") startOffset="50%" text-anchor="middle">
                    {move || text.get()}
                </textPath>
            </text>
        </svg>
    }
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
