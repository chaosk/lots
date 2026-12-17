//! Panels slide away when they close. The panel itself is gone at once, so that
//! the circle can have its place. What slides is a copy that nobody can use.

use std::time::Duration;

use leptos::html::ElementType;
use leptos::prelude::*;
use leptos::web_sys::HtmlElement;
use wasm_bindgen::JsCast;

/// As long as the styles say.
const TAKES: Duration = Duration::from_millis(250);

/// Call this where a panel is drawn. Once that is undone and it `goes`, its copy
/// slides away. What is beside it can follow: for as long as that takes, the
/// element it was in has the class `shut`, and `--away` is how wide it was.
pub fn away<E>(panel: NodeRef<E>, goes: impl Fn() -> bool + Send + Sync + 'static)
where
    E: ElementType,
    E::Output: JsCast + Clone + 'static,
{
    on_cleanup(move || {
        let panel = panel.try_get_untracked().flatten();
        let panel = panel.and_then(|panel| panel.dyn_into::<HtmlElement>().ok());
        if let Some(panel) = panel.filter(|_| goes()) {
            let _ = leave(&panel);
        }
    });
}

fn leave(panel: &HtmlElement) -> Option<()> {
    let drawn = window().get_computed_style(panel).ok()??;
    // It didn't slide in either, such as for people who want less movement.
    if drawn.get_property_value("animation-name").ok()? == "none" {
        return None;
    }
    let around = panel.parent_element()?.dyn_into::<HtmlElement>().ok()?;
    let frame = panel.get_bounding_client_rect();
    let copy = panel.clone_node_with_deep(true).ok()?;
    let copy = copy.dyn_into::<HtmlElement>().ok()?;
    copy.class_list().add_1("ghost").ok()?;
    copy.set_attribute("aria-hidden", "true").ok()?;
    copy.set_attribute("inert", "").ok()?;
    for (side, length) in [
        ("left", frame.left()),
        ("top", frame.top()),
        ("width", frame.width()),
        ("height", frame.height()),
    ] {
        let length = format!("{length:.1}px");
        copy.style().set_property(side, &length).ok()?;
    }
    around.append_child(&copy).ok()?;
    copy.set_scroll_top(panel.scroll_top());
    let width = format!("{:.1}px", frame.width());
    around.style().set_property("--away", &width).ok()?;
    around.class_list().add_1("shut").ok()?;
    set_timeout(
        move || {
            copy.remove();
            let _ = around.class_list().remove_1("shut");
        },
        TAKES,
    );
    Some(())
}
