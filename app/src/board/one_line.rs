//! On a wide screen, the bar at the top keeps to one line: when it would take
//! two, it does without the keys and some of its padding, as on a narrow screen.
//! Fonts differ in width from one computer to the next, so this is measured.

use leptos::html::Div;
use leptos::prelude::*;

pub fn keep(bar: NodeRef<Div>) {
    #[cfg(feature = "hydrate")]
    {
        use leptos::wasm_bindgen::{JsCast, closure::Closure};
        use leptos::web_sys::{Element, MutationObserver, MutationObserverInit, MutationRecord};

        type Refit = Closure<dyn FnMut(js_sys::Array)>;
        let watching = StoredValue::new_local(None::<(MutationObserver, Refit)>);
        Effect::new(move |_| {
            let Some(bar) = bar.get() else {
                return;
            };
            let bar: Element = bar.unchecked_into();
            fit(&bar);
            let fitted = bar.clone();
            // What is in it changes with the game; its own class isn't watched. The
            // timer ticks every second, always as wide.
            let refit = Closure::<dyn FnMut(js_sys::Array)>::new(move |records: js_sys::Array| {
                let ticks = |record: leptos::wasm_bindgen::JsValue| {
                    let record: MutationRecord = record.unchecked_into();
                    let target = record.target().and_then(|node| node.parent_element());
                    record.type_() == "characterData"
                        && target
                            .is_some_and(|at| at.closest("[role=timer]").ok().flatten().is_some())
                };
                if !records.iter().all(ticks) {
                    fit(&fitted);
                }
            });
            if let Ok(observer) = MutationObserver::new(refit.as_ref().unchecked_ref()) {
                let options = MutationObserverInit::new();
                options.set_child_list(true);
                options.set_subtree(true);
                options.set_character_data(true);
                if observer.observe_with_options(&bar, &options).is_ok() {
                    watching.set_value(Some((observer, refit)));
                }
            }
        });
        let resized = window_event_listener(leptos::ev::resize, move |_| {
            if let Some(bar) = bar.get_untracked() {
                fit(&bar.unchecked_into());
            }
        });
        on_cleanup(move || {
            resized.remove();
            if let Some((observer, _)) = watching.try_update_value(Option::take).flatten() {
                observer.disconnect();
            }
        });
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = bar;
}

/// Measured as it would be with everything, before it is drawn.
#[cfg(feature = "hydrate")]
fn fit(bar: &leptos::web_sys::Element) {
    let classes = bar.class_list();
    let _ = classes.remove_1("crowded");
    if wraps(bar) {
        let _ = classes.add_1("crowded");
    }
}

/// Whether any button shown is below the first line. What opens over the page
/// from it, such as a menu, isn't part of a line.
#[cfg(feature = "hydrate")]
fn wraps(bar: &leptos::web_sys::Element) -> bool {
    use leptos::wasm_bindgen::JsCast;
    let top = bar.get_bounding_client_rect().top();
    let Ok(buttons) = bar.query_selector_all("button") else {
        return false;
    };
    (0..buttons.length())
        .filter_map(|at| {
            buttons
                .item(at)?
                .dyn_into::<leptos::web_sys::Element>()
                .ok()
        })
        .filter(|button| !floats(bar, button))
        .map(|button| button.get_bounding_client_rect())
        .any(|place| place.width() > 0.0 && place.top() > top + 4.0)
}

/// Whether it, or what holds it inside the bar, is placed over the page.
#[cfg(feature = "hydrate")]
fn floats(bar: &leptos::web_sys::Element, button: &leptos::web_sys::Element) -> bool {
    let Some(window) = leptos::web_sys::window() else {
        return false;
    };
    let mut at = Some(button.clone());
    while let Some(element) = at {
        if &element == bar {
            return false;
        }
        let placed = window
            .get_computed_style(&element)
            .ok()
            .flatten()
            .and_then(|style| style.get_property_value("position").ok());
        if matches!(placed.as_deref(), Some("absolute" | "fixed")) {
            return true;
        }
        at = element.parent_element();
    }
    false
}
