use leptos::html::{H1, Input};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_location;

use lots_types::{DISPLAY_NAME_MAX, PRONOUNS_MAX, clean_display_name, clean_pronouns};

use super::{ReturnTrouble, Task, Trouble, typed};
use crate::{WaysIn, api};

/// Getting in, by whichever ways this server has: Discord, a link by email, or
/// as a guest.
#[component]
pub fn SignIn() -> impl IntoView {
    let sent_to = RwSignal::new(None::<String>);
    let address = RwSignal::new(String::new());
    view! {
        <Title text=crate::titled("Sign in")/>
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
    let WaysIn {
        email,
        discord,
        guests,
    } = expect_context();
    let page = use_location().pathname;
    let or = || view! { <p class="or">"or"</p> };
    let title = if email || discord {
        "Sign in or sign up"
    } else {
        "What should we call you?"
    };
    view! {
        <h1>{title}</h1>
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
                }
            })}
        {(discord && email).then(or)}
        {email.then(|| view! { <ByEmail address sent_to/> })}
        {((discord || email) && guests).then(or)}
        {guests.then(|| view! { <AsGuest only=!email && !discord/> })}
    }
}

#[component]
fn ByEmail(address: RwSignal<String>, sent_to: RwSignal<Option<String>>) -> impl IntoView {
    let task = Task::new();
    let field = NodeRef::new();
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

/// A name for this browser, without signing in.
#[component]
fn AsGuest(
    /// There is no other way in.
    only: bool,
) -> impl IntoView {
    let task = Task::new();
    let (name, pronouns) = (NodeRef::<Input>::new(), NodeRef::<Input>::new());
    let play = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let typed_name = clean_display_name(&typed(name));
        let typed_pronouns = clean_pronouns(&typed(pronouns));
        match typed_name.and_then(|name| Ok((name, typed_pronouns?))) {
            // Then on to the page they came for.
            Ok((name, pronouns)) => {
                task.run(api::play_as_guest(name, pronouns), |_| api::reload());
            }
            Err(problem) => task.refuse(problem),
        }
    };
    view! {
        <form on:submit=play novalidate>
            <label for="nickname">"Nickname"</label>
            <input
                id="nickname"
                name="nickname"
                autocomplete="nickname"
                required
                maxlength=DISPLAY_NAME_MAX.to_string()
                node_ref=name
            />
            <label for="pronouns">"Pronouns, if you want them below your name"</label>
            <input
                id="pronouns"
                name="pronouns"
                autocomplete="off"
                maxlength=PRONOUNS_MAX.to_string()
                node_ref=pronouns
            />
            <button type="submit" class:quiet=!only disabled=move || task.waits()>
                "Play as a guest"
            </button>
            <Trouble task/>
        </form>
        <p class="note">
            "Guests need no account. You stay a guest in this browser until you sign out, or \
             don't visit for 30 days. Then everything you made here is deleted."
        </p>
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
