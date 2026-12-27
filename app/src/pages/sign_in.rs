use leptos::html::{H1, Input};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_location;

use lots_types::{DISPLAY_NAME_MAX, PRONOUNS_MAX, clean_display_name, clean_pronouns};

use super::home::Square;
use super::{ReturnTrouble, Task, Trouble, typed};
use crate::{WaysIn, api};

/// Where LOTS's code is, for anyone who wants a server of their own.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// Getting in, by whichever ways this server has: Discord, a link by email, or
/// as a guest. Beside it, what this is.
#[component]
pub fn SignIn() -> impl IntoView {
    let sent_to = RwSignal::new(None::<String>);
    let address = RwSignal::new(String::new());
    view! {
        <Title text=crate::titled("Sign in")/>
        <div class="entrance">
            <Welcome/>
            <section class="card way-in">
                {move || match sent_to.get() {
                    None => view! { <Choose address sent_to/> }.into_any(),
                    Some(to) => view! { <LinkSent to again=move || sent_to.set(None)/> }.into_any(),
                }}
            </section>
        </div>
    }
}

/// The night sky, the circle, and what happens in it.
#[component]
fn Welcome() -> impl IntoView {
    view! {
        <aside class="welcome" aria-labelledby="welcome-title">
            <Square/>
            <h2 id="welcome-title">{crate::site_name()}</h2>
            <p class="pitch">"Play social deduction games right in your browser."</p>
            <ul class="perks">
                <li>
                    <span>
                        <em>"Completely"</em>
                        " unrelated to a (currently) #1 Party game on BGG"
                    </span>
                </li>
                <li>
                    <span>"Audio/video communication built-in"</span>
                </li>
                <li>
                    <span>"Your own rules packs and scripts"</span>
                </li>
            </ul>
            <RunYourOwn/>
        </aside>
    }
}

/// LOTS is open source, and runs on anyone's server.
#[component]
fn RunYourOwn() -> impl IntoView {
    view! {
        <p class="run-your-own">
            "LOTS is free and open source. Run it yourself, for your own group: "
            <a href=REPOSITORY rel="external">
                <GitHubMark/>
                "get it on GitHub"
            </a>
        </p>
    }
}

/// GitHub's mark, beside the links that lead there.
#[component]
pub fn GitHubMark() -> impl IntoView {
    view! {
        <svg class="github-mark" viewBox="0 0 16 16" aria-hidden="true">
            <path
                fill="currentColor"
                d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"
            ></path>
        </svg>
    }
}

/// While sign-ups are paused, before anyone tries.
#[component]
fn Paused(
    /// What someone can do instead.
    instead: &'static str,
    /// The page's heading says so already.
    #[prop(optional)]
    untitled: bool,
) -> impl IntoView {
    view! {
        <div class="paused">
            <svg viewBox="0 0 24 24" aria-hidden="true">
                <rect x="5" y="11" width="14" height="10" rx="2"></rect>
                <path d="M8 11V8a4 4 0 0 1 8 0v3"></path>
            </svg>
            <div>
                {(!untitled).then(|| view! { <p class="paused-title">"Sign-ups are closed"</p> })}
                <p>"This server isn't taking new people at the moment. " {instead}</p>
            </div>
        </div>
    }
}

#[component]
fn Choose(address: RwSignal<String>, sent_to: RwSignal<Option<String>>) -> impl IntoView {
    let WaysIn {
        email,
        discord,
        guests,
        sign_ups_paused,
    } = expect_context();
    // A guest is someone new, so there are none while sign-ups are paused.
    let guests = guests && !sign_ups_paused;
    let page = use_location().pathname;
    let or = || view! { <p class="or">"or"</p> };
    if sign_ups_paused && !email && !discord {
        // Everyone here is a guest, and nobody new comes in.
        return view! {
            <h1>"Sign-ups are closed"</h1>
            <Paused instead="Come back later, or run your own." untitled=true/>
        }
        .into_any();
    }
    let title = if !email && !discord {
        "What should we call you?"
    } else if sign_ups_paused {
        "Sign in"
    } else {
        "Sign in or sign up"
    };
    view! {
        <h1>{title}</h1>
        {sign_ups_paused
            .then(|| {
                view! { <Paused instead="If you already have an account, sign in as usual."/> }
            })}
        <ReturnTrouble/>
        {discord
            .then(|| {
                view! {
                    // Leaves LOTS, so the browser follows it, not our router.
                    <a
                        class="button discord"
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
    .into_any()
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
            <button type="submit" disabled=move || task.waits() aria-busy=move || task.busy.get().then_some("true")>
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
            <button type="submit" class:quiet=!only disabled=move || task.waits() aria-busy=move || task.busy.get().then_some("true")>
                "Play as a guest"
            </button>
            <Trouble task/>
        </form>
        <p class="note">
            "Guests need no account. You stay a guest in this browser until you sign out, or \
             don't visit for a day. Then everything you made here is deleted."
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
