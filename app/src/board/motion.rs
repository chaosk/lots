//! Things that open and close a little more gently than at once.

use std::time::Duration;

use leptos::prelude::*;

/// How long something takes to go. The styles have the same.
const GOING: Duration = Duration::from_millis(180);

/// Whether this person hasn't asked for less movement.
pub fn moves() -> bool {
    let still = window().match_media("(prefers-reduced-motion: reduce)");
    !still.ok().flatten().is_some_and(|query| query.matches())
}

/// Whether something is still on the screen: while it is open, and then for as
/// long as it takes to go.
pub fn linger(open: Signal<bool>) -> Memo<bool> {
    let held = RwSignal::new(open.get_untracked());
    Effect::new(move |_| {
        if open.get() {
            held.set(true);
        } else if moves() {
            set_timeout(
                move || {
                    if open.try_get_untracked() == Some(false) {
                        held.try_set(false);
                    }
                },
                GOING,
            );
        } else {
            held.set(false);
        }
    });
    Memo::new(move |_| open.get() || held.get())
}

/// The last thing there was, for what is still on its way out.
pub fn last<T: Clone + PartialEq + Send + Sync + 'static>(
    now: impl Fn() -> Option<T> + Send + Sync + 'static,
) -> Memo<Option<T>> {
    Memo::new(move |before: Option<&Option<T>>| now().or_else(|| before.cloned().flatten()))
}

/// Makes a change, and lets the browser move what changed from where it was to
/// where it is, where it can. Elements to follow have a `view-transition-name`.
pub fn transition(change: impl FnOnce() + 'static) {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen::prelude::*;
        let document = document();
        let start = js_sys::Reflect::get(&document, &"startViewTransition".into()).ok();
        let start = start.and_then(|start| start.dyn_into::<js_sys::Function>().ok());
        if let Some(start) = start.filter(|_| moves()) {
            let mut change = Some(change);
            let callback = Closure::once_into_js(move || {
                if let Some(change) = change.take() {
                    change();
                }
                // The page shows the change once the reactive system has drawn it.
                js_sys::Promise::new(&mut |done, _| {
                    let _ =
                        window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, 0);
                })
            });
            // Browsers that have it call it back, also when they skip the animation.
            let _ = start.call1(&document, &callback);
            return;
        }
    }
    change();
}
