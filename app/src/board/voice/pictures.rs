//! Cameras at the seats, and who is speaking or somewhere else.

use leptos::html::Video;
use leptos::prelude::*;
use uuid::Uuid;

use super::devices::{OwnPicture, frame};
use super::{Line, Voice, part};
use crate::board::art::{Eyes, Icon, Small};
use crate::board::desk::Desk;

/// Whether every seat has a place for a picture: always on a server with voice, so
/// that the circle doesn't change with each camera. Anyone can do without.
pub fn has_pictures(desk: Desk) -> Memo<bool> {
    let voice = desk.voice;
    let there = voice.is_there();
    Memo::new(move |_| {
        let wanted = voice.kept.with(|kept| kept.pictures);
        !desk.link.is_copy && there.get() && wanted
    })
}

/// Whose picture can be shown now.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Shown {
    Nobody,
    Own,
    Theirs(Uuid),
}

pub(super) fn shown(voice: Voice, who: Memo<Option<Uuid>>) -> Memo<Shown> {
    let me = part(voice.link, |talking| Some(talking.you.id));
    let night = voice.night();
    Memo::new(move |_| {
        let Some(who) = who.get() else {
            return Shown::Nobody;
        };
        let private = voice.private.get();
        let line = if private { voice.aside } else { voice.here };
        if Some(who) == me.get() {
            let dark = night.get() && !private;
            let on = voice.is_on().camera && voice.opened.get().camera;
            return if on && !dark {
                Shown::Own
            } else {
                Shown::Nobody
            };
        }
        let looks = |line: Line| line.pictured.with(|pictured| pictured.contains(&who));
        // By day, from elsewhere, the circle can still be seen.
        if looks(line) || (!private && !night.get() && looks(voice.watch)) {
            Shown::Theirs(who)
        } else {
            Shown::Nobody
        }
    })
}

/// Where someone's own picture is, if they have one.
fn picture_of(voice: Voice, who: Memo<Option<Uuid>>) -> Memo<Option<String>> {
    let people = part(voice.link, |talking| Some(talking.people.clone()));
    Memo::new(move |_| {
        let who = who.get()?;
        people.with(|people| {
            let one = people.as_ref()?.iter().find(|one| one.id == who)?;
            Some(crate::api::picture_path(who, one.picture?))
        })
    })
}

/// Someone's own picture while their camera is off, or else what stands for them.
#[component]
pub(super) fn Still(who: Memo<Option<Uuid>>, children: ChildrenFn) -> impl IntoView {
    let desk: Desk = expect_context();
    let picture = picture_of(desk.voice, who);
    view! {
        {move || match picture.get() {
            Some(src) => view! { <img class="still" src=src alt="" draggable="false"/> }.into_any(),
            None => children().into_any(),
        }}
    }
}

#[component]
pub(super) fn Theirs(who: Uuid) -> impl IntoView {
    let element = NodeRef::<Video>::new();
    frame(element, Signal::stored(Some(who)));
    view! { <video node_ref=element autoplay muted playsinline></video> }
}

/// A square beside a seat's token, for the camera of whoever sits there. Without a
/// camera it shows whether anyone does: a person, or an empty chair.
#[component]
pub fn Camera(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let pictures = has_pictures(desk);
    let who = desk.voice.sitter(seat);
    let shown = shown(desk.voice, who);
    view! {
        <Show when=move || pictures.get()>
            <span class="cam" class:nobody=move || who.get().is_none()>
                {move || match shown.get() {
                    Shown::Own => view! { <OwnPicture/> }.into_any(),
                    Shown::Theirs(who) => view! { <Theirs who/> }.into_any(),
                    Shown::Nobody if who.get().is_none() => view! { <Small icon=Icon::Chair/> }.into_any(),
                    Shown::Nobody => {
                        view! { <Still who><Small icon=Icon::Person/></Still> }.into_any()
                    }
                }}
            </span>
        </Show>
    }
}

/// Small marks on a name plate, with cameras at the seats or without.
#[component]
pub fn PlateMarks(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let there = desk.voice.is_there();
    let who = desk.voice.sitter(seat);
    view! {
        <Show when=move || there.get() && !desk.link.is_copy>
            <Marks who camera=has_pictures(desk) away=Signal::derive(move || desk.is_away(seat))/>
        </Show>
    }
}

/// The same for a storyteller.
#[component]
pub fn TellerPlateMarks(teller: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let there = desk.voice.is_there();
    let who = Memo::new(move |_| Some(teller));
    let away = Signal::derive(move || {
        desk.board()
            .storytellers
            .iter()
            .any(|one| one.id == teller && one.away)
    });
    view! {
        <Show when=move || there.get() && !desk.link.is_copy>
            <Marks who camera=has_pictures(desk) away/>
        </Show>
    }
}

/// The same for a storyteller, whose token has eyes in the dark.
#[component]
pub fn TellerCamera(
    teller: Uuid,
    /// Who they are, in words: the picture stands for them.
    label: Signal<String>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let who = Memo::new(move |_| Some(teller));
    let shown = shown(voice, who);
    let speaks = voice.speaks(who);
    let loud = voice.loudness(who);
    let pictures = has_pictures(desk);
    view! {
        <span class="glow" class:square=move || pictures.get() class:speaking=move || speaks.get() style:--loud=move || loud.get() aria-hidden="true"></span>
        <span
            class="teller-disc"
            class:square=move || pictures.get()
            class:speaking=move || speaks.get()
            role="img"
            aria-label=move || label.get()
        >
            {move || match shown.get() {
                Shown::Own if pictures.get() => view! { <OwnPicture/> }.into_any(),
                Shown::Theirs(who) if pictures.get() => view! { <Theirs who/> }.into_any(),
                _ if pictures.get() => view! { <Still who><Eyes/></Still> }.into_any(),
                _ => view! { <Eyes/> }.into_any(),
            }}
        </span>
    }
}

/// Small marks on someone's name plate: disconnected, a bad line, deaf,
/// muted, and camera off. Only what this browser can know.
#[component]
fn Marks(
    who: Memo<Option<Uuid>>,
    away: Signal<bool>,
    /// Whether there are cameras, so that one being off is worth saying.
    #[prop(into)]
    camera: Signal<bool>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let voice = desk.voice;
    let me = part(voice.link, |talking| Some(talking.you.id));
    let status = voice.status(who);
    let marks = Memo::new(move |_| {
        if away.get() {
            return vec![(Icon::Unplugged, "Disconnected")];
        }
        if who.get().is_none() {
            return Vec::new();
        }
        let shows_camera = camera.get();
        let (microphone, camera, deaf, held, poor) = if who.get() == me.get() {
            let on = voice.is_on();
            let held = voice.held_back.get() && voice.works();
            (on.microphone, on.camera, voice.deaf.get(), held, false)
        } else {
            let Some(status) = status.get() else {
                return Vec::new();
            };
            let microphone = status.microphone && !status.muted;
            (
                microphone,
                status.camera,
                status.deaf,
                status.held,
                status.poor,
            )
        };
        let all = [
            (poor, Icon::WeakSignal, "Bad connection"),
            (deaf, Icon::NoSound, "Deafened"),
            (held && !deaf, Icon::NoSound, "Can't hear anyone yet"),
            (!microphone && !deaf, Icon::NoMicrophone, "Muted"),
            (!camera && shows_camera, Icon::NoCamera, "Camera off"),
        ];
        let shown = all.into_iter().filter(|(on, _, _)| *on);
        shown.map(|(_, icon, what)| (icon, what)).collect()
    });
    let said = move || {
        marks.with(|marks| {
            marks
                .iter()
                .map(|(_, what)| *what)
                .collect::<Vec<_>>()
                .join(", ")
        })
    };
    view! {
        <Show when=move || !marks.with(Vec::is_empty)>
            <span class="marks" role="img" aria-label=said title=said>
                {move || {
                    marks
                        .get()
                        .into_iter()
                        .map(|(icon, _)| view! { <span class="mark"><Small icon/></span> })
                        .collect_view()
                }}
            </span>
        </Show>
    }
}
