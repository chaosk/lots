use leptos::prelude::*;
use leptos_meta::Title;
use lots_types::{DISPLAY_NAME_MAX, clean_display_name};

use super::{Task, Trouble, typed};
use crate::api;

/// Choosing a display name, before anything else.
#[component]
pub fn Welcome() -> impl IntoView {
    let task = Task::new();
    let field = NodeRef::new();
    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        match clean_display_name(&typed(field)) {
            // Then on to the page they came for.
            Ok(name) => task.run(api::set_profile(name, None), |_| api::reload()),
            Err(problem) => task.refuse(problem),
        }
    };
    view! {
        <Title text="Welcome · LOTS"/>
        <section class="card">
            <h1>"What should we call you?"</h1>
            <p>"Other players see this name. They never see your email address or Discord name."</p>
            <form on:submit=save novalidate>
                <label for="name">"Display name"</label>
                <input
                    id="name"
                    name="name"
                    autocomplete="nickname"
                    required
                    maxlength=DISPLAY_NAME_MAX.to_string()
                    node_ref=field
                />
                <button type="submit" disabled=move || task.waits()>
                    "Continue"
                </button>
                <Trouble task/>
            </form>
        </section>
    }
}
