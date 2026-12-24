use leptos::html::Input;
use leptos::prelude::*;
use leptos_meta::Title;
use lots_types::sessions::game::PACE_MS;
use lots_types::sessions::{Preferences, VoteSettings};
use lots_types::{
    DISPLAY_NAME_MAX, Device, ErrorCode, MethodKind, PRONOUNS_MAX, SignInMethod,
    clean_display_name, clean_pronouns,
};

use super::{ForMembers, ReturnTrouble, Task, Trouble, typed};
use crate::{Person, WaysIn, api};

/// A member's own account.
#[component]
pub fn AccountPage() -> impl IntoView {
    let Person(person) = expect_context();
    let guest = move || person.with(|me| me.as_ref().is_some_and(|me| me.guest));
    view! {
        <ForMembers>
            <Title text=crate::titled("Your account")/>
            <div class="stack">
                <h1>"Your account"</h1>
                <ReturnTrouble/>
                <Profile/>
                <Picture/>
                <InGame/>
                <Show
                    when=guest
                    fallback=|| {
                        view! {
                            <Methods/>
                            <Devices/>
                            <Delete/>
                        }
                    }
                >
                    <EndGuest/>
                </Show>
            </div>
        </ForMembers>
    }
}

/// What other players see.
#[component]
fn Profile() -> impl IntoView {
    view! {
        <section class="card" aria-labelledby="profile-title">
            <h2 id="profile-title">"Profile"</h2>
            <ProfileForm/>
        </section>
    }
}

/// The name and pronouns, here and in a game's settings.
#[component]
pub(crate) fn ProfileForm() -> impl IntoView {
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
    }
}

/// Shown in their square while their camera is off, and at night.
#[component]
fn Picture() -> impl IntoView {
    view! {
        <section class="card" aria-labelledby="picture-title">
            <h2 id="picture-title">"Picture"</h2>
            <PictureChooser/>
        </section>
    }
}

/// Choosing a picture, or taking it away, here and in a game's settings.
#[component]
pub(crate) fn PictureChooser() -> impl IntoView {
    let Person(person) = expect_context();
    let task = Task::new();
    let preview = RwSignal::new(None::<String>);
    let current = Memo::new(move |_| {
        person.with(|me| {
            let me = me.as_ref()?;
            Some(api::picture_path(me.id, me.picture?))
        })
    });
    let shown = move || preview.get().or_else(|| current.get());
    let changed = move |changed: Option<i64>| {
        person.update(|me| {
            if let Some(me) = me {
                me.picture = changed;
            }
        });
    };
    let picked = move |event: leptos::ev::Event| {
        #[cfg(feature = "hydrate")]
        {
            use leptos::web_sys::HtmlInputElement;
            let field: HtmlInputElement = event_target(&event);
            let Some(file) = field.files().and_then(|files| files.get(0)) else {
                return;
            };
            field.set_value("");
            leptos::task::spawn_local(async move {
                match squared(file).await {
                    Some((shown, bytes)) => {
                        preview.set(Some(shown));
                        task.run(api::set_picture(bytes), move |()| {
                            changed(Some(js_sys::Date::now() as i64));
                        });
                    }
                    None => task.refuse("That picture can't be read. Try a PNG or JPEG photo."),
                }
            });
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = (event, changed);
    };
    let remove = move |_| {
        task.run(api::remove_picture(), move |()| {
            preview.set(None);
            changed(None);
        });
    };
    view! {
            <p class="note">
                "Others see it in your square while your camera is off, and at night."
            </p>
            <div class="own-picture">
                {move || match shown() {
                    Some(src) => view! { <img src=src alt="Your picture"/> }.into_any(),
                    None => view! { <span class="none">"No picture"</span> }.into_any(),
                }}
                <label class="button quiet file" class:waits=move || task.waits()>
                    "Choose a picture"
                    <input type="file" accept="image/*" on:change=picked/>
                </label>
                <Show when=move || shown().is_some()>
                    <button type="button" class="quiet" on:click=remove disabled=move || task.waits()>
                        "Remove it"
                    </button>
                </Show>
            </div>
            <Trouble task/>
    }
}

/// What the board does in every game, as the account keeps it. Which key does
/// what is chosen in a game; how it looks and sounds stays with each browser.
#[component]
fn InGame() -> impl IntoView {
    let (task, voting) = (Task::new(), Task::new());
    let chosen = RwSignal::new(None::<Preferences>);
    let pace = RwSignal::new(None::<VoteSettings>);
    Effect::new(move |_| {
        task.run_latest(api::preferences(), move |kept| {
            chosen.set(Some(kept.unwrap_or_default()));
        });
        voting.run_latest(api::vote_settings(), move |kept| pace.set(Some(kept)));
    });
    // A whole change at a time, and one at a time, so that they arrive in order.
    let choose = move |with: fn(&mut Preferences, bool), on: bool| {
        let Some(mut new) = chosen.get_untracked() else {
            return;
        };
        with(&mut new, on);
        chosen.set(Some(new.clone()));
        task.run(api::change_preferences(new), move |saved| {
            chosen.set(Some(saved))
        });
    };
    let change_pace = move |with: &dyn Fn(&mut VoteSettings)| {
        let Some(mut new) = pace.get_untracked() else {
            return;
        };
        with(&mut new);
        pace.set(Some(new));
        voting.run(api::change_vote_settings(new), move |saved| {
            pace.set(Some(saved))
        });
    };
    // Off, and not to be changed, without what it needs; what was chosen is kept.
    let switch = move |name: &'static str,
                       of: fn(&Preferences) -> bool,
                       set: fn(&mut Preferences, bool),
                       needs: fn(&Preferences) -> bool| {
        let usable = move || chosen.with(|now| now.as_ref().is_some_and(needs));
        view! {
            <label class="setting">
                <span>{name}</span>
                <input
                    type="checkbox"
                    disabled=move || !usable() || task.waits()
                    prop:checked=move || usable() && chosen.with(|now| now.as_ref().is_some_and(of))
                    on:change=move |event| choose(set, event_target_checked(&event))
                />
            </label>
        }
    };
    let always = |_: &Preferences| true;
    // What the slider shows while it moves; saved once it is let go.
    let sliding = RwSignal::new(None::<u32>);
    let speed = move || {
        let kept = pace.with(|pace| pace.unwrap_or_default().per_seat_ms);
        sliding.get().unwrap_or(kept)
    };
    let each = move || format!("{} s for each player", f64::from(speed()) / 1000.0);
    view! {
        <section class="card" aria-labelledby="in-game-title">
            <h2 id="in-game-title">"In every game"</h2>
            <p class="note">"The same as in a game's settings, kept with your account."</p>
            <h3 class="heading">"Votes that you run"</h3>
            <div class="group">
                <label class="setting speed">
                    <span>"Speed of the pointer"</span>
                    <input
                        type="range"
                        min=PACE_MS.start().to_string()
                        max=PACE_MS.end().to_string()
                        step="100"
                        disabled=move || pace.with(Option::is_none) || voting.waits()
                        aria-valuetext=each
                        prop:value=move || speed().to_string()
                        on:input=move |event| sliding.set(event_target_value(&event).parse().ok())
                        on:change=move |event| {
                            if let Ok(ms) = event_target_value(&event).parse() {
                                change_pace(&|pace| pace.per_seat_ms = ms);
                            }
                            sliding.set(None);
                        }
                    />
                    <output>{each}</output>
                </label>
                <label class="setting">
                    <span>"Count down from 3 first"</span>
                    <input
                        type="checkbox"
                        disabled=move || pace.with(Option::is_none) || voting.waits()
                        prop:checked=move || pace.with(|pace| pace.is_some_and(|pace| pace.countdown))
                        on:change=move |event| {
                            let on = event_target_checked(&event);
                            change_pace(&|pace| pace.countdown = on);
                        }
                    />
                </label>
            </div>
            <h3 class="heading">"The board"</h3>
            <div class="group">
                {switch("Night order beside each token", |now| now.night_numbers, |now, on| now.night_numbers = on, always)}
                {switch(
                    "Allow duplicate reminder tokens",
                    |now| now.duplicate_reminders,
                    |now, on| now.duplicate_reminders = on,
                    always,
                )}
                {switch("Show the bluffs tray", |now| now.show_bluffs, |now, on| now.show_bluffs = on, always)}
            </div>
            <h3 class="heading">"Hotkeys"</h3>
            <div class="group">
                {switch("Use hotkeys", |now| now.hotkeys, |now, on| now.hotkeys = on, always)}
                {switch("Show keys on buttons", |now| now.key_hints, |now, on| now.key_hints = on, |now| now.hotkeys)}
            </div>
            <p class="note">
                "Which key does what is chosen in a game's settings. Sizes, colours, sound and \
                 devices stay with each browser, and are set there too."
            </p>
            <Trouble task/>
            <Trouble task=voting/>
        </section>
    }
}

/// The middle of a picture, small and square, as it is shown and as it is sent.
#[cfg(feature = "hydrate")]
async fn squared(file: leptos::web_sys::File) -> Option<(String, Vec<u8>)> {
    use leptos::wasm_bindgen::JsCast;
    use leptos::web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageBitmap};

    const SIDE: u32 = 256;
    let bitmap = window().create_image_bitmap_with_blob(&file).ok()?;
    let bitmap: ImageBitmap = wasm_bindgen_futures::JsFuture::from(bitmap)
        .await
        .ok()?
        .dyn_into()
        .ok()?;
    let (width, height) = (f64::from(bitmap.width()), f64::from(bitmap.height()));
    let side = width.min(height);
    if side < 1.0 {
        return None;
    }
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(SIDE);
    canvas.set_height(SIDE);
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    let square = f64::from(SIDE);
    context
        .draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &bitmap,
            (width - side) / 2.0,
            (height - side) / 2.0,
            side,
            side,
            0.0,
            0.0,
            square,
            square,
        )
        .ok()?;
    bitmap.close();
    let url = canvas
        .to_data_url_with_type_and_encoder_options("image/jpeg", &0.85.into())
        .ok()?;
    let encoded = url.strip_prefix("data:image/jpeg;base64,")?;
    let binary = window().atob(encoded).ok()?;
    let bytes = binary
        .chars()
        .map(|one| u8::try_from(u32::from(one)).ok())
        .collect::<Option<_>>()?;
    Some((url, bytes))
}

#[component]
fn Methods() -> impl IntoView {
    let Person(person) = expect_context();
    let ways: WaysIn = expect_context();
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
        let id = method.id;
        let only = move || {
            let others = methods().into_iter().filter(|other| other.id != id);
            !others.into_iter().any(|other| ways.takes(other.kind))
        };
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
    let query = leptos_router::hooks::use_query_map();
    // Back from adding Discord, or just now.
    let stale = move || {
        let returned = query.with(|query| query.get("problem"));
        let returned = returned.and_then(|name| serde_json::from_value(name.into()).ok());
        let returned = returned == Some(ErrorCode::FreshSignInNeeded);
        returned || needs_sign_in(task) || needs_sign_in(adding)
    };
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
            <ul class="rows">
                <For each=methods key=|method| method.id children=row/>
            </ul>
            <p role="status">{news}</p>
            <Trouble task/>
            <Show when=move || ways.discord && !has_discord()>
                <a class="button quiet" rel="external" href="/auth/discord/link">
                    "Add Discord"
                </a>
            </Show>
            {ways
                .email
                .then(|| {
                    view! {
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
                    }
                })}
            <Show when=stale>
                <SignInAgain/>
            </Show>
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
    let stale = move || needs_sign_in(task);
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
                <button class="danger" disabled=move || task.waits() on:click=delete>
                    "Delete my account for good"
                </button>
                <Trouble task/>
                <Show when=stale>
                    <SignInAgain/>
                </Show>
            </details>
        </section>
    }
}

/// How a guest leaves. Nothing could bring them back, so this page says so.
#[component]
fn EndGuest() -> impl IntoView {
    let task = Task::new();
    let leave = move |_| task.run(api::sign_out(), |()| api::load("/"));
    view! {
        <section class="card" id="sign-out" aria-labelledby="sign-out-title">
            <h2 id="sign-out-title">"You're a guest"</h2>
            <p>
                "Only this browser knows you. Signing out, or not visiting for a day, deletes \
                 your name and everything you made here: sessions, rules packs and scripts. \
                 Nobody can bring it back."
            </p>
            <button class="danger" disabled=move || task.waits() on:click=leave>
                "Sign out and delete"
            </button>
            <Trouble task/>
        </section>
    }
}

/// Whether it was refused for want of a recent sign-in.
fn needs_sign_in(task: Task) -> bool {
    task.trouble.with(|problem| {
        problem
            .as_ref()
            .is_some_and(|problem| problem.code == ErrorCode::FreshSignInNeeded)
    })
}

/// For what needs a recent sign-in. This page then asks them to sign in.
#[component]
fn SignInAgain() -> impl IntoView {
    let leaving = Task::new();
    let sign_in_again = move |_| leaving.run(api::sign_out(), |()| api::reload());
    view! {
        <p>"Sign in again, then come back to this page."</p>
        <button class="quiet" disabled=move || leaving.waits() on:click=sign_in_again>
            "Sign in again"
        </button>
        <Trouble task=leaving/>
    }
}
