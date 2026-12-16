//! The room itself: its code, and the link that others need.

use leptos::prelude::*;

use super::desk::Desk;
use super::dialogs::Ask;

/// Nothing at the top of the screen gives the code away, because others may be
/// looking. It is only shown here.
#[component]
pub fn About() -> impl IntoView {
    let desk: Desk = expect_context();
    let code = StoredValue::new(desk.link.code());
    let copied = RwSignal::new(None::<bool>);
    // What was said about copying is over once it closes.
    let close = move || {
        copied.set(None);
        desk.about.set(false);
    };
    let copy = move |_| {
        let origin = window().location().origin().unwrap_or_default();
        let link = format!("{origin}/rooms/{}", code.get_value());
        // Some browsers only allow this during the click itself.
        let clipboard = window().navigator().clipboard();
        // It is missing on pages that are neither https nor on this computer.
        let copying = (!clipboard.is_undefined()).then(|| clipboard.write_text(&link));
        leptos::task::spawn_local(async move {
            let done = match copying {
                Some(copying) => wasm_bindgen_futures::JsFuture::from(copying).await.is_ok(),
                None => false,
            };
            copied.try_set(Some(done));
        });
    };
    let said = move || {
        copied.get().map(|done| match done {
            true => "Link copied.",
            false => "That didn't work. Copy it from the address bar.",
        })
    };
    view! {
        <Ask open=desk.about close=move |()| close() label="This room">
            <h2>"This room"</h2>
            <p>"Code: " <strong class="code">{code.get_value()}</strong></p>
            <p class="note" role="status">{said}</p>
            <div class="actions">
                <button type="button" on:click=copy>"Copy link"</button>
                <button type="button" class="quiet" on:click=move |_| close()>"Close"</button>
            </div>
        </Ask>
    }
}
