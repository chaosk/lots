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
