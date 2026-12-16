use leptos::html::H1;
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_location;

use super::{ReturnTrouble, Task, Trouble, typed};
use crate::{DiscordSetUp, api};

/// Signing in, with Discord if it is set up or with a link by email.
#[component]
pub fn SignIn() -> impl IntoView {
    let sent_to = RwSignal::new(None::<String>);
    let address = RwSignal::new(String::new());
    view! {
        <Title text="Sign in · LOTS"/>
        <section class="card">
            {move || match sent_to.get() {
                None => view! { <Choose address sent_to/> }.into_any(),
                Some(to) => view! { <LinkSent to again=move || sent_to.set(None)/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Choose(address: RwSignal<String>, sent_to: RwSignal<Option<String>>) -> impl IntoView {
    let task = Task::new();
    let field = NodeRef::new();
    let DiscordSetUp(discord) = expect_context();
    let page = use_location().pathname;
    let ask = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let typed = typed(field);
        address.set(typed.clone());
        let to = typed.trim().to_string();
        let request = api::ask_for_link(typed, page.get_untracked());
        task.run(request, move |()| sent_to.set(Some(to)));
    };
    view! {
        <h1>"Sign in or sign up"</h1>
        <ReturnTrouble/>
        {discord
            .then(|| {
                view! {
                    // Leaves LOTS, so the browser follows it, not our router.
                    <a
                        class="button"
                        rel="external"
                        href=move || format!("/auth/discord?return={}", page.get())
                    >
                        "Continue with Discord"
                    </a>
                    <p class="or">"or"</p>
                }
            })}
        <p>"We'll email you a link. There's no password to remember."</p>
        <form on:submit=ask novalidate>
            <label for="address">"Email address"</label>
            <input
                id="address"
                name="address"
                type="email"
                autocomplete="email"
                required
                value=address.get_untracked()
                node_ref=field
            />
            <button type="submit" disabled=move || task.waits()>
                "Email me a link"
            </button>
            <Trouble task/>
        </form>
    }
}

#[component]
fn LinkSent(to: String, again: impl Fn() + 'static) -> impl IntoView {
    // The button that had the keyboard's focus is gone, so it moves here.
    let heading = NodeRef::<H1>::new();
    Effect::new(move |_| {
        if let Some(heading) = heading.get() {
            let _ = heading.focus();
        }
    });
    view! {
        <h1 tabindex="-1" node_ref=heading>
            "Check your email"
        </h1>
        <p role="status">
            "We sent a link to " <strong>{to}</strong> ". It works once, for 15 minutes."
        </p>
        <button class="quiet" on:click=move |_| again()>
            "Use another address, or send it again"
        </button>
    }
}
