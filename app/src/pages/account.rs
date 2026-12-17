use leptos::html::Input;
use leptos::prelude::*;
use leptos_meta::Title;
use lots_types::{
    DISPLAY_NAME_MAX, Device, ErrorCode, MethodKind, PRONOUNS_MAX, SignInMethod,
    clean_display_name, clean_pronouns,
};

use super::{ForMembers, ReturnTrouble, Task, Trouble, typed};
use crate::{DiscordSetUp, Person, api};

/// A member's own account.
#[component]
pub fn AccountPage() -> impl IntoView {
    view! {
        <ForMembers>
            <Title text="Your account · LOTS"/>
            <div class="stack">
                <h1>"Your account"</h1>
                <ReturnTrouble/>
                <Profile/>
                <Methods/>
                <Devices/>
                <Delete/>
            </div>
        </ForMembers>
    }
}

/// What other players see.
#[component]
fn Profile() -> impl IntoView {
    let Person(person) = expect_context();
    let task = Task::new();
    let saved = RwSignal::new(false);
    let (name, pronouns) = (NodeRef::<Input>::new(), NodeRef::<Input>::new());
    let current = person.get_untracked();
    let (current_name, current_pronouns) = current
        .map(|me| (me.display_name, me.pronouns))
        .unwrap_or_default();
    let save = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        saved.set(false);
        let typed_name = clean_display_name(&typed(name));
        let typed_pronouns = clean_pronouns(&typed(pronouns));
        match typed_name.and_then(|name| Ok((name, typed_pronouns?))) {
            Ok((new_name, new_pronouns)) => {
                let new_pronouns = Some(new_pronouns.unwrap_or_default());
                task.run(api::set_profile(new_name, new_pronouns), move |me| {
                    for (field, value) in [(name, &me.display_name), (pronouns, &me.pronouns)] {
                        if let Some(field) = field.get_untracked() {
                            field.set_value(value.as_deref().unwrap_or_default());
                        }
                    }
                    person.set(Some(me));
                    saved.set(true);
                });
            }
            Err(problem) => task.refuse(problem),
        }
    };
    view! {
        <section class="card" aria-labelledby="profile-title">
            <h2 id="profile-title">"Profile"</h2>
            <form on:submit=save novalidate>
                <label for="name">"The name other players see"</label>
                <input
                    id="name"
                    name="name"
                    autocomplete="nickname"
                    required
                    maxlength=DISPLAY_NAME_MAX.to_string()
                    value=current_name
                    node_ref=name
                />
                <label for="pronouns">"Pronouns, if you want them below your name"</label>
                <input
                    id="pronouns"
                    name="pronouns"
                    autocomplete="off"
                    maxlength=PRONOUNS_MAX.to_string()
                    value=current_pronouns
                    node_ref=pronouns
                />
                <button type="submit" disabled=move || task.waits()>
                    "Save"
                </button>
                <p role="status">{move || saved.get().then_some("Saved.")}</p>
                <Trouble task/>
            </form>
        </section>
    }
}

#[component]
fn Methods() -> impl IntoView {
    let Person(person) = expect_context();
    let DiscordSetUp(discord) = expect_context();
    let task = Task::new();
    let methods = move || person.with(|me| me.as_ref().map_or(Vec::new(), |me| me.methods.clone()));
    let has_discord = move || methods().iter().any(|m| m.kind == MethodKind::Discord);
    let news = RwSignal::new(None::<String>);
    let remove = move |method: SignInMethod| {
        news.set(None);
        task.run(api::remove_method(method.id), move |me| {
            person.set(Some(me));
            news.set(Some(format!("{} removed.", describe(&method))));
        });
    };
    let row = move |method: SignInMethod| {
        let text = describe(&method);
        let label = format!("Remove {text}");
        let only = move || methods().len() == 1;
        view! {
            <li>
                <span>{text}</span>
                <Show
                    when=only
                    fallback={
                        let (label, method) = (label.clone(), method.clone());
                        move || {
                            let method = method.clone();
                            view! {
                                <button
                                    class="quiet"
                                    aria-label=label.clone()
                                    disabled=move || task.waits()
                                    on:click=move |_| remove(method.clone())
                                >
                                    "Remove"
                                </button>
                            }
                        }
                    }
                >
                    <span class="note">"Your only way in"</span>
                </Show>
            </li>
        }
    };

    let adding = Task::new();
    let field = NodeRef::new();
    let add = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        news.set(None);
        let address = typed(field);
        let to = address.trim().to_string();
        adding.run(api::add_address(address), move |()| {
            news.set(Some(format!(
                "We sent a link to {to}. Open it on this device to add the address."
            )));
        });
    };
    view! {
        <section class="card" aria-labelledby="methods-title">
            <h2 id="methods-title">"Ways to sign in"</h2>
            <p>"Only you see these."</p>
            <ul class="rows">
                <For each=methods key=|method| method.id children=row/>
            </ul>
            <p role="status">{news}</p>
            <Trouble task/>
            <Show when=move || discord && !has_discord()>
                <a class="button quiet" rel="external" href="/auth/discord/link">
                    "Add Discord"
                </a>
            </Show>
            <form on:submit=add novalidate>
                <label for="address">"Add an email address"</label>
                <input
                    id="address"
                    name="address"
                    type="email"
                    autocomplete="email"
                    required
                    node_ref=field
                />
                <button type="submit" class="quiet" disabled=move || adding.waits()>
                    "Email a link to it"
                </button>
                <Trouble task=adding/>
            </form>
        </section>
    }
}

fn describe(method: &SignInMethod) -> String {
    match (&method.kind, &method.address) {
        (MethodKind::Discord, _) => "Discord".into(),
        (MethodKind::Email, address) => address.clone().unwrap_or_default(),
    }
}

#[component]
fn Devices() -> impl IntoView {
    let task = Task::new();
    let list = RwSignal::new(None::<Vec<Device>>);
    let news = RwSignal::new(None::<String>);
    Effect::new(move |_| task.run(api::devices(), move |devices| list.set(Some(devices))));
    let end = move |device: Device| {
        news.set(None);
        task.run(api::sign_out_device(device.id), move |()| {
            list.update(|list| {
                if let Some(list) = list {
                    list.retain(|other| other.id != device.id);
                }
            });
            news.set(Some(format!("{} signed out.", device.name)));
        });
    };
    let end_all = move |_| task.run(api::sign_out_everywhere(), |()| api::load("/"));
    let row = move |device: Device| {
        let label = format!("Sign out {}", device.name);
        let used = api::date(&device.last_used_at);
        let (name, current) = (device.name.clone(), device.current);
        view! {
            <li>
                <span>
                    {name}
                    <span class="note">
                        {if current { "This device".into() } else { format!("Last used {used}") }}
                    </span>
                </span>
                {(!current)
                    .then(|| {
                        view! {
                            <button
                                class="quiet"
                                aria-label=label
                                disabled=move || task.waits()
                                on:click=move |_| end(device.clone())
                            >
                                "Sign out"
                            </button>
                        }
                    })}
            </li>
        }
    };
    view! {
        <section class="card" aria-labelledby="devices-title">
            <h2 id="devices-title">"Signed-in devices"</h2>
            <Show
                when=move || list.with(Option::is_some)
                fallback=move || {
                    view! { <p>{move || task.trouble.with(Option::is_none).then_some("Loading…")}</p> }
                }
            >
                <ul class="rows">
                    <For
                        each=move || list.get().unwrap_or_default()
                        key=|device| device.id
                        children=row
                    />
                </ul>
            </Show>
            <p role="status">{news}</p>
            <Trouble task/>
            <button class="quiet" disabled=move || task.waits() on:click=end_all>
                "Sign out of every device"
            </button>
        </section>
    }
}

#[component]
fn Delete() -> impl IntoView {
    let task = Task::new();
    let delete = move |_| task.run(api::delete_account(), |()| api::load("/goodbye"));
    let stale = move || {
        task.trouble.with(|problem| {
            problem
                .as_ref()
                .is_some_and(|problem| problem.code == ErrorCode::FreshSignInNeeded)
        })
    };
    let leaving = Task::new();
    // This page then asks them to sign in.
    let sign_in_again = move |_| leaving.run(api::sign_out(), |()| api::reload());
    view! {
        <section class="card" aria-labelledby="delete-title">
            <h2 id="delete-title">"Delete account"</h2>
            <details>
                <summary>"What deleting does"</summary>
                <p>
                    "This permanently removes your display name, your ways to sign in, and \
                     everything saved in your account: sessions, rules packs and scripts. \
                     Nobody can bring it back."
                </p>
                <p>"You need to have signed in within the last 10 minutes."</p>
                <button class="danger" disabled=move || task.waits() on:click=delete>
                    "Delete my account for good"
                </button>
                <Trouble task/>
                <Show when=stale>
                    <p>"Sign in again, then come back to this page."</p>
                    <button class="quiet" disabled=move || leaving.waits() on:click=sign_in_again>
                        "Sign in again"
                    </button>
                    <Trouble task=leaving/>
                </Show>
            </details>
        </section>
    }
}
