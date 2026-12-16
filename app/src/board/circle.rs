//! The circle of seats: shown in any window, and rearranged by dragging with a
//! mouse, pen or finger. Everything dragging does is also in the seat's menu.

use leptos::ev::PointerEvent;
use leptos::html::Div;
use leptos::prelude::*;
use leptos::web_sys::{Element, HtmlElement, ResizeObserver};
use uuid::Uuid;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use super::geometry::{self, Landing, Point};

/// A press becomes a drag after moving this far.
const DRAG_AFTER: f64 = 6.0;

#[derive(Clone, Copy)]
struct Drag {
    seat: Uuid,
    pointer: i32,
    from: Point,
    now: Point,
    moving: bool,
}

/// Draws `seats` in a ring, each with what `face` gives for it, around
/// `children`. While `editing`, dropping one calls `land`.
#[component]
pub fn Circle(
    seats: Signal<Vec<Uuid>>,
    editing: Signal<bool>,
    #[prop(into)] pick: Callback<Uuid>,
    #[prop(into)] land: Callback<(Uuid, Landing)>,
    #[prop(into)] face: Callback<Uuid, AnyView>,
    /// How each seat is announced.
    #[prop(into)]
    label: Callback<Uuid, String>,
    #[prop(into)] name: Callback<Uuid, String>,
    #[prop(into)] class: Callback<Uuid, String>,
    #[prop(into)] chosen: Signal<Option<Uuid>>,
    /// The place of the seat that a hand points at. It may be more than there
    /// are, after going around.
    #[prop(optional, into)]
    hand: Signal<Option<usize>>,
    children: Children,
) -> impl IntoView {
    let ring = NodeRef::<Div>::new();
    let size = size_of(ring);
    let layout = Memo::new(move |_| {
        let (width, height) = size.get();
        geometry::lay_out(seats.with(Vec::len), width, height)
    });
    let drag = RwSignal::new(None::<Drag>);
    // A drag ends with a click on the seat, which must not also pick it.
    let just_dragged = StoredValue::new(false);
    let place_of = move |seat: Uuid| seats.with(|seats| seats.iter().position(|id| *id == seat));
    let landing = Memo::new(move |_| {
        let drag = drag.get().filter(|drag| drag.moving)?;
        let dragged = place_of(drag.seat)?;
        layout.with(|layout| layout.landing(dragged, drag.now))
    });
    // The place of the seat that the dragged one would sit after.
    let before = Memo::new(move |_| {
        let Some(Landing::Move(to)) = landing.get() else {
            return None;
        };
        let dragged = place_of(drag.get()?.seat)?;
        Some(if to > dragged {
            to
        } else {
            (to + seats.with(Vec::len) - 1) % seats.with(Vec::len)
        })
    });
    // What letting go would do, in words.
    let outcome = move || {
        let (how, place) = match landing.get()? {
            Landing::Swap(place) => ("Swap with", place),
            Landing::Move(_) => ("Sit after", before.get()?),
        };
        let other = seats.with(|seats| seats.get(place).copied())?;
        Some(format!("{how} {}", name.run(other)))
    };
    let inside = move |event: &PointerEvent| {
        let corner = ring
            .get_untracked()
            .map(|ring| ring.get_bounding_client_rect())
            .map_or((0.0, 0.0), |frame| (frame.left(), frame.top()));
        Point {
            x: f64::from(event.client_x()) - corner.0,
            y: f64::from(event.client_y()) - corner.1,
        }
    };
    // Switching editing off, such as when a vote opens, drops nothing.
    Effect::new(move |_| {
        if !editing.get() {
            drag.set(None);
        }
    });

    let seat = move |id: Uuid| {
        let down = move |event: PointerEvent| {
            just_dragged.set_value(false);
            if !editing.get_untracked() || !event.is_primary() || event.button() != 0 {
                return;
            }
            if let Some(element) = event
                .current_target()
                .and_then(|t| t.dyn_into::<Element>().ok())
            {
                let _ = element.set_pointer_capture(event.pointer_id());
            }
            let at = inside(&event);
            drag.set(Some(Drag {
                seat: id,
                pointer: event.pointer_id(),
                from: at,
                now: at,
                moving: false,
            }));
        };
        let ours = move |event: &PointerEvent| {
            drag.with_untracked(|drag| drag.is_some_and(|drag| drag.pointer == event.pointer_id()))
        };
        let moved = move |event: PointerEvent| {
            if !ours(&event) {
                return;
            }
            let at = inside(&event);
            drag.update(|drag| {
                if let Some(drag) = drag {
                    drag.now = at;
                    drag.moving |= (at.x - drag.from.x).hypot(at.y - drag.from.y) > DRAG_AFTER;
                }
            });
        };
        let up = move |event: PointerEvent| {
            if !ours(&event) {
                return;
            }
            just_dragged
                .set_value(drag.with_untracked(|drag| drag.is_some_and(|drag| drag.moving)));
            let landed = landing.get_untracked();
            drag.set(None);
            if let Some(landed) = landed {
                land.run((id, landed));
            }
        };
        let cancelled = move |event: PointerEvent| {
            if ours(&event) {
                drag.set(None);
            }
        };
        let click = move |_| {
            if !just_dragged.get_value() {
                pick.run(id);
            }
            just_dragged.set_value(false);
        };
        let dragged = move || {
            drag.with(|drag| {
                drag.as_ref()
                    .is_some_and(|drag| drag.moving && drag.seat == id)
            })
        };
        let spot = Memo::new(move |_| {
            if dragged() {
                return drag.get().map(|drag| drag.now).unwrap_or_default();
            }
            place_of(id)
                .and_then(|place| layout.with(|layout| layout.places.get(place).copied()))
                .unwrap_or_default()
        });
        // Towards the middle, where a seat's markers have session.
        let inward = move |part: fn(Point) -> f64| {
            move || {
                let (at, centre) = (spot.get(), layout.with(|layout| layout.centre));
                let away = (centre.x - at.x).hypot(centre.y - at.y).max(1.0);
                let towards = Point {
                    x: (centre.x - at.x) / away,
                    y: (centre.y - at.y) / away,
                };
                format!("{:.3}", part(towards))
            }
        };
        // Where seats are tight, the upper one's name goes over the lower seat.
        // Going up the left side, later seats are on top anyway.
        let layer = move || {
            let count = seats.with(Vec::len);
            place_of(id)
                .filter(|place| place * 2 < count)
                .map_or(0, |place| count - place)
                .to_string()
        };
        let target = move || matches!(landing.get(), Some(Landing::Swap(place)) if place_of(id) == Some(place));
        view! {
            <button
                type="button"
                class=move || format!("seat {}", class.run(id))
                class:dragged=dragged
                class:target=target
                class:chosen=move || chosen.get() == Some(id)
                aria-label=move || label.run(id)
                aria-pressed=move || (chosen.get() == Some(id)).to_string()
                data-seat=id.to_string()
                style:left=move || format!("{:.1}px", spot.get().x)
                style:top=move || format!("{:.1}px", spot.get().y)
                style:--layer=layer
                style:--inward-x=inward(|point| point.x)
                style:--inward-y=inward(|point| point.y)
                on:pointerdown=down
                on:pointermove=moved
                on:pointerup=up
                on:pointercancel=cancelled
                on:click=click
            >
                {face.run(id)}
                {move || {
                    dragged()
                        .then(outcome)
                        .flatten()
                        .map(|outcome| view! { <span class="outcome">{outcome}</span> })
                }}
            </button>
        }
    };
    // Where the dragged seat would be put, when that is between two others.
    let gap = move || {
        let before = before.get()?;
        layout.with(|layout| {
            let after = (before + 1) % layout.places.len();
            let (a, b) = (layout.places[before], layout.places[after]);
            Some(Point {
                x: f64::midpoint(a.x, b.x),
                y: f64::midpoint(a.y, b.y),
            })
        })
    };
    let pointing = Memo::new(move |_| hand.get().is_some());
    let turned = move || {
        let count = seats.with(Vec::len).max(1);
        let turn = hand.get().unwrap_or_default() as f64 / count as f64;
        format!("rotate({:.2}deg)", turn * 360.0)
    };
    // From the middle to where the seats begin.
    let reach = move || {
        layout.with(|layout| {
            let top = layout
                .places
                .first()
                .map_or(0.0, |top| layout.centre.y - top.y);
            format!("{:.1}px", (top - layout.token * 0.68).max(0.0))
        })
    };
    view! {
        <div
            class="ring"
            class:editing=move || editing.get()
            node_ref=ring
            style:--token=move || format!("{:.1}px", layout.with(|layout| layout.token))
        >
            <Show when=move || pointing.get()>
                <span class="hand" style:height=reach style:transform=turned></span>
            </Show>
            <div class="middle">{children()}</div>
            <Show when=move || size.get().0 != 0.0>
                <For each=move || seats.get() key=|id| *id children=seat/>
            </Show>
            {move || {
                gap()
                    .map(|at| {
                        view! {
                            <span
                                class="gap"
                                style:left=format!("{:.1}px", at.x)
                                style:top=format!("{:.1}px", at.y)
                            ></span>
                        }
                    })
            }}
        </div>
    }
}

/// How big an element is, kept up to date. Zero until it is on the page.
fn size_of(element: NodeRef<Div>) -> ReadSignal<(f64, f64)> {
    let (size, set_size) = signal((0.0, 0.0));
    let watching = StoredValue::new_local(None::<(ResizeObserver, Closure<dyn FnMut()>)>);
    Effect::new(move |_| {
        let Some(element) = element.get() else {
            return;
        };
        let element: HtmlElement = element.into();
        let measured = element.clone();
        let measure = Closure::<dyn FnMut()>::new(move || {
            let now = (
                f64::from(measured.client_width()),
                f64::from(measured.client_height()),
            );
            if size.try_get_untracked().is_some_and(|size| size != now) {
                set_size.set(now);
            }
        });
        if let Ok(observer) = ResizeObserver::new(measure.as_ref().unchecked_ref()) {
            observer.observe(&element);
            watching.set_value(Some((observer, measure)));
        }
    });
    on_cleanup(move || {
        if let Some((observer, _)) = watching.try_update_value(Option::take).flatten() {
            observer.disconnect();
        }
    });
    size
}
