//! What can be taken out of its place beside the circle: dragged out, moved,
//! resized, and put back with a button. Each browser remembers where. Narrow
//! screens have no space for it, so there everything stays in its place.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::ev::PointerEvent;
use leptos::portal::Portal;
use leptos::prelude::*;
use leptos::web_sys::Element;
use serde::{Deserialize, Serialize};

use super::art::{Icon, Small};

/// How far the pointer goes before a press becomes a drag, in pixels.
const DRAG: f64 = 6.0;
/// The smallest a window gets, one token wide for a column of bluffs, and how
/// much of it stays on the screen. See `.floating` in the styles.
const SMALLEST: (f64, f64) = (108.0, 90.0);
/// What people write and where they talk need room for a line to type in and
/// its button, also when they are taken out shut: the smallest they get, and
/// their size then.
const ROOMY: (f64, f64) = (240.0, 220.0);
const ROOMY_FIRST: (f64, f64) = (300.0, 240.0);
const KEPT_IN: f64 = 60.0;
/// Its size when it is taken out shut: one column, two tokens high.
const SHUT: (f64, f64) = (SMALLEST.0, SMALLEST.1 * 2.0);
/// Below this, as in the styles, there is one column and nothing floats.
const NARROW: &str = "(max-width: 62rem)";

/// Where a window is on the screen, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Place {
    /// Inside the screen, enough to take hold of again, and no smaller than
    /// `smallest`.
    fn kept_in(self, smallest: (f64, f64)) -> Self {
        let (wide, high) = screen();
        let width = self.width.clamp(smallest.0, wide.max(smallest.0));
        let height = self.height.clamp(smallest.1, high.max(smallest.1));
        Self {
            x: self.x.clamp(KEPT_IN - width, (wide - KEPT_IN).max(0.0)),
            y: self.y.clamp(0.0, (high - KEPT_IN).max(0.0)),
            width,
            height,
        }
    }
}

fn screen() -> (f64, f64) {
    let size = |value: Result<wasm_bindgen::JsValue, _>| {
        value.ok().and_then(|value| value.as_f64()).unwrap_or(800.0)
    };
    (size(window().inner_width()), size(window().inner_height()))
}

fn narrow() -> bool {
    let query = window().match_media(NARROW).ok().flatten();
    query.is_some_and(|query| query.matches())
}

/// One thing that can float.
#[derive(Clone, Copy)]
pub struct Float {
    place: RwSignal<Option<Place>>,
    narrow: RwSignal<bool>,
    key: &'static str,
    smallest: (f64, f64),
    /// Its size when it is taken out shut.
    first: (f64, f64),
    /// Whether the last press was a drag, so that its click does nothing.
    dragged: StoredValue<bool>,
}

impl Float {
    pub fn new(key: &'static str, smallest: (f64, f64), first: (f64, f64)) -> Self {
        let storage = window().local_storage().ok().flatten();
        let stored = storage.and_then(|storage| storage.get_item(&stored(key)).ok().flatten());
        let place = stored.and_then(|text| serde_json::from_str::<Place>(&text).ok());
        let narrow_now = RwSignal::new(narrow());
        let listening = window_event_listener(leptos::ev::resize, move |_| {
            narrow_now.try_set(narrow());
        });
        on_cleanup(move || listening.remove());
        Self {
            place: RwSignal::new(place.map(|place| place.kept_in(smallest))),
            narrow: narrow_now,
            key,
            smallest,
            first,
            dragged: StoredValue::new(false),
        }
    }

    /// Whether it is out of its place now.
    pub fn is_out(self) -> bool {
        self.place.with(Option::is_some) && !self.narrow.get()
    }

    pub fn put_back(self) {
        self.place.set(None);
        if let Some(storage) = window().local_storage().ok().flatten() {
            let _ = storage.remove_item(&stored(self.key));
        }
    }

    fn keep(self) {
        let Some(place) = self.place.get_untracked() else {
            return;
        };
        let storage = window().local_storage().ok().flatten();
        if let (Some(storage), Ok(text)) = (storage, serde_json::to_string(&place)) {
            let _ = storage.set_item(&stored(self.key), &text);
        }
    }

    /// Whether the click that ends a press should do nothing, because it was a drag.
    pub fn was_dragged(self) -> bool {
        let dragged = self.dragged.get_value();
        self.dragged.set_value(false);
        dragged
    }

    /// Takes it out once the pointer has gone far enough with `from`, which is
    /// where it is now, and then moves it along.
    pub fn drag_out(self, event: &PointerEvent, from: Option<Element>) {
        if event.button() != 0 || self.narrow.get_untracked() {
            return;
        }
        let start = self.place.get_untracked().or_else(|| {
            let rect = from?.get_bounding_client_rect();
            Some(Place {
                x: rect.left(),
                y: rect.top(),
                width: rect.width().max(self.first.0),
                height: rect.height().max(self.first.1),
            })
        });
        let Some(start) = start else {
            return;
        };
        self.dragged.set_value(false);
        follow(event, move |dx, dy, moving| {
            if !moving {
                // Only the click that ends this drag is ignored, also if it
                // lands somewhere else.
                set_timeout(
                    move || {
                        self.dragged.try_set_value(false);
                    },
                    std::time::Duration::ZERO,
                );
                return self.keep();
            }
            self.dragged.set_value(true);
            let place = Place {
                x: start.x + dx,
                y: start.y + dy,
                ..start
            };
            self.place.set(Some(place.kept_in(self.smallest)));
        });
    }

    fn resize(self, event: &PointerEvent) {
        let Some(start) = self.place.get_untracked() else {
            return;
        };
        event.stop_propagation();
        // Not the start of selecting text.
        event.prevent_default();
        follow(event, move |dx, dy, moving| {
            if !moving {
                return self.keep();
            }
            let place = Place {
                width: start.width + dx,
                height: start.height + dy,
                ..start
            };
            self.place.set(Some(place.kept_in(self.smallest)));
        });
    }
}

/// Whether the page's text can be selected, which it can't while something is
/// dragged or resized.
fn selecting(on: bool) {
    let root = document().document_element();
    if let Some(root) = root {
        let _ = if on {
            root.class_list().remove_1("dragging")
        } else {
            root.class_list().add_1("dragging")
        };
    }
}

fn stored(key: &str) -> String {
    format!("lots-float-{key}")
}

/// Follows the pointer from a press until it is let go. `to` gets how far it has
/// gone, once it has gone far enough, and then `false` when it is let go after a
/// drag.
fn follow(event: &PointerEvent, to: impl Fn(f64, f64, bool) + Clone + 'static) {
    let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
    // Not owned by what was pressed, which may be gone once it floats.
    let moved = Rc::new(Cell::new(false));
    let handles = Rc::new(RefCell::new(Vec::<WindowListenerHandle>::new()));
    let moving = {
        let (to, moved) = (to.clone(), Rc::clone(&moved));
        window_event_listener(leptos::ev::pointermove, move |event| {
            let (dx, dy) = (
                f64::from(event.client_x()) - x,
                f64::from(event.client_y()) - y,
            );
            if !moved.get() && dx.hypot(dy) < DRAG {
                return;
            }
            if !moved.get() {
                // Nothing on the page is selected on the way.
                selecting(false);
            }
            moved.set(true);
            event.prevent_default();
            to(dx, dy, true);
        })
    };
    let done = {
        let handles = Rc::clone(&handles);
        move || {
            if moved.get() {
                selecting(true);
                to(0.0, 0.0, false);
            }
            let all = std::mem::take(&mut *handles.borrow_mut());
            all.into_iter().for_each(WindowListenerHandle::remove);
        }
    };
    let letting_go = {
        let done = done.clone();
        window_event_listener(leptos::ev::pointerup, move |_| done())
    };
    let cancelled = window_event_listener(leptos::ev::pointercancel, move |_| done());
    *handles.borrow_mut() = vec![moving, letting_go, cancelled];
}

/// The window something floats in, over everything, with its name to take hold
/// of, a button to put it back, and a corner to resize it by.
#[component]
pub fn Floating(
    float: Float,
    #[prop(into)] title: Signal<String>,
    #[prop(optional, into)] class: String,
    /// Pressing the name without dragging it, as on its tray.
    #[prop(optional, into)]
    press: Option<Callback<()>>,
    /// Whether what is in it shows, or only its name.
    #[prop(optional, into)]
    open: Option<Signal<bool>>,
    children: ChildrenFn,
) -> impl IntoView {
    let children = StoredValue::new(children);
    let class = StoredValue::new(format!("floating {class}"));
    // In the board, so that what slides in beside the circle goes over it. The
    // board is there once this is.
    let board = RwSignal::new_local(None::<Element>);
    Effect::new(move |_| {
        board.set(document().query_selector(".board").ok().flatten());
    });
    let open = open.unwrap_or_else(|| Signal::stored(true));
    let place = move |pick: fn(&Place) -> f64| {
        move || {
            let place = float.place.get().unwrap_or(Place {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            });
            format!("{:.0}px", pick(&place))
        }
    };
    view! {
        <Show when=move || float.is_out() && board.with(Option::is_some)>
            <Portal mount=board.get().unwrap_or_else(|| document().body().map(Into::into).expect("a body"))>
                <div
                    class=class.get_value()
                    class:shut=move || !open.get()
                    style:left=place(|place| place.x)
                    style:top=place(|place| place.y)
                    style:width=place(|place| place.width)
                    style:height=place(|place| place.height)
                >
                    <header on:pointerdown=move |event| float.drag_out(&event, None)>
                        <button
                            type="button"
                            class="title"
                            aria-expanded=move || press.map(|_| open.get().to_string())
                            on:click=move |_| {
                                if !float.was_dragged()
                                    && let Some(press) = press
                                {
                                    press.run(());
                                }
                            }
                        >
                            {title}
                        </button>
                        <button
                            type="button"
                            class="quiet put-back"
                            aria-label=move || format!("Put {} back", title.get())
                            title="Put back in its place"
                            on:click=move |_| float.put_back()
                        >
                            <Small icon=Icon::Anticlockwise/>
                        </button>
                    </header>
                    <Show when=move || open.get()>
                        <div class="inside">{children.with_value(|children| children())}</div>
                        <span
                            class="resize"
                            aria-hidden="true"
                            on:pointerdown=move |event| float.resize(&event)
                        ></span>
                    </Show>
                </div>
            </Portal>
        </Show>
    }
}

/// Everything that can float, by name.
#[derive(Clone, Copy)]
pub struct Floats {
    pub bluffs: Float,
    pub mutators: Float,
    pub voices: Float,
    pub texts: Float,
    /// The chat's cameras, while they are small.
    pub gallery: Float,
}

impl Floats {
    pub fn new() -> Self {
        Self {
            bluffs: Float::new("bluffs", SMALLEST, SHUT),
            mutators: Float::new("mutators", SMALLEST, SHUT),
            voices: Float::new("rooms", ROOMY, ROOMY_FIRST),
            texts: Float::new("text", ROOMY, ROOMY_FIRST),
            gallery: Float::new("cameras", SMALLEST, SHUT),
        }
    }

    /// The one for a tray.
    pub fn tray(self, name: &str) -> Float {
        match name {
            "Bluffs" => self.bluffs,
            "Mutators" => self.mutators,
            "Rooms" => self.voices,
            _ => self.texts,
        }
    }
}
