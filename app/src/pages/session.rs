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
        <Title text="Session · LOTS"/>
        <ForMembers>{move || view! { <InBrowser code=code.get()/> }}</ForMembers>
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
            fallback=|| view! { <p class="opening" role="status">"Opening the session…"</p> }
        >
            {
                #[cfg(feature = "hydrate")]
                view! { <crate::board::Session code=code.clone()/> }
            }
        </Show>
    }
}
