//! A session. The server draws the same frame for every code, because only the
//! browser asks whether there is a session, and what happens in it.

use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;

use super::{ForMembers, awake};

#[component]
pub fn SessionPage() -> impl IntoView {
    let params = use_params_map();
    let code = Memo::new(move |_| params.with(|params| params.get("code")).unwrap_or_default());
    view! {
        <Title text=crate::titled("Session")/>
        <ForMembers>{move || view! { <InBrowser code=code.get()/> }}</ForMembers>
    }
}

/// While a session opens: seats around a circle, lit one after another, and the
/// storyteller's eyes in the middle. It shows only if opening takes a moment.
#[component]
pub fn Opening() -> impl IntoView {
    view! {
        <div class="opening" role="status">
            <div class="loader" aria-hidden="true">
                {(0..8).map(|_| view! { <span class="dot"></span> }).collect_view()}
                <svg class="art" viewBox="0 0 100 60">
                    <g class="eyes">
                        <path class="teller-eye" d="M8 31Q23 13 43 27Q27 41 8 31z"/>
                        <path class="teller-eye" d="M92 31Q77 13 57 27Q73 41 92 31z"/>
                    </g>
                </svg>
            </div>
            <p>"Opening the session…"</p>
        </div>
    }
}

#[component]
fn InBrowser(code: String) -> impl IntoView {
    let awake = awake();
    #[cfg(not(feature = "hydrate"))]
    let _ = code;
    view! {
        <Show
            when=move || awake.get()
            fallback=|| view! { <Opening/> }
        >
            {
                #[cfg(feature = "hydrate")]
                view! { <crate::board::Session code=code.clone()/> }
            }
        </Show>
    }
}
