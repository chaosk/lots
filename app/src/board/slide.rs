//! How what is beside the circle moves. Opening and closing settles the layout at
//! once, so that the circle has its place. Then everything goes there from where
//! it is drawn at that moment, however far it had come with something before.
//! What closes is gone at once too, and a copy that nobody can use takes its way.

use std::collections::BTreeMap;
use std::time::Duration;

use js_sys::{JSON, Reflect};
use leptos::html::ElementType;
use leptos::prelude::*;
use leptos::web_sys::{DomRect, Element, HtmlElement, ResizeObserver};
use wasm_bindgen::prelude::{Closure, wasm_bindgen};
use wasm_bindgen::{JsCast, JsValue};

use super::motion::moves;

// web-sys still calls these unstable, but every browser has them.
#[wasm_bindgen]
extern "C" {
    type Animated;
    #[wasm_bindgen(method)]
    fn animate(this: &Animated, steps: &JsValue, options: &JsValue) -> Animation;

    #[derive(Clone)]
    type Animation;
    #[wasm_bindgen(method)]
    fn pause(this: &Animation);
    #[wasm_bindgen(method)]
    fn cancel(this: &Animation);
    /// How far it has come, in milliseconds, or nothing once it is cancelled.
    #[wasm_bindgen(method, getter, js_name = currentTime)]
    fn time(this: &Animation) -> Option<f64>;
    #[wasm_bindgen(method, setter, js_name = currentTime)]
    fn set_time(this: &Animation, time: f64);
    #[wasm_bindgen(method, setter, js_name = startTime)]
    fn set_start(this: &Animation, start: &JsValue);
}

/// As long as the circle takes, which the styles say.
const TAKES: f64 = 250.0;

/// When it is surely over, as it begins with the next frame.
const OVER: Duration = Duration::from_millis(300);

/// Below this width panels are under each other, and nothing slides.
const NARROW: f64 = 992.0;

/// Between panels.
const GAP: f64 = 16.0;

/// How round a tray's corners are, which the styles say.
const CORNER: &str = "0.75rem";

/// What has a copy that moves once it closes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Panel {
    Side,
    Sheet,
    /// By its name.
    Tray(String),
}

/// A panel that has just closed.
struct Copy {
    panel: HtmlElement,
    /// How far it was drawn from its place.
    off: f64,
    /// What was scrolled in it, and how far. Copying loses that.
    scrolled: Vec<(Element, i32)>,
}

impl Copy {
    fn of(panel: &HtmlElement) -> Option<Self> {
        let drawn = window().get_computed_style(panel).ok().flatten();
        let off = drawn.and_then(|drawn| drawn.get_property_value("translate").ok());
        let off = off.and_then(|off| off.split("px").next()?.parse().ok());
        let copy = panel.clone_node_with_deep(true).ok()?;
        let copy = copy.dyn_into::<HtmlElement>().ok()?;
        let scrolled = all_in(panel)
            .zip(all_in(&copy))
            .map(|(from, to)| (to, from.scroll_top()))
            .filter(|(_, top)| *top > 0);
        let scrolled = scrolled.collect();
        copy.class_list().add_1("ghost").ok()?;
        copy.set_attribute("aria-hidden", "true").ok()?;
        copy.set_attribute("inert", "").ok()?;
        Some(Self {
            panel: copy,
            off: off.unwrap_or_default(),
            scrolled,
        })
    }

    fn put_into(&self, around: &Element) {
        let _ = around.append_child(&self.panel);
        for (element, top) in &self.scrolled {
            element.set_scroll_top(*top);
        }
    }
}

/// An element and everything in it.
fn all_in(element: &Element) -> impl Iterator<Item = Element> + use<> {
    let inside = element.get_elements_by_tag_name("*");
    let inside = (0..inside.length()).filter_map(move |at| inside.item(at));
    std::iter::once(element.clone()).chain(inside)
}

/// The edges of something on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Frame {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Frame {
    fn of(element: &Element) -> Self {
        Self::from(element.get_bounding_client_rect())
    }

    /// With each edge of one after the other.
    fn with(self, other: Self, each: impl Fn(f64, f64) -> f64) -> Self {
        Self {
            left: each(self.left, other.left),
            top: each(self.top, other.top),
            right: each(self.right, other.right),
            bottom: each(self.bottom, other.bottom),
        }
    }

    /// Where this was drawn, for something that has `now` as its place and is
    /// drawn at `drawn` on its way to it.
    fn on_the_way(self, drawn: Self, now: Self) -> Self {
        let off = drawn.with(now, |drawn, now| drawn - now);
        self.with(off, |edge, off| edge + off)
    }

    fn aside(self, by: f64) -> Self {
        Self {
            left: self.left + by,
            right: self.right + by,
            ..self
        }
    }

    fn down(self, by: f64) -> Self {
        Self {
            top: self.top + by,
            bottom: self.bottom + by,
            ..self
        }
    }

    /// Between its top and its bottom.
    fn middle(self) -> f64 {
        f64::midpoint(self.top, self.bottom)
    }

    fn differs(self, other: Self) -> bool {
        let off = self.with(other, |one, other| (one - other).abs());
        off.left.max(off.top).max(off.right).max(off.bottom) > 0.5
    }

    /// Its distance from the edges of something around it, as styles have it.
    fn inset(self, around: Self) -> String {
        format!(
            "{:.1}px {:.1}px {:.1}px {:.1}px",
            self.top - around.top,
            around.right - self.right,
            around.bottom - self.bottom,
            self.left - around.left,
        )
    }
}

impl From<DomRect> for Frame {
    fn from(rect: DomRect) -> Self {
        Self {
            left: rect.left(),
            top: rect.top(),
            right: rect.right(),
            bottom: rect.bottom(),
        }
    }
}

/// Where the parts of a tray are, from the left of all trays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Parts {
    card: Frame,
    name: Frame,
    inside: Option<Frame>,
}

/// Where everything is.
#[derive(Clone, Debug, Default, PartialEq)]
struct Places {
    side: Option<Frame>,
    rail: Option<Frame>,
    sheet: Option<Frame>,
    trays: Option<Frame>,
    /// Only the right end of the line below the circle, because its words change.
    line: Option<f64>,
    each: BTreeMap<String, Parts>,
}

struct Tray {
    name: String,
    whole: Element,
    card: Element,
    button: Element,
    inside: Option<Element>,
}

/// What is there now.
struct Found {
    board: Element,
    side: Option<Element>,
    rail: Option<Element>,
    sheet: Option<Element>,
    trays: Option<Element>,
    line: Option<Element>,
    each: Vec<Tray>,
}

impl Found {
    fn look() -> Option<Self> {
        let board = document().query_selector(".board").ok()??;
        let one = |what: &str| board.query_selector(what).ok().flatten();
        let mut each = Vec::new();
        let all = board.query_selector_all("[data-tray]").ok()?;
        for at in 0..all.length() {
            let whole = all.item(at)?.dyn_into::<Element>().ok()?;
            each.push(Tray {
                name: whole.get_attribute("data-tray")?,
                card: whole.query_selector(".shape").ok()??,
                button: whole.query_selector("button").ok()??,
                inside: whole.query_selector("section:not(.ghost)").ok()?,
                whole,
            });
        }
        Some(Self {
            side: one(":scope > .side:not(.ghost)"),
            rail: one(".rail"),
            sheet: one(".sheets:not(.ghost) > .sheet"),
            trays: one(".trays"),
            line: one(".stage > .standing"),
            each,
            board,
        })
    }

    fn places(&self) -> Places {
        let frame = |element: &Option<Element>| element.as_ref().map(Frame::of);
        let trays = frame(&self.trays);
        let from = -trays.unwrap_or_default().left;
        let each = self.each.iter().map(|tray| {
            let inside = tray.inside.as_ref();
            let parts = Parts {
                card: Frame::of(&tray.card).aside(from),
                name: Frame::of(&tray.button).aside(from),
                inside: inside.map(|inside| Frame::of(inside).aside(from)),
            };
            (tray.name.clone(), parts)
        });
        Places {
            side: frame(&self.side),
            rail: frame(&self.rail),
            sheet: frame(&self.sheet),
            line: frame(&self.line).map(|line| line.right),
            each: each.collect(),
            trays,
        }
    }
}

#[derive(Default)]
struct State {
    /// How big the window was.
    window: Option<(f64, f64)>,
    last: Places,
    moving: Vec<Animation>,
    closed: BTreeMap<Panel, Copy>,
    /// Copies on their way.
    leaving: BTreeMap<Panel, HtmlElement>,
    /// Counts how often something began to move.
    round: u32,
}

type Watching = (ResizeObserver, Closure<dyn FnMut()>);

#[derive(Clone, Copy)]
pub struct Slides {
    state: StoredValue<State, LocalStorage>,
    watching: StoredValue<Option<Watching>, LocalStorage>,
}

impl Slides {
    pub fn new() -> Self {
        let slides = Self {
            state: StoredValue::new_local(State::default()),
            watching: StoredValue::new_local(None),
        };
        // This comes after something has its new place, and before it is drawn.
        let settle = Closure::<dyn FnMut()>::new(move || {
            slides.state.try_update_value(|state| settle(slides, state));
        });
        if let Ok(observer) = ResizeObserver::new(settle.as_ref().unchecked_ref()) {
            slides.watching.set_value(Some((observer, settle)));
        }
        on_cleanup(move || {
            if let Some((observer, _)) = slides.watching.try_update_value(Option::take).flatten() {
                observer.disconnect();
            }
        });
        slides
    }

    /// Call this where something is drawn whose size changes when panels open
    /// or close.
    pub fn watch<E>(self, element: NodeRef<E>)
    where
        E: ElementType,
        E::Output: JsCast + Clone + 'static,
    {
        let watched = StoredValue::new_local(None::<Element>);
        Effect::new(move |_| {
            let element = element.get().and_then(|one| one.dyn_into::<Element>().ok());
            self.watching.with_value(|watching| {
                if let (Some((observer, _)), Some(element)) = (watching, &element) {
                    observer.observe(element);
                }
            });
            watched.set_value(element);
        });
        on_cleanup(move || {
            let element = watched.try_get_value().flatten();
            self.watching.try_with_value(|watching| {
                if let (Some((observer, _)), Some(element)) = (watching, &element) {
                    observer.unobserve(element);
                }
            });
        });
    }

    /// Call this where a panel is drawn. Once that is undone, a copy of it
    /// slides away, unless the panel is back by then.
    pub fn away<E>(self, panel: Panel, element: NodeRef<E>)
    where
        E: ElementType,
        E::Output: JsCast + Clone + 'static,
    {
        self.watch(element);
        on_cleanup(move || {
            let element = element.try_get_untracked().flatten();
            let element = element.and_then(|one| one.dyn_into::<HtmlElement>().ok());
            if let Some(copy) = element.filter(|_| may_move()).as_ref().and_then(Copy::of) {
                self.state.try_update_value(|state| {
                    state.closed.insert(panel.clone(), copy);
                });
            }
        });
    }
}

/// Not on narrow screens, or for people who want less movement.
fn may_move() -> bool {
    moves() && size().0 > NARROW
}

fn size() -> (f64, f64) {
    let length = |side: Result<JsValue, JsValue>| side.ok()?.as_f64();
    let window = window();
    (
        length(window.inner_width()).unwrap_or_default(),
        length(window.inner_height()).unwrap_or_default(),
    )
}

/// From one value of a style to another, which it keeps until this is cancelled.
/// If an animation ended by itself, Safari could show its start once more.
/// Unless it `waits`, it starts in this frame.
fn animate(element: &Element, style: &str, from: &str, to: &str, waits: bool) -> Option<Animation> {
    let steps = format!(r#"[{{"{style}":"{from}","easing":"ease"}},{{"{style}":"{to}"}}]"#);
    let steps = JSON::parse(&steps).ok()?;
    let options = format!(r#"{{"duration":{TAKES},"fill":"both"}}"#);
    let options = JSON::parse(&options).ok()?;
    let element = element.unchecked_ref::<Animated>();
    let animation = element.animate(&steps, &options);
    if !waits {
        // Else the browser starts it with the next frame, which shows it where it
        // was once more.
        if let Some(now) = timeline() {
            animation.set_start(&now);
        }
        return Some(animation);
    }
    // Drawing what has just opened can take longer than all of the way would. So it
    // waits at its start until that is done, and then everything goes at once.
    animation.pause();
    let waiting = animation.clone();
    request_animation_frame(move || {
        // Without a time it was cancelled, and this would bring it back.
        if waiting.time().is_some()
            && let Some(now) = timeline()
        {
            waiting.set_start(&now);
        }
    });
    Some(animation)
}

/// Lets something go from that far away and that much larger or smaller to where
/// it is, by moving and scaling only what is drawn.
pub fn grow_from(element: &Element, by: (f64, f64), scale: f64) {
    if !may_move() {
        return;
    }
    let from = format!("{:.1}px {:.1}px", by.0, by.1);
    let moving = [
        animate(element, "translate", &from, "0px 0px", true),
        animate(element, "scale", &format!("{scale:.4}"), "1", true),
    ];
    let moving: Vec<_> = moving.into_iter().flatten().collect();
    arrived(move || moving.iter().for_each(Animation::cancel));
}

/// The time that animations have in this frame.
fn timeline() -> Option<JsValue> {
    let now = ["timeline", "currentTime"]
        .iter()
        .try_fold(document().into(), |from: JsValue, name| {
            Reflect::get(&from, &JsValue::from_str(name))
        });
    now.ok().filter(|now| now.as_f64().is_some())
}

/// Does something once what begins to move now has arrived.
fn arrived(then: impl FnOnce() + 'static) {
    request_animation_frame(move || set_timeout(then, OVER));
}

fn across(by: f64) -> String {
    format!("{by:.1}px")
}

/// Puts a copy where its panel was.
fn place(copy: &HtmlElement, at: Frame) {
    for (side, length) in [
        ("left", at.left),
        ("top", at.top),
        ("width", at.right - at.left),
        ("height", at.bottom - at.top),
    ] {
        let _ = copy.style().set_property(side, &across(length));
    }
}

/// Lets a copy go from one value of each style to another, and then be gone.
fn leave(copy: &HtmlElement, styles: &[(&str, String, String)], waits: bool) {
    for (style, from, to) in styles {
        let property = if *style == "clipPath" {
            "clip-path"
        } else {
            style
        };
        let _ = copy.style().set_property(property, to);
        animate(copy, style, from, to, waits);
    }
    let copy = copy.clone();
    arrived(move || copy.remove());
}

fn settle(slides: Slides, state: &mut State) {
    let Some(found) = Found::look() else {
        return;
    };
    let drawn = found.places();
    let moving = std::mem::take(&mut state.moving);
    let times = moving.iter().map(Animation::time).collect::<Vec<_>>();
    // What was still on its way goes on from where it is drawn, at once. Waiting
    // for the next frame each time would keep it where it is when something
    // changes in every frame, such as a key pressed quickly on a slow computer.
    let under_way = times
        .iter()
        .any(|time| time.is_some_and(|time| time < TAKES));
    // Each of them ends where its element belongs.
    moving.iter().for_each(|one| one.set_time(TAKES));
    let now = found.places();
    if now == state.last && state.closed.is_empty() && state.window == Some(size()) {
        // Something else has changed, so they go on.
        for (animation, time) in moving.iter().zip(times) {
            animation.set_time(time.unwrap_or(TAKES));
        }
        state.moving = moving;
        return;
    }
    moving.iter().for_each(Animation::cancel);
    let last = std::mem::replace(&mut state.last, now.clone());
    let closed = std::mem::take(&mut state.closed);
    // Someone who resizes the window is moving things themselves. And nothing
    // moves before it has been seen.
    let size = size();
    if state.window.replace(size) != Some(size) || !may_move() {
        for (_, copy) in std::mem::take(&mut state.leaving) {
            copy.remove();
        }
        return;
    }
    let mut moves = Moves {
        found: &found,
        drawn,
        now,
        last,
        closed,
        state,
        under_way,
    };
    moves.sheets();
    moves.side();
    moves.trays();
    moves.line();
    let round = state.round.wrapping_add(1);
    state.round = round;
    arrived(move || {
        slides.state.try_update_value(|state| {
            if state.round != round {
                return;
            }
            let moved = std::mem::take(&mut state.moving);
            moved.iter().for_each(Animation::cancel);
            let trays = document().query_selector(".trays.sliding").ok().flatten();
            if let Some(trays) = trays {
                let _ = trays.class_list().remove_1("sliding");
            }
        });
    });
}

struct Moves<'a> {
    found: &'a Found,
    /// Where things were drawn a moment ago, counted from their new places.
    drawn: Places,
    now: Places,
    last: Places,
    closed: BTreeMap<Panel, Copy>,
    state: &'a mut State,
    /// Whether this starts again what was still on its way.
    under_way: bool,
}

impl Moves<'_> {
    fn go(&mut self, element: &Element, style: &str, from: &str, to: &str) {
        let waits = !self.under_way;
        self.state
            .moving
            .extend(animate(element, style, from, to, waits));
    }

    /// Where a copy that is still leaving was drawn, which makes space for what
    /// comes instead.
    fn take_back(&mut self, panel: &Panel) -> Option<Frame> {
        let copy = self.state.leaving.remove(panel)?;
        let at = copy.is_connected().then(|| Frame::of(&copy));
        copy.remove();
        at
    }

    /// A list on the right comes in with the tabs, which are on its edge.
    fn sheets(&mut self) {
        let (Some(last), Some(drawn), Some(now)) = (self.last.rail, self.drawn.rail, self.now.rail)
        else {
            return;
        };
        let from = last.on_the_way(drawn, now);
        let by = from.left - now.left;
        let closed = self.closed.remove(&Panel::Sheet);
        if self.last.sheet.is_none() && self.now.sheet.is_some() {
            self.take_back(&Panel::Sheet);
        }
        if by.abs() < 0.5 {
            return;
        }
        if let Some(rail) = self.found.rail.clone() {
            self.go(&rail, "translate", &across(by), "0px");
        }
        // A copy that is still leaving starts again with the tabs, on their edge.
        // Else it runs ahead of them when something beside the circle settles a
        // moment after it closed.
        let leaving = self.state.leaving.get(&Panel::Sheet).cloned();
        if closed.is_none()
            && let Some(copy) = leaving.filter(|copy| copy.is_connected())
            && let Some(base) = copy
                .style()
                .get_property_value("left")
                .ok()
                .and_then(|left| left.trim_end_matches("px").parse::<f64>().ok())
        {
            self.go(
                &copy,
                "translate",
                &across(from.right - base),
                &across(now.right - base),
            );
        }
        // One that is smaller than the one before is in its place already. But one that
        // opens while a larger one was still closing comes with the tabs, and so does
        // one still on its way with them when they start again.
        let on_its_way = matches!(
            (self.drawn.sheet, self.now.sheet),
            (Some(drawn), Some(now)) if (drawn.left - now.left).abs() > 0.5
        );
        let comes = by > 0.0 || self.last.sheet.is_none() || on_its_way;
        if let Some(sheet) = self.found.sheet.clone().filter(|_| comes) {
            self.go(&sheet, "translate", &across(by), "0px");
        }
        if let (Some(sheet), Some(last)) = (closed.filter(|_| by < 0.0), self.last.sheet) {
            self.take_back(&Panel::Sheet);
            let Some(around) = document().create_element("div").ok() else {
                return;
            };
            let around: HtmlElement = around.unchecked_into();
            let wide = last.right - last.left > 20.0 * GAP;
            around.set_class_name(if wide {
                "sheets wide ghost"
            } else {
                "sheets ghost"
            });
            let _ = sheet.panel.class_list().remove_1("ghost");
            place(&around, last.aside(drawn.left - now.left));
            let _ = self.found.board.append_child(&around);
            sheet.put_into(&around);
            let waits = !self.under_way;
            leave(&around, &[("translate", across(0.0), across(-by))], waits);
            self.state.leaving.insert(Panel::Sheet, around);
        }
    }

    /// The controls come from the left.
    fn side(&mut self) {
        let beyond = |at: Frame| at.left - at.right - GAP;
        if let (Some(side), Some(now)) = (self.found.side.clone(), self.now.side) {
            let from = match (self.last.side, self.drawn.side) {
                (Some(_), Some(drawn)) => drawn.left - now.left,
                _ => {
                    let copy = self.take_back(&Panel::Side);
                    copy.map_or(beyond(now), |copy| copy.left - now.left)
                }
            };
            if from.abs() > 0.5 {
                self.go(&side, "translate", &across(from), "0px");
            }
        } else if let (Some(side), Some(last)) = (self.closed.remove(&Panel::Side), self.last.side)
        {
            self.take_back(&Panel::Side);
            side.put_into(&self.found.board);
            let Copy { panel, off, .. } = side;
            place(&panel, last);
            let waits = !self.under_way;
            leave(
                &panel,
                &[("translate", across(off), across(beyond(last)))],
                waits,
            );
            self.state.leaving.insert(Panel::Side, panel);
        }
    }

    /// The line below the circle ends where the circle's space does.
    fn line(&mut self) {
        let ends = (self.last.line, self.drawn.line, self.now.line);
        let (Some(last), Some(drawn), Some(now)) = ends else {
            return;
        };
        // From where it was drawn, however far it had come.
        let by = last + (drawn - now) - now;
        if let Some(line) = self.found.line.clone().filter(|_| by.abs() > 0.5) {
            self.go(&line, "translate", &across(by), "0px");
        }
    }

    /// A tray grows out of its name and back into it, as one card. Those above
    /// and below make space at the same pace.
    fn trays(&mut self) {
        let (Some(trays), Some(now)) = (self.found.trays.clone(), self.now.trays) else {
            return;
        };
        if let (Some(last), Some(drawn)) = (self.last.trays, self.drawn.trays) {
            let by = last.on_the_way(drawn, now).left - now.left;
            if by.abs() > 0.5 {
                self.go(&trays, "translate", &across(by), "0px");
            }
        }
        // Otherwise a card that is still large would be cut off.
        let fits = trays.scroll_height() <= trays.client_height();
        let _ = trays.class_list().toggle_with_force("sliding", fits);
        let found = self.found;
        for tray in &found.each {
            self.tray(tray);
        }
    }

    fn tray(&mut self, tray: &Tray) -> Option<()> {
        let find = |places: &Places| places.each.get(&tray.name).copied();
        let (last, drawn, now) = (find(&self.last)?, find(&self.drawn)?, find(&self.now)?);
        let panel = Panel::Tray(tray.name.clone());
        let closed = self.closed.remove(&panel);
        let from = last.card.on_the_way(drawn.card, now.card);
        if !from.differs(now.card) {
            return None;
        }
        self.go(&tray.card, "inset", &from.inset(now.card), "0px");
        let name = last.name.on_the_way(drawn.name, now.name).middle();
        let down = |by: f64| format!("0px {by:.1}px");
        let off = name - now.name.middle();
        self.go(&tray.button, "translate", &down(off), &down(0.0));
        // What is in it stays beside the name, and shows as far as the card goes,
        // with its corners.
        let clip = |card: Frame, inside: Frame, off: f64| {
            format!("inset({} round {CORNER})", card.inset(inside.down(off)))
        };
        if let (Some(inside), Some(at)) = (&tray.inside, now.inside) {
            self.take_back(&panel);
            // One that stays open and only grows or shrinks, as when what is in it
            // changes, keeps that at the top of the card, and shows more of it as
            // the card grows. Moving it with the name would cut off its first lines.
            let height = |frame: Frame| frame.bottom - frame.top;
            // As drawn: something else may start it all again while it grows.
            let resized = last.inside.is_some() && (height(from) - height(now.card)).abs() > 0.5;
            let off = if resized {
                from.top - now.card.top
            } else {
                off
            };
            self.go(inside, "translate", &down(off), &down(0.0));
            let (first, last) = (clip(from, at, off), clip(now.card, at, 0.0));
            self.go(inside, "clipPath", &first, &last);
        } else if let (Some(closed), Some(at)) = (closed, last.inside) {
            self.take_back(&panel);
            closed.put_into(&tray.whole);
            let inside = closed.panel;
            place(&inside, at.aside(-now.card.left).down(-now.card.top));
            let off = name - last.name.middle();
            let end = now.name.middle() - last.name.middle();
            let clips = (clip(from, at, off), clip(now.card, at, end));
            leave(
                &inside,
                &[
                    ("translate", down(off), down(end)),
                    ("clipPath", clips.0, clips.1),
                ],
                !self.under_way,
            );
            self.state.leaving.insert(panel, inside);
        }
        Some(())
    }
}
