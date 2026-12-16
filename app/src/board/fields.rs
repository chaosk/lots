//! Fields that show what the server confirmed. When it refuses a change, they
//! go back.

use leptos::html::{self, Input};
use leptos::prelude::*;

use super::desk::Desk;

/// Values with their names.
pub type Options = Vec<(String, String)>;

/// One of several values. `options` gives each value with its name, under a
/// heading or none.
#[component]
pub fn Select(
    #[prop(into)] value: Signal<String>,
    #[prop(into)] change: Callback<String>,
    #[prop(into)] options: Signal<Options>,
    /// More options, in groups.
    #[prop(optional, into)]
    groups: Signal<Vec<(String, Options)>>,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let field = NodeRef::<html::Select>::new();
    Effect::new(move |_| {
        let value = value.get();
        desk.link.refusals.track();
        if let Some(field) = field.get() {
            field.set_value(&value);
        }
    });
    let option = move |(id, name): (String, String)| {
        // New options arrive after the value.
        let selected = value.with_untracked(|value| *value == id);
        view! { <option value=id selected=selected>{name}</option> }
    };
    view! {
        <select
            node_ref=field
            aria-label=label
            on:change=move |event| change.run(event_target_value(&event))
        >
            {move || options.get().into_iter().map(option).collect_view()}
            {move || {
                groups
                    .get()
                    .into_iter()
                    .map(|(name, options)| {
                        let options = options.into_iter().map(option).collect_view();
                        view! { <optgroup label=name>{options}</optgroup> }
                    })
                    .collect_view()
            }}
        </select>
    }
}

/// Does something with one of several values, then is ready to do it again.
///
/// A pointer picks one value, but a keyboard may step through several on its
/// way, so it has to confirm.
#[component]
pub fn Choose(
    prompt: &'static str,
    #[prop(into)] options: Signal<Options>,
    #[prop(into)] choose: Callback<String>,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let field = NodeRef::<html::Select>::new();
    let stepping = StoredValue::new(false);
    let held = RwSignal::new(false);
    let act = move || {
        held.set(false);
        let Some(field) = field.get_untracked() else {
            return;
        };
        let value = field.value();
        field.set_value("");
        if !value.is_empty() {
            choose.run(value);
        }
    };
    let changed = move |_| {
        if stepping.get_value() {
            held.set(true);
        } else {
            act();
        }
    };
    let pressed = move |event: leptos::ev::KeyboardEvent| {
        stepping.set_value(true);
        if event.key() == "Enter" && held.get_untracked() {
            event.prevent_default();
            act();
        }
    };
    view! {
        <span class="choose">
            <select
                node_ref=field
                aria-label=label
                on:pointerdown=move |_| stepping.set_value(false)
                on:keydown=pressed
                on:change=changed
            >
                <option value="">{prompt}</option>
                {move || {
                    options
                        .get()
                        .into_iter()
                        .map(|(id, name)| view! { <option value=id>{name}</option> })
                        .collect_view()
                }}
            </select>
            <Show when=move || held.get()>
                <button type="button" on:click=move |_| act()>"OK"</button>
            </Show>
        </span>
    }
}

#[component]
pub fn Check(
    #[prop(into)] checked: Signal<bool>,
    #[prop(into)] change: Callback<bool>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let field = NodeRef::<Input>::new();
    Effect::new(move |_| {
        let checked = checked.get();
        desk.link.refusals.track();
        if let Some(field) = field.get() {
            field.set_checked(checked);
        }
    });
    view! {
        <input
            type="checkbox"
            node_ref=field
            on:change=move |event| change.run(event_target_checked(&event))
        />
    }
}

/// People as options.
pub fn options(people: Vec<(uuid::Uuid, String)>) -> Options {
    people
        .into_iter()
        .map(|(id, name)| (id.to_string(), name))
        .collect()
}

/// An option for "nothing", then the others.
pub fn with_none(none: &str, others: Options) -> Options {
    let mut all = vec![(String::new(), none.to_string())];
    all.extend(others);
    all
}
