use leptos::prelude::*;
use leptos_meta::Title;

use super::{ForMembers, Task, Trouble};
use crate::{Person, api};

/// The front page: signing in, choosing a name, or home.
#[component]
pub fn Front() -> impl IntoView {
    view! {
        <ForMembers>
            <Home/>
        </ForMembers>
    }
}

#[component]
fn Home() -> impl IntoView {
    view! {
        <Title text="Home · LOTS"/>
        <section class="card">
            <h1>"Hello, " {own_name}</h1>
            <p>"Your account is ready. Running games comes next."</p>
        </section>
    }
}

fn own_name() -> Option<String> {
    let Person(person) = expect_context();
    person.with(|me| me.as_ref().and_then(|me| me.display_name.clone()))
}

/// The signed-in corner of the header.
#[component]
pub fn Corner() -> impl IntoView {
    let Person(person) = expect_context();
    let task = Task::new();
    let sign_out = move |_| task.run(api::sign_out(), |()| api::load("/"));
    let named = move || person.with(|me| me.as_ref().is_some_and(|me| me.display_name.is_some()));
    let admin = move || named() && person.with(|me| me.as_ref().is_some_and(|me| me.admin));
    view! {
        <Show when=move || person.with(Option::is_some)>
            <nav class="corner" aria-label="Account">
                <Show when=admin>
                    <a href="/admin">"Admin"</a>
                </Show>
                <Show when=named>
                    <a class="name" href="/account" title="Your account">
                        {own_name}
                    </a>
                </Show>
                <button class="quiet" disabled=move || task.waits() on:click=sign_out>
                    "Sign out"
                </button>
                <Trouble task/>
            </nav>
        </Show>
    }
}

#[component]
pub fn Goodbye() -> impl IntoView {
    view! {
        <Title text="Account deleted · LOTS"/>
        <section class="card">
            <h1>"Your account is deleted"</h1>
            <p>"Everything it held is gone. You're welcome to " <a href="/">"sign up again"</a> "."</p>
        </section>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    #[cfg(feature = "ssr")]
    if let Some(response) = use_context::<leptos_axum::ResponseOptions>() {
        response.set_status(axum::http::StatusCode::NOT_FOUND);
    }
    view! {
        <Title text="Not found · LOTS"/>
        <section class="card">
            <h1>"There's nothing here"</h1>
            <p>"Check the address, or " <a href="/">"go to the front page"</a> "."</p>
        </section>
    }
}
