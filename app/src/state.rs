//! What the server already knew when it drew the page. It is written into the
//! page, so the browser starts from exactly the same facts.

use lots_types::{Me, MethodKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageState {
    pub me: Option<Me>,
    pub ways: WaysIn,
    /// What the site calls itself.
    #[serde(default)]
    pub name: String,
    /// The trace the page was drawn in, so that a panic in the browser can be
    /// reported in it. Only there when the server sends traces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<String>,
    /// What a session's link shows in chat apps, which read the page signed
    /// out. Only in the page's head, never in its state.
    #[serde(skip)]
    pub preview: Option<lots_types::sessions::LinkPreview>,
}

/// How people get in here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaysIn {
    pub email: bool,
    pub discord: bool,
    /// Without signing in.
    pub guests: bool,
    /// An admin has paused sign-ups, so only those with an account get in. Only
    /// known on pages drawn for someone signed out.
    #[serde(default)]
    pub sign_ups_paused: bool,
}

impl WaysIn {
    /// Whether someone with this method can still sign in with it.
    pub fn takes(self, kind: MethodKind) -> bool {
        match kind {
            MethodKind::Email => self.email,
            MethodKind::Discord => self.discord,
        }
    }
}

/// Where browsers get sound and pictures, on a server with voice. The page's policy
/// has to allow it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceAddress(pub Option<String>);

/// The id of the element that holds it.
pub const ELEMENT: &str = "lots-state";

/// The state as JSON for a `<script>` element. Every `<` is escaped, so a
/// display name can't close the element and add one of its own.
pub fn written() -> String {
    serde_json::to_string(&read())
        .unwrap_or_default()
        .replace('<', "\\u003c")
}

/// Left on the request by the server.
#[cfg(feature = "ssr")]
pub fn read() -> PageState {
    use leptos::prelude::use_context;
    use_context::<axum::http::request::Parts>()
        .and_then(|parts| parts.extensions.get::<PageState>().cloned())
        .unwrap_or_default()
}

#[cfg(all(feature = "hydrate", not(feature = "ssr")))]
pub fn read() -> PageState {
    leptos::prelude::document()
        .get_element_by_id(ELEMENT)
        .and_then(|element| element.text_content())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

#[cfg(not(any(feature = "ssr", feature = "hydrate")))]
pub fn read() -> PageState {
    PageState::default()
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use leptos::prelude::{Owner, provide_context};

    #[test]
    fn a_display_name_cannot_break_out_of_the_page() {
        let state = PageState {
            me: Some(Me {
                id: Default::default(),
                display_name: Some("</script><script>alert(1)</script>".into()),
                pronouns: None,
                admin: false,
                guest: true,
                methods: Vec::new(),
                picture: None,
            }),
            ways: WaysIn {
                guests: true,
                ..WaysIn::default()
            },
            name: "</script>".into(),
            trace: None,
            preview: None,
        };
        let (mut parts, ()) = axum::http::Request::new(()).into_parts();
        parts.extensions.insert(state.clone());
        Owner::new().with(|| {
            provide_context(parts);
            let text = written();
            assert!(!text.contains('<'), "{text}");
            assert_eq!(serde_json::from_str::<PageState>(&text).unwrap(), state);
        });
    }
}
