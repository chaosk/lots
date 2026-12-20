//! Fields that show what the server confirmed. When it refuses a change, they
//! go back.

use leptos::html::{self, Input};
use leptos::prelude::*;

use super::desk::Desk;

/// Values with their names.
pub type Options = Vec<(String, String)>;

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
