//! What someone sees when they aren't in the session, or no longer, and why.

use leptos::prelude::*;

use super::link::{Link, Why};

#[component]
pub fn Out(link: Link) -> impl IntoView {
    let words = move || match link.why.get() {
        Why::NoSession => (
            "There's no session here",
            "Check the code. Sessions are deleted 15 minutes after their storyteller leaves."
                .into(),
        ),
        Why::KeptOut(why) => ("You can't enter this session", why),
        Why::Removed => (
            "You were removed from this session",
            "A storyteller removed you. They can also let you back in.".into(),
        ),
        Why::Deleted => (
            "This session is closed",
            "Its storyteller deleted it. Thanks for playing.".into(),
        ),
        Why::StorytellerGone => (
            "This session is closed",
            "No storyteller came back within 15 minutes, so the game ended.".into(),
        ),
        Why::OpenElsewhere => (
            "You have this session open elsewhere",
            "It is open in too many tabs or on too many devices. Close some of them, then load \
             this page again."
                .into(),
        ),
    };
    view! {
        <section class="card">
            <h1>{move || words().0}</h1>
            <p role="status">{move || words().1}</p>
            <p>
                <a class="button" href="/">
                    "Go to your sessions"
                </a>
            </p>
        </section>
    }
}
