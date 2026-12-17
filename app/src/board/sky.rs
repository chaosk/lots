//! Whether it is night, as a picture.

use leptos::prelude::*;

/// The moon, beside the words that say the same.
#[component]
pub fn Moon(#[prop(into)] night: Signal<bool>) -> impl IntoView {
    view! {
        <Show when=move || night.get()>
            <svg class="moon" viewBox="0 0 100 100" aria-hidden="true">
                <path d="M62 12A40 40 0 1 0 90 66A32 32 0 0 1 62 12Z"></path>
            </svg>
        </Show>
    }
}

/// Beside the step that begins a night.
#[component]
pub fn Dusk() -> impl IntoView {
    view! {
        <svg class="sky" viewBox="0 0 100 100" aria-hidden="true">
            <circle cx="50" cy="50" r="48"></circle>
            <path d="M52 20A31 31 0 1 0 80 63A26 26 0 0 1 52 20Z"></path>
            <path d="M72 24L74.5 31.5L82 34L74.5 36.5L72 44L69.5 36.5L62 34L69.5 31.5Z"></path>
        </svg>
    }
}

/// Beside the step that ends it.
#[component]
pub fn Sunrise() -> impl IntoView {
    view! {
        <svg class="sky dawn" viewBox="0 0 100 100" aria-hidden="true">
            <circle cx="50" cy="50" r="48"></circle>
            <path d="M28 64A22 22 0 0 1 72 64Z"></path>
            <path d="M18 70H82V75H18Z"></path>
            <path d="M46 35L50 16L54 35ZM29 43L21 26L36 38ZM64 38L79 26L71 43ZM22 57L8 49L24 50ZM76 50L92 49L78 57Z"></path>
        </svg>
    }
}
