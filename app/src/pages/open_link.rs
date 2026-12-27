//! Where emailed links lead. They ask before using the link, because some email
//! software opens every link it sees.

use leptos::prelude::*;
use leptos_meta::Title;

use super::{Task, Trouble};
use crate::{Person, api};

#[component]
pub fn SignInLink() -> impl IntoView {
    view! {
        <Title text=crate::titled("Sign in")/>
        <section class="card">
            <h1>"Sign in to "{crate::site_name()}</h1>
            <UseLink button="Sign in" names="This signs you in with"/>
            <p>
                <a href="/">"Ask for a new link"</a>
            </p>
        </section>
    }
}

#[component]
pub fn AddressLink() -> impl IntoView {
    let Person(person) = expect_context();
    let name = move || person.with(|me| me.as_ref().and_then(|me| me.display_name.clone()));
    view! {
        <Title text=crate::titled("Add an address")/>
        <section class="card">
            <h1>"Add this email address"</h1>
            <Show
                when=move || name().is_some()
                fallback=|| {
                    view! {
                        <p>
                            "You aren't signed in on this device. "
                            <a href="/account">"Sign in to your account"</a>
                            ", then open the link in the email again."
                        </p>
                    }
                }
            >
                <UseLink button="Add address" names="This adds" then=SIGN_IN_TAB>
                    "This lets you sign in to the account called " <strong>{name}</strong>
                    " with it."
                </UseLink>
                <p>
                    <a href=SIGN_IN_TAB>"Back to your account"</a>
                </p>
            </Show>
        </section>
    }
}

/// Where an added address shows: among the ways to sign in on the account page.
const SIGN_IN_TAB: &str = "/account#sign-in";

/// Reads the code from the address, and uses it on a click. Then the page that
/// they asked for the link on is next, or `then`.
#[component]
fn UseLink(
    button: &'static str,
    /// What comes before the address it is for.
    names: &'static str,
    #[prop(optional)] children: Option<ChildrenFn>,
    #[prop(optional)] then: Option<&'static str>,
) -> impl IntoView {
    let task = Task::new();
    let code = RwSignal::new(None::<String>);
    let looked = RwSignal::new(false);
    let address = RwSignal::new(None::<String>);
    Effect::new(move |_| {
        let taken = api::take_code();
        if let Some(taken) = taken.clone() {
            task.run(api::look_at_link(taken), move |link| {
                address.set(Some(link.address))
            });
        }
        code.set(taken);
        looked.set(true);
    });
    let confirm = move |_| {
        if let Some(code) = code.get_untracked() {
            task.run(api::confirm_link(code), move |used| {
                api::load(then.unwrap_or(&used.return_page));
            });
        }
    };
    view! {
        <Show
            when=move || looked.get() && code.with(Option::is_none)
            fallback=move || {
                view! {
                    {move || {
                        address.get().map(|address| view! { <p>{names} " " <strong>{address}</strong> "."</p> })
                    }}
                    {children.as_ref().map(|children| view! { <p>{children()}</p> })}
                    <button disabled=move || task.waits() aria-busy=move || task.busy.get().then_some("true") on:click=confirm>
                        {button}
                    </button>
                    <Trouble task/>
                }
            }
        >
            <p role="alert">"This link is incomplete, or was already opened here."</p>
        </Show>
    }
}
