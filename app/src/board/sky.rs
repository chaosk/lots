//! Whether it is day or night, as a picture.

use leptos::prelude::*;
use lots_types::sessions::game::Phase;

/// The sun or the moon. Behind the middle of the circle, and small beside the
/// words that say the same.
#[component]
pub fn Sky(#[prop(into)] phase: Signal<Phase>) -> impl IntoView {
    let night = Memo::new(move |_| match phase.get() {
        Phase::Night { .. } => Some(true),
        Phase::Day { .. } => Some(false),
        Phase::Setup | Phase::Ended => None,
    });
    let ray = |turn: i32| {
        view! { <path d="M50 4v13" transform=format!("rotate({} 50 50)", turn * 30)></path> }
    };
    move || {
        night.get().map(|night| {
            view! {
                <svg class="sky" viewBox="0 0 100 100" aria-hidden="true">
                    {if night {
                        view! {
                            <path
                                class="whole"
                                d="M62 12A40 40 0 1 0 90 66A32 32 0 0 1 62 12Z"
                            ></path>
                            <circle class="whole" cx="78" cy="24" r="2.4"></circle>
                            <circle class="whole" cx="92" cy="40" r="1.6"></circle>
                            <circle class="whole" cx="72" cy="44" r="1.4"></circle>
                        }
                            .into_any()
                    } else {
                        view! {
                            <circle class="whole" cx="50" cy="50" r="25"></circle>
                            {(0..12).map(ray).collect_view()}
                        }
                            .into_any()
                    }}
                </svg>
            }
        })
    }
}
