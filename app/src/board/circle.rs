//! The circle of seats: shown in any window, and rearranged by dragging with a
//! mouse, pen or finger. Everything dragging does is also in the seat's menu.

use leptos::ev::PointerEvent;
use leptos::html::{Div, Section};
use leptos::prelude::*;
use leptos::web_sys::{Element, HtmlElement, ResizeObserver};
use uuid::Uuid;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use super::geometry::{self, Landing, Point};
use super::link::Passing;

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
    /// How loud whoever sits there speaks, from 0 to 1.
    #[prop(into)]
    loud: Callback<Uuid, Memo<String>>,
    #[prop(into)] chosen: Signal<Option<Uuid>>,
    /// What else belongs to a seat and can be pressed on its own.
    #[prop(optional, into)]
    extras: Option<Callback<Uuid, AnyView>>,
    /// How many places from the top the hand of a vote has gone, on its way between
    /// seats too. It may be more than there are, after going around.
    #[prop(optional, into)]
    hand: Signal<Option<f64>>,
    /// The places that the two smaller hands stay at: who nominated, and whom.
    #[prop(optional, into)]
    parties: Signal<Option<(usize, usize)>>,
    /// Messages on their way from seat to seat.
    #[prop(into)]
    passing: Signal<Vec<Passing>>,
    /// The arrows of a pointing vote, from seat to seat.
    #[prop(optional, into)]
    arrows: Signal<Vec<(Uuid, Uuid)>>,
    /// Told how wide the tokens are.
    #[prop(optional)]
    measured: Option<RwSignal<f64>>,
    /// Whether every seat has a square for a picture too.
    #[prop(optional, into)]
    pictures: Signal<bool>,
    children: Children,
) -> impl IntoView {
    let ring = NodeRef::<Div>::new();
    let size = size_of(ring);
    let desk = use_context::<super::desk::Desk>();
    let layout = Memo::new(move |_| {
        let (width, height) = size.get();
        let scale = desk.map_or((1.0, 1.0), |desk| {
            desk.look.with(|look| {
                let scale = super::look::Look::scale;
                (scale(look.tokens), scale(look.pictures))
            })
        });
        geometry::lay_out_scaled(seats.with(Vec::len), width, height, pictures.get(), scale)
    });
    if let Some(measured) = measured {
        let token = Memo::new(move |_| layout.with(|layout| layout.token));
        // What follows it changes the page outside the circle, which has to wait
        // until the browser is done measuring.
        Effect::new(move |_| {
            let token = token.get();
            request_animation_frame(move || {
                let _ = measured.try_set(token);
            });
        });
    }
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
        // What `spot` comes from has to be read before it. The other way round, a
        // change that leaves `spot` as it was would go unnoticed.
        let from_centre = move || {
            let centre = layout.with(|layout| layout.centre);
            (spot.get(), centre)
        };
        // Towards the middle, where a seat's reminders have space.
        let inward = move |part: fn(Point) -> f64| {
            move || {
                let (at, centre) = from_centre();
                let away = (centre.x - at.x).hypot(centre.y - at.y).max(1.0);
                let towards = Point {
                    x: (centre.x - at.x) / away,
                    y: (centre.y - at.y) / away,
                };
                format!("{:.3}", part(towards))
            }
        };
        // The same, as an angle from pointing right, since CSS atan2() got some
        // corners of the circle the wrong way round.
        let angle = move || {
            let (at, centre) = from_centre();
            format!(
                "{:.1}deg",
                (centre.y - at.y).atan2(centre.x - at.x).to_degrees()
            )
        };
        // A popover goes beside the token, on the side away from the middle,
        // so that it doesn't cover the seat's reminder tokens. It hangs down
        // from seats at the top and stands up from those at the bottom.
        let outside = move || {
            let (at, centre) = from_centre();
            if at.x <= centre.x + 1.0 { "-1" } else { "1" }
        };
        let align = move || {
            let (at, centre) = from_centre();
            let height = (centre.y - at.y) / at.distance(centre).max(1.0);
            if height > 0.35 {
                "0"
            } else if height < -0.35 {
                "1"
            } else {
                "0.5"
            }
        };
        // Without space for the popover there, it takes the middle of the circle.
        let cramped = move || {
            let (at, centre) = from_centre();
            let token = layout.with(|layout| layout.token);
            let width = size.get().0;
            let beside = if at.x <= centre.x + 1.0 {
                at.x
            } else {
                width - at.x
            };
            beside - token / 2.0 < POPOVER_REM * rem()
        };
        let room = move || {
            let centre = layout.with(|layout| layout.centre);
            format!("{:.0}px", spot.get().distance(centre))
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
        // All in one, because setting `class` drops what `class:` has added.
        let classes = move || {
            let own = [
                ("dragged", dragged()),
                ("target", target()),
                ("chosen", chosen.get() == Some(id)),
                ("cramped", cramped()),
            ];
            let own = own.into_iter().filter(|(_, on)| *on).map(|(name, _)| name);
            let all = ["seat".to_string(), class.run(id)].into_iter();
            all.chain(own.map(String::from))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let loud = loud.run(id);
        view! {
            <div
                class=classes
                style:--loud=move || loud.get()
                style:left=move || from_middle(spot.get().x, size.get().0)
                style:top=move || from_middle(spot.get().y, size.get().1)
                style:--layer=layer
                style:--inward-x=inward(|point| point.x)
                style:--inward-y=inward(|point| point.y)
                style:--inward=angle
                style:--outside=outside
                style:--align=align
                style:--room=room
            >
                <span class="glow" aria-hidden="true"></span>
                <button
                    type="button"
                    class="token"
                    aria-label=move || label.run(id)
                    aria-pressed=move || (chosen.get() == Some(id)).to_string()
                    data-seat=id.to_string()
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
                {extras.map(|extras| extras.run(id))}
            </div>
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
    let pass = move |passing: Passing| {
        let spot = move |seat| {
            let place = place_of(seat)?;
            layout.with(|layout| layout.places.get(place).copied())
        };
        // Along a curve that bows out of the circle, from the edge of one token to
        // the edge of the other, under both.
        let path = move || {
            let (a, b) = (spot(passing.from)?, spot(passing.to)?);
            let (size, token) = (size.get(), layout.with(|layout| layout.token));
            let middle = Point {
                x: size.0 / 2.0,
                y: size.1 / 2.0,
            };
            Some(flight(a, b, middle, token * 0.45, size))
        };
        // One by one: the page may not be given a whole style.
        let envelope = NodeRef::<leptos::html::Span>::new();
        Effect::new(move |_| {
            let (Some(envelope), Some(path)) = (envelope.get(), path()) else {
                return;
            };
            let style = HtmlElement::style(&envelope);
            for (name, value) in path {
                let _ = style.set_property(&name, &value);
            }
        });
        view! {
            <span
                class="passing"
                aria-hidden="true"
                node_ref=envelope
                style:--size=format!("{:.2}", passing.size())
                style:--takes=format!("{}ms", passing.takes())
            >
                <svg viewBox="0 0 24 18">
                    <path d="M1.5 1.5h21v15h-21zM1.5 2l10.5 8L22.5 2"/>
                </svg>
            </span>
        }
    };
    // From the edge of one token to the edge of the other. At oneself, a ring.
    let arrow = move |(from, at): (Uuid, Uuid)| {
        let spot = move |seat| {
            let place = place_of(seat)?;
            layout.with(|layout| layout.places.get(place).copied())
        };
        let line = move || {
            let (a, b) = (spot(from).unwrap_or_default(), spot(at).unwrap_or_default());
            let gap = layout.with(|layout| layout.token) * 0.55;
            let (across, down) = (b.x - a.x, b.y - a.y);
            let length = across.hypot(down).max(1.0);
            let start = Point {
                x: a.x + across / length * gap,
                y: a.y + down / length * gap,
            };
            (
                start,
                (length - 2.0 * gap).max(0.0),
                down.atan2(across).to_degrees(),
            )
        };
        let start = move || {
            if from == at {
                spot(from).unwrap_or_default()
            } else {
                line().0
            }
        };
        view! {
            <span
                class="arrow"
                class:itself=from == at
                aria-hidden="true"
                style:--x=move || from_middle(start().x, size.get().0)
                style:--y=move || from_middle(start().y, size.get().1)
                style:--length=move || format!("{:.1}px", line().1)
                style:--angle=move || format!("{:.1}deg", line().2)
            ></span>
        }
    };
    let pointing = Memo::new(move |_| hand.get().is_some());
    let turned = move |places: f64| {
        let turn = places / seats.with(Vec::len).max(1) as f64;
        format!("rotate({:.2}deg)", turn * 360.0)
    };
    let party = move |which: fn((usize, usize)) -> usize| {
        move || turned(parties.get().map(which).unwrap_or_default() as f64)
    };
    // From the middle into the seats' tokens, up to the vote mark on them.
    let reach = move || {
        layout.with(|layout| {
            let top = layout
                .places
                .first()
                .map_or(0.0, |top| layout.centre.y - top.y);
            format!("{:.1}px", (top - layout.token * 0.28).max(0.0))
        })
    };
    view! {
        <div
            class="ring"
            class:editing=move || editing.get()
            class:pictured=move || layout.with(|layout| layout.pictures)
            node_ref=ring
            style:--token=move || format!("{:.1}px", layout.with(|layout| layout.token))
            style:--picture=move || {
                layout.with(|layout| layout.pictures.then(|| format!("{:.1}px", layout.picture)))
            }
        >
            <Show when=move || parties.with(Option::is_some)>
                <span
                    class="hand nominator"
                    style:height=reach
                    style:transform=party(|(who, _)| who)
                ></span>
                <span
                    class="hand nominee"
                    style:height=reach
                    style:transform=party(|(_, whom)| whom)
                ></span>
            </Show>
            <Show when=move || pointing.get()>
                <span
                    class="hand main"
                    style:height=reach
                    style:transform=move || turned(hand.get().unwrap_or_default())
                ></span>
            </Show>
            <div class="middle">{children()}</div>
            <Show when=move || size.get().0 != 0.0>
                <For each=move || seats.get() key=|id| *id children=seat/>
                <For each=move || passing.get() key=|passing| passing.id children=pass/>
                <For each=move || arrows.get() key=|arrow| *arrow children=arrow/>
            </Show>
            {move || {
                gap()
                    .map(|at| {
                        view! {
                            <span
                                class="gap"
                                style:left=from_middle(at.x, size.get().0)
                                style:top=from_middle(at.y, size.get().1)
                            ></span>
                        }
                    })
            }}
        </div>
    }
}

/// A place along one side of the circle's box, measured from its middle. What is
/// opened beside the circle moves the middle, and `slide` follows that for all.
/// How wide a seat's popover is beside its token, with the gap before it and a
/// little to spare, in rem. See `.popover` in the styles.
const POPOVER_REM: f64 = 16.0;

/// How many pixels a rem is.
fn rem() -> f64 {
    let root = document().document_element();
    let style = root.and_then(|root| window().get_computed_style(&root).ok().flatten());
    let size = style.and_then(|style| style.get_property_value("font-size").ok());
    let size = size.and_then(|size| size.trim_end_matches("px").parse().ok());
    size.unwrap_or(16.0)
}

/// How many points of its way an envelope goes through, after the first.
const STOPS: usize = 10;

/// The points of an envelope's way, as style properties: on a curve from the edge
/// of `a` to the edge of `b`, bowing away from `middle`, faster in the middle.
fn flight(a: Point, b: Point, middle: Point, edge: f64, size: (f64, f64)) -> Vec<(String, String)> {
    let (across, down) = (b.x - a.x, b.y - a.y);
    let length = across.hypot(down).max(1.0);
    let half = Point {
        x: f64::midpoint(a.x, b.x),
        y: f64::midpoint(a.y, b.y),
    };
    // Away from the middle of the circle, on whichever side that is.
    let (mut nx, mut ny) = (-down / length, across / length);
    if (half.x - middle.x) * nx + (half.y - middle.y) * ny < 0.0 {
        (nx, ny) = (-nx, -ny);
    }
    let bow = length * 0.35;
    let control = Point {
        x: half.x + nx * bow,
        y: half.y + ny * bow,
    };
    let toward = |from: Point| {
        let (x, y) = (control.x - from.x, control.y - from.y);
        let far = x.hypot(y).max(1.0);
        Point {
            x: from.x + x / far * edge,
            y: from.y + y / far * edge,
        }
    };
    let (start, end) = (toward(a), toward(b));
    let mut style = Vec::new();
    for stop in 0..=STOPS {
        let t = stop as f64 / STOPS as f64;
        let t = t * t * (3.0 - 2.0 * t);
        let u = 1.0 - t;
        let x = u * u * start.x + 2.0 * u * t * control.x + t * t * end.x;
        let y = u * u * start.y + 2.0 * u * t * control.y + t * t * end.y;
        // Away from the middle, so that it moves by `translate` and the browser
        // doesn't lay the page out again on each frame.
        let away = format!("{:.1}px {:.1}px", x - size.0 / 2.0, y - size.1 / 2.0);
        style.push((format!("--at{stop}"), away));
    }
    style
}

fn from_middle(at: f64, side: f64) -> String {
    format!("calc(50% + {:.1}px)", at - side / 2.0)
}

/// How far the circle is from its place, while it is on its way there.
fn on_the_way(ring: &HtmlElement) -> Point {
    let style = window().get_computed_style(ring).ok().flatten();
    let side = |side| {
        let length = style.as_ref()?.get_property_value(side).ok()?;
        length.trim_end_matches("px").parse().ok()
    };
    Point {
        x: side("left").unwrap_or_default(),
        y: side("top").unwrap_or_default(),
    }
}

/// Where the middle of the circle's place is on the page, and how big the window
/// is.
fn middle_of(ring: &HtmlElement) -> (Point, Point) {
    let off = on_the_way(ring);
    let middle = Point {
        x: f64::from(ring.offset_left()) + f64::from(ring.offset_width()) / 2.0 - off.x,
        y: f64::from(ring.offset_top()) + f64::from(ring.offset_height()) / 2.0 - off.y,
    };
    let side = |side: Result<JsValue, JsValue>| side.ok().and_then(|side| side.as_f64());
    let window = window();
    let window = Point {
        x: side(window.inner_width()).unwrap_or_default(),
        y: side(window.inner_height()).unwrap_or_default(),
    };
    (middle, window)
}

/// Lets the circle go from where it is seen now to its new place, which it
/// already has. It may still be on its way to the one before. This uses no
/// transform, because Safari can show the start again for a moment at the end.
fn slide(ring: &HtmlElement, before: Point, now: Point) {
    let by = Point {
        x: before.x - now.x,
        y: before.y - now.y,
    };
    shift(ring, by);
}

/// What is chosen from lies over the circle, as large as their space lets it be.
/// When that space changes, it goes from where and how large it was by moving and
/// scaling only what is drawn, so that its many tokens aren't drawn again on
/// every step of the way.
pub fn keep_up(picker: NodeRef<Section>) {
    let watching = StoredValue::new_local(None::<(ResizeObserver, Closure<dyn FnMut()>)>);
    Effect::new(move |_| {
        let Some(picker) = picker.get() else {
            return;
        };
        let followed = picker.clone();
        let follow = Closure::<dyn FnMut()>::new(move || follow(&followed));
        if let Ok(observer) = ResizeObserver::new(follow.as_ref().unchecked_ref()) {
            observer.observe(&picker);
            let before = watching.try_update_value(|held| held.replace((observer, follow)));
            if let Some((before, _)) = before.flatten() {
                before.disconnect();
            }
        }
    });
    on_cleanup(move || {
        if let Some((observer, _)) = watching.try_update_value(Option::take).flatten() {
            observer.disconnect();
        }
    });
}

/// The same, for the one over this circle, which may only have moved.
fn picker_over(ring: &HtmlElement) {
    let stage = ring.closest(".stage").ok().flatten();
    let picker = stage.and_then(|stage| stage.query_selector(".choosing-over .picker").ok());
    if let Some(picker) = picker
        .flatten()
        .and_then(|one| one.dyn_into::<HtmlElement>().ok())
    {
        follow(&picker);
    }
}

/// Where its middle is on the page, how wide it is, and how large the window is.
/// Its own movement isn't counted, as what is around it doesn't move.
fn follow(picker: &HtmlElement) {
    let Some(around) = picker.closest(".choosing-over").ok().flatten() else {
        return;
    };
    let around = around.get_bounding_client_rect();
    let (width, height) = (
        f64::from(picker.offset_width()),
        f64::from(picker.offset_height()),
    );
    let (_, window) = middle_of(picker);
    let now = [
        around.left() + f64::from(picker.offset_left()) + width / 2.0,
        around.top() + f64::from(picker.offset_top()) + height / 2.0,
        width,
        window.x,
        window.y,
    ];
    let was = picker.get_attribute("data-was").and_then(|was| {
        let mut parts = was.split(' ').filter_map(|part| part.parse::<f64>().ok());
        Some([
            parts.next()?,
            parts.next()?,
            parts.next()?,
            parts.next()?,
            parts.next()?,
        ])
    });
    let kept = now.map(|part| format!("{part:.1}")).join(" ");
    let _ = picker.set_attribute("data-was", &kept);
    // Someone who resizes the window is changing it themselves.
    let Some(was) = was.filter(|was| was[3..] == now[3..] && width > 0.0) else {
        return;
    };
    let by = (was[0] - now[0], was[1] - now[1]);
    let scale = was[2] / width;
    if by.0.abs() > 0.5 || by.1.abs() > 0.5 || (scale - 1.0).abs() > 0.005 {
        super::slide::grow_from(picker, by, scale);
    }
}

/// Puts something back by this much at once, to go from there to where it is.
fn shift(element: &HtmlElement, by: Point) {
    let off = on_the_way(element);
    let style = element.style();
    // At once, but the seats may go on changing their size.
    let _ = style.set_property("transition", "--token 0.25s");
    for (side, from) in [("left", by.x + off.x), ("top", by.y + off.y)] {
        let _ = style.set_property(side, &format!("{from:.1}px"));
    }
    // Reading this makes the browser start from there.
    let _ = element.offset_width();
    for name in ["transition", "left", "top"] {
        let _ = style.remove_property(name);
    }
}

/// How big the circle's box is, kept up to date. Zero until it is on the page.
fn size_of(element: NodeRef<Div>) -> ReadSignal<(f64, f64)> {
    let (size, set_size) = signal((0.0, 0.0));
    let watching = StoredValue::new_local(None::<(ResizeObserver, Closure<dyn FnMut()>)>);
    Effect::new(move |_| {
        let Some(element) = element.get() else {
            return;
        };
        let element: HtmlElement = element.into();
        let measured = element.clone();
        let mut last = None::<(Point, Point)>;
        let measure = Closure::<dyn FnMut()>::new(move || {
            let (middle, window) = middle_of(&measured);
            match last.replace((middle, window)) {
                // Nothing moves before it has been seen.
                None => {
                    let ring = measured.clone();
                    request_animation_frame(move || {
                        let _ = ring.class_list().add_1("moves");
                    });
                }
                // Someone who resizes the window is moving it themselves.
                Some((before, same)) if same == window && before.distance(middle) > 0.5 => {
                    slide(&measured, before, middle);
                }
                Some(_) => {}
            }
            picker_over(&measured);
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
            let before = watching.try_update_value(|held| held.replace((observer, measure)));
            if let Some((before, _)) = before.flatten() {
                before.disconnect();
            }
        }
    });
    on_cleanup(move || {
        if let Some((observer, _)) = watching.try_update_value(Option::take).flatten() {
            observer.disconnect();
        }
    });
    size
}
