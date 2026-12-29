//! Sound and pictures. The server says which conversation this page belongs in, and
//! this connects it, opens the microphone and camera, and decides who hears them.
//! See `specs/005-voice-and-video/`.

mod adapter;
mod asks;
mod controls;
mod devices;
mod gallery;
mod kept;
mod numbers;
mod pictures;
mod tray;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use lots_types::sessions::command::Command;
use lots_types::sessions::view::{Talker, Talking};
use lots_types::sessions::{Entry, VoiceSaid, VoiceState};
use uuid::Uuid;
use wasm_bindgen::prelude::Closure;

use super::desk::is_night;
use super::link::{Link, State};
use super::seen::Kind;
use adapter::{Device, Event, Numbers as Counted, Refusal, Slot};
use kept::Kept;

/// What the adapter calls with everything that happens.
type Told = Closure<dyn FnMut(String)>;

pub use asks::Asks;
pub use controls::{Controls, Invite, InviteFrom, may_ask};
pub use devices::Check;
pub use gallery::Gallery;
pub use numbers::Numbers;
pub use pictures::{Camera, PlateMarks, TellerCamera, TellerPlateMarks, has_pictures};
pub use tray::{CallBack, Loudness, SoundSettings, VoiceActions, VoicePane, waiting};

/// From this level of loudness, from 0 to 1, someone speaks. Quieter is the room
/// around them.
const SPEAKS: f64 = 0.15;

/// What the server last said about this page's sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Placing {
    pub state: VoiceState,
    pub here: Option<Entry>,
    pub aside: Option<Entry>,
    pub watch: Option<Entry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Adapter {
    /// Nobody here needs it yet.
    Unneeded,
    Loading,
    Ready,
    Failed,
}

/// Each person's numbers for debugging, and what this browser sends and receives,
/// in bits per second.
#[derive(Clone, Debug, PartialEq)]
struct Counts {
    people: BTreeMap<Uuid, Counted>,
    up: Option<f64>,
    down: Option<f64>,
    trip: Option<f64>,
    sent: Counted,
}

/// One connection.
#[derive(Clone, Copy)]
struct Line {
    slot: Slot,
    /// Where it should go, as long as it should be anywhere.
    wanted: RwSignal<Option<Entry>>,
    /// Whether it is on its way there.
    going: StoredValue<bool>,
    /// The conversation it is in.
    joined: RwSignal<Option<String>>,
    failures: StoredValue<u32>,
    speaking: RwSignal<BTreeSet<Uuid>>,
    /// Who the voice server says speaks. It says so late, so it only counts for
    /// those this page can't measure.
    served: RwSignal<BTreeSet<Uuid>>,
    /// How loud each person is as this page hears them, from 0 to 1.
    loud: RwSignal<BTreeMap<Uuid, f64>>,
    pictured: RwSignal<BTreeSet<Uuid>>,
    status: RwSignal<BTreeMap<Uuid, adapter::Status>>,
    /// The numbers for debugging.
    counted: RwSignal<Option<Counts>>,
}

impl Line {
    fn new(slot: Slot) -> Self {
        Self {
            slot,
            wanted: RwSignal::new(None),
            going: StoredValue::new(false),
            joined: RwSignal::new(None),
            failures: StoredValue::new(0),
            speaking: RwSignal::new(BTreeSet::new()),
            served: RwSignal::new(BTreeSet::new()),
            loud: RwSignal::new(BTreeMap::new()),
            pictured: RwSignal::new(BTreeSet::new()),
            status: RwSignal::new(BTreeMap::new()),
            counted: RwSignal::new(None),
        }
    }

    /// Who speaks: whoever is loud enough as this page hears them, at once, and
    /// whoever it can't measure as the voice server says. A level falls slowly,
    /// so a short pause in speech isn't the end of it.
    fn follow_speech(self) {
        let speaking: BTreeSet<Uuid> = self.loud.with_untracked(|loud| {
            let heard = loud.iter().filter(|(_, level)| **level >= SPEAKS);
            let heard = heard.map(|(who, _)| *who);
            let served = self.served.get_untracked().into_iter();
            heard
                .chain(served.filter(|who| !loud.contains_key(who)))
                .collect()
        });
        if self.speaking.with_untracked(|now| *now != speaking) {
            self.speaking.set(speaking);
        }
    }

    fn is_for(self, conversation: &str) -> bool {
        self.wanted.with_untracked(|wanted| {
            let wanted = wanted.as_ref();
            wanted.is_some_and(|wanted| wanted.conversation == conversation)
        })
    }

    fn clear(self) {
        self.joined.set(None);
        self.going.set_value(false);
        self.speaking.update(BTreeSet::clear);
        self.served.update(BTreeSet::clear);
        self.loud.update(BTreeMap::clear);
        self.pictured.update(BTreeSet::clear);
        self.status.update(BTreeMap::clear);
        self.counted.set(None);
    }

    fn go(self, entry: Option<Entry>, link: Link) {
        let same = |a: &Option<Entry>, b: &Option<Entry>| match (a, b) {
            (Some(a), Some(b)) => a.conversation == b.conversation && a.shown == b.shown,
            _ => false,
        };
        let stays = self.wanted.with_untracked(|before| same(before, &entry));
        self.wanted.set(entry.clone());
        let Some(entry) = entry else {
            self.failures.set_value(0);
            self.clear();
            adapter::leave(self.slot);
            return;
        };
        if stays && self.joined.with_untracked(Option::is_some) {
            // After the live connection was lost, the server has to hear it again.
            let conversation = entry.conversation;
            return link.say_voice(VoiceSaid::Arrived { conversation });
        }
        if stays && self.going.get_value() {
            return;
        }
        if !stays {
            self.failures.set_value(0);
        }
        self.clear();
        self.going.set_value(true);
        let Entry {
            conversation,
            url,
            pass,
            ..
        } = entry;
        spawn_local(adapter::connect(self.slot, conversation, url, pass));
    }
}

/// How long after a night chat the circle may hear a microphone again: longer
/// than the noise gate stays open after a sound. See `HOLD` in gate.js.
const AFTER_A_CHAT: std::time::Duration = std::time::Duration::from_millis(1000);

/// What someone turned on. Both begin switched off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct On {
    microphone: bool,
    camera: bool,
}

/// What the browser has open right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Opened {
    microphone: bool,
    camera: bool,
}

/// Something to know, which goes by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Note {
    /// After a night chat, what is said isn't heard by everyone at once.
    /// Whether their microphone is on there, as it was before.
    BackInTheCircle(bool),
    MicrophoneGone,
    CameraGone,
    NotSent,
    NoLongerFollowing,
    CalledBack,
}

#[derive(Clone, Copy)]
pub struct Voice {
    link: Link,
    adapter: RwSignal<Adapter>,
    state: RwSignal<Option<VoiceState>>,
    here: Line,
    aside: Line,
    /// By day, away from the circle: its cameras, only to look at.
    watch: Line,
    /// For the main circle and by day.
    on: RwSignal<On>,
    /// For a night chat.
    on_aside: RwSignal<On>,
    opened: RwSignal<Opened>,
    /// The seats whose tokens are beside large cameras, over the circle.
    in_gallery: RwSignal<BTreeSet<Uuid>>,
    /// Whether this person hears nobody. Then nobody hears them either.
    deaf: RwSignal<bool>,
    /// Whether the others are told that this person is muted, in the circle and in
    /// a night chat. Only what they chose themselves: going into a night chat turns
    /// the circle's microphone off too, and that must not show.
    said_muted: RwSignal<(bool, bool)>,
    /// Whether their microphone was on before, and for a night chat or not.
    before_deaf: StoredValue<Option<(bool, bool)>>,
    /// Whether their microphone was on in the circle before a night chat.
    before_chat: StoredValue<Option<bool>>,
    held_back: RwSignal<bool>,
    shaky: RwSignal<bool>,
    note: RwSignal<Option<Note>>,
    /// Counts them, so that an old one doesn't take a new one away.
    notes: StoredValue<u32>,
    refusal: RwSignal<Option<(bool, Refusal)>>,
    /// How loud this person is, while they check that.
    level: RwSignal<f64>,
    devices: RwSignal<Vec<Device>>,
    /// Whether the window for choosing devices is open, and what it should turn on.
    checking: RwSignal<Option<On>>,
    /// Whether the settings show the microphone and camera, which opens both.
    previewing: RwSignal<bool>,
    /// The most lines and pictures a second the camera can do, once it is open and
    /// where the browser says.
    can: RwSignal<Option<(u32, u32)>>,
    /// What this browser remembers.
    kept: RwSignal<Kept>,
    /// Their own line in the list of those who may speak.
    me: Memo<Option<Talker>>,
    /// Whether what they say is for a night chat: from the moment that there is one,
    /// until both the session and the voice server are done with it.
    private: Memo<bool>,
    told: StoredValue<Option<Told>, LocalStorage>,
}

impl Voice {
    /// For as long as the session is open. Boards come and go in it.
    pub fn new(link: Link) -> Self {
        let me = part(link, |talking| {
            let mut people = talking.people.iter();
            people.find(|one| one.id == talking.you.id).cloned()
        });
        let has_chat = part(link, |talking| {
            let mut nights = talking.you.nights.iter();
            nights.any(|chat| chat.has(talking.you.id))
        });
        let (here, aside) = (Line::new(Slot::Here), Line::new(Slot::Aside));
        let private = Memo::new(move |_| has_chat.get() || aside.wanted.with(Option::is_some));
        let voice = Self {
            link,
            adapter: RwSignal::new(Adapter::Unneeded),
            state: RwSignal::new(None),
            here,
            aside,
            watch: Line::new(Slot::Watch),
            on: RwSignal::new(On::default()),
            on_aside: RwSignal::new(On::default()),
            opened: RwSignal::new(Opened::default()),
            in_gallery: RwSignal::new(BTreeSet::new()),
            deaf: RwSignal::new(false),
            said_muted: RwSignal::new((true, true)),
            before_deaf: StoredValue::new(None),
            before_chat: StoredValue::new(None),
            held_back: RwSignal::new(false),
            shaky: RwSignal::new(false),
            note: RwSignal::new(None),
            notes: StoredValue::new(0),
            refusal: RwSignal::new(None),
            level: RwSignal::new(0.0),
            can: RwSignal::new(None),
            devices: RwSignal::new(Vec::new()),
            checking: RwSignal::new(None),
            previewing: RwSignal::new(false),
            kept: RwSignal::new(Kept::read()),
            me,
            private,
            told: StoredValue::new_local(None),
        };
        voice.follow_the_server();
        voice.follow_the_person();
        voice.notice();
        on_cleanup(move || {
            if voice.adapter.try_get_untracked() == Some(Adapter::Ready) {
                adapter::stop();
            }
            voice.told.try_update_value(Option::take);
        });
        voice
    }

    /// One thing about who talks where, or its default on a server without voice.
    pub fn part<T: Clone + PartialEq + Default + Send + Sync + 'static>(
        self,
        of: impl Fn(&Talking) -> T + Send + Sync + 'static,
    ) -> Memo<T> {
        part(self.link, of)
    }

    /// Whether the server has voice at all.
    pub fn is_there(self) -> Memo<bool> {
        self.part(|_| true)
    }

    fn night(self) -> Memo<bool> {
        let link = self.link;
        Memo::new(move |_| {
            link.seen.with(|seen| {
                let board = seen.as_ref().map(|seen| &seen.board);
                board.is_some_and(|board| is_night(board))
            })
        })
    }

    fn works(self) -> bool {
        self.adapter.get() == Adapter::Ready && self.state.get() == Some(VoiceState::Working)
    }

    fn follow_the_server(self) {
        let there = self.is_there();
        let link = self.link;
        Effect::new(move |_| {
            if !there.get() || self.adapter.get_untracked() != Adapter::Unneeded {
                return;
            }
            self.adapter.set(Adapter::Loading);
            adapter::load(move |worked| {
                if self.adapter.try_get_untracked().is_none() {
                    return;
                }
                if worked {
                    let told = adapter::start(move |event| self.hear(event));
                    self.told.set_value(Some(told));
                    self.adapter.set(Adapter::Ready);
                } else {
                    self.adapter.set(Adapter::Failed);
                }
            });
        });
        // Every live connection begins with nothing known about it.
        let open = Memo::new(move |_| link.state.get() == State::Open);
        Effect::new(move |_| {
            let ready = self.adapter.get() == Adapter::Ready;
            let elsewhere = self.state.get_untracked() == Some(VoiceState::Elsewhere);
            if open.get() && there.get() && ready && !elsewhere {
                link.say_voice(VoiceSaid::Here);
            }
        });
        Effect::new(move |_| {
            let Some(placing) = link.placing.get() else {
                return;
            };
            if placing.state == VoiceState::Elsewhere {
                self.on.set(On::default());
                self.on_aside.set(On::default());
            }
            self.state.set(Some(placing.state));
            self.here.go(placing.here, link);
            self.aside.go(placing.aside, link);
            self.watch.go(placing.watch, link);
        });
    }

    /// Takes the sound from this person's other page.
    fn take_over(self) {
        self.link.say_voice(VoiceSaid::Here);
    }

    fn line(self, conversation: &str) -> Option<Line> {
        let mut lines = [self.here, self.aside, self.watch].into_iter();
        lines.find(|line| line.is_for(conversation))
    }

    fn hear(self, event: Event) {
        if self.adapter.try_get_untracked().is_none() {
            return;
        }
        match event {
            Event::Connected { conversation } => {
                if let Some(line) = self.line(&conversation) {
                    self.shaky.set(false);
                    line.going.set_value(false);
                    line.failures.set_value(0);
                    line.joined.set(Some(conversation.clone()));
                    self.link.say_voice(VoiceSaid::Arrived { conversation });
                }
            }
            Event::Shaky { conversation } => {
                if self.line(&conversation).is_some() {
                    self.shaky.set(true);
                }
            }
            Event::Lost { conversation } => {
                let Some(line) = self.line(&conversation) else {
                    return;
                };
                line.clear();
                let failures = line.failures.get_value();
                line.failures.set_value(failures + 1);
                let wait = [200, 1000, 2000, 4000][failures.min(3) as usize];
                set_timeout(
                    move || {
                        let lost = line.joined.try_get_untracked() == Some(None);
                        if lost && line.is_for(&conversation) && !line.going.get_value() {
                            self.link.say_voice(VoiceSaid::Lost { conversation });
                        }
                    },
                    Duration::from_millis(wait),
                );
            }
            Event::Speaking { conversation, who } => {
                if let Some(line) = self.line(&conversation) {
                    line.served.set(who.into_iter().collect());
                    line.follow_speech();
                }
            }
            Event::Loudness {
                conversation,
                levels,
            } => {
                if let Some(line) = self.line(&conversation) {
                    line.loud.set(levels);
                    line.follow_speech();
                }
            }
            Event::Numbers {
                conversation,
                people,
                up,
                down,
                trip,
                sent,
            } => {
                if let Some(line) = self.line(&conversation) {
                    let counts = Counts {
                        people,
                        up,
                        down,
                        trip,
                        sent,
                    };
                    line.counted.set(Some(counts));
                }
            }
            Event::Status {
                conversation,
                people,
            } => {
                if let Some(line) = self.line(&conversation) {
                    line.status.set(people);
                }
            }
            Event::Pictures { conversation, who } => {
                if let Some(line) = self.line(&conversation) {
                    line.pictured.set(who.into_iter().collect());
                }
            }
            Event::HeldBack { held_back } => self.held_back.set(held_back),
            Event::Level { level } => self.level.set(level),
            Event::MicrophoneGone => {
                self.said_muted.set((true, true));
                self.opened.update(|opened| opened.microphone = false);
                self.on.update(|on| on.microphone = false);
                self.on_aside.update(|on| on.microphone = false);
                self.say(Note::MicrophoneGone);
            }
            Event::CameraGone => {
                self.opened.update(|opened| opened.camera = false);
                self.on.update(|on| on.camera = false);
                self.on_aside.update(|on| on.camera = false);
                self.say(Note::CameraGone);
            }
            Event::NotSent => self.say(Note::NotSent),
        }
    }

    /// Makes the browser do what this person turned on, and lets nobody hear what
    /// isn't meant for them.
    fn follow_the_person(self) {
        let (night, me, private) = (self.night(), self.me, self.private);
        // Without cameras at the seats, nobody sees this person's either. What this
        // browser may not use is off.
        Effect::new(move |_| {
            if !self.kept.with(|kept| kept.use_microphone) {
                self.on.update(|on| on.microphone = false);
                self.on_aside.update(|on| on.microphone = false);
                self.said_muted.update(|said| *said = (true, true));
            }
        });
        Effect::new(move |_| {
            if !self.kept.with(|kept| kept.pictures && kept.use_camera) {
                self.on.update(|on| on.camera = false);
                self.on_aside.update(|on| on.camera = false);
            }
        });
        // Whoever doesn't speak any more has neither on.
        let speaks = Memo::new(move |_| me.with(Option::is_some));
        Effect::new(move |before: Option<bool>| {
            let now = speaks.get();
            if !now {
                self.on.set(On::default());
                self.on_aside.set(On::default());
                self.checking.set(None);
            } else if before != Some(true) {
                untrack(|| self.as_before());
            }
            now
        });
        Effect::new(move |before: Option<bool>| {
            let now = private.get();
            match before {
                Some(false) if now => {
                    let microphone = self.on.get_untracked().microphone;
                    self.said_muted.update(|said| said.1 = !microphone);
                    self.on_aside.set(On {
                        microphone,
                        camera: false,
                    });
                    // Off in the circle meanwhile. Once they are back, on only if it
                    // was on both before and at the end of the chat.
                    self.before_chat.set_value(Some(microphone));
                    self.on.update(|on| on.microphone = false);
                }
                Some(true) if !now => {
                    let was = self.on_aside.get_untracked().microphone;
                    self.on_aside.set(On::default());
                    let before = self.before_chat.get_value().unwrap_or(false);
                    self.before_chat.set_value(None);
                    // The noise gate stays open a moment after the last word, and
                    // the circle mustn't get the end of it.
                    set_timeout(
                        move || {
                            // Not if the board has gone.
                            let (Some(private), Some(deaf)) = (
                                self.private.try_get_untracked(),
                                self.deaf.try_get_untracked(),
                            ) else {
                                return;
                            };
                            let microphone = before && was && !deaf && !private;
                            self.on.try_update(|on| on.microphone = microphone);
                            self.said_muted.try_update(|said| said.0 = !microphone);
                            if was {
                                self.say(Note::BackInTheCircle(microphone));
                            }
                        },
                        AFTER_A_CHAT,
                    );
                }
                _ => {}
            }
            now
        });

        let ready = move || self.adapter.get() == Adapter::Ready;
        // Nobody must be able to tell from the circle who is in a night chat, so the
        // voice server hears nothing of this.
        let speaking = Memo::new(move |_| {
            let private = private.get();
            let (on, aside) = (self.on.get(), self.on_aside.get());
            let hears = !self.deaf.get();
            (
                on.microphone && !private && hears,
                aside.microphone && private && hears,
                !private && hears,
                hears,
            )
        });
        Effect::new(move |_| {
            self.here.joined.track();
            self.aside.joined.track();
            let (here, aside, hears_here, hears_aside) = speaking.get();
            if ready() {
                adapter::speak(Slot::Here, here);
                adapter::speak(Slot::Aside, aside);
                adapter::hear(Slot::Here, hears_here);
                adapter::hear(Slot::Aside, hears_aside);
            }
        });
        let deaf = self.deaf;
        Effect::new(move |_| {
            self.here.joined.track();
            self.aside.joined.track();
            let deaf = deaf.get();
            if ready() {
                adapter::deaf(deaf);
            }
        });
        let said_muted = self.said_muted;
        Effect::new(move |_| {
            self.here.joined.track();
            self.aside.joined.track();
            let (here, aside) = said_muted.get();
            if ready() {
                adapter::mute(Slot::Here, here);
                adapter::mute(Slot::Aside, aside);
            }
        });
        let showing = Memo::new(move |_| {
            let (on, aside) = (self.on.get(), self.on_aside.get());
            (on.camera && !night.get(), aside.camera && private.get())
        });
        Effect::new(move |_| {
            self.here.joined.track();
            self.aside.joined.track();
            let (here, aside) = showing.get();
            if ready() {
                adapter::show(Slot::Here, here);
                adapter::show(Slot::Aside, aside);
            }
        });
        // A camera that nobody should see is closed, also while it is night.
        let camera = Memo::new(move |_| {
            let (here, aside) = showing.get();
            let previewing =
                self.previewing.get() && self.kept.with(|kept| kept.pictures && kept.use_camera);
            here || aside || previewing || self.checking.get().is_some_and(|on| on.camera)
        });
        Effect::new(move |_| {
            let wanted = camera.get();
            if ready() {
                self.open(true, wanted);
            }
        });
        // The microphone stays open while it is off, because opening it takes a
        // moment and changes how headphones sound.
        let microphone = Memo::new(move |_| {
            let on = self.on.get().microphone || self.on_aside.get().microphone;
            let previewing = self.previewing.get() && self.kept.with(|kept| kept.use_microphone);
            on || previewing || self.checking.get().is_some_and(|on| on.microphone)
        });
        Effect::new(move |_| {
            let wanted = microphone.get();
            let keeps = speaks.get() && self.state.get() != Some(VoiceState::Elsewhere);
            if ready() && (wanted || !keeps) {
                self.open(false, wanted);
            }
        });
        // In the dark, even the noise of a room could tell who is away.
        Effect::new(move |_| {
            let quiet = self.kept.with(|kept| kept.quiet);
            let night = night.get();
            if ready() {
                adapter::gate(night, kept::from_decibels(quiet));
            }
        });
        Effect::new(move |_| {
            if ready() {
                self.kept.with_untracked(|kept| {
                    for (who, level) in &kept.volumes {
                        adapter::volume(*who, f64::from(*level) / 100.0);
                    }
                });
            }
        });
    }

    /// Opens or closes this person's microphone or camera.
    fn open(self, camera: bool, wanted: bool) {
        let is = move || {
            let opened = self.opened.get_untracked();
            if camera {
                opened.camera
            } else {
                opened.microphone
            }
        };
        if is() == wanted {
            return;
        }
        let set = move |open: bool| {
            let _ = self.opened.try_update(|opened| {
                if camera {
                    opened.camera = open;
                } else {
                    opened.microphone = open;
                }
            });
        };
        set(wanted);
        if !wanted {
            if camera {
                adapter::close_camera();
            } else {
                adapter::close_microphone();
            }
            return;
        }
        self.refusal.set(None);
        let chosen = self.kept.with_untracked(|kept| kept.chosen(camera));
        let (height, rate) = self.kept.with_untracked(|kept| (kept.height, kept.rate));
        spawn_local(async move {
            let answer = if camera {
                adapter::open_camera(chosen, height, rate).await
            } else {
                adapter::open_microphone(chosen).await
            };
            if self.opened.try_get_untracked().is_none() {
                return;
            }
            match answer {
                Ok(()) if !is() => {
                    // Switched off again in the meantime.
                    if camera {
                        adapter::close_camera();
                    } else {
                        adapter::close_microphone();
                    }
                }
                Ok(()) => {
                    if camera {
                        self.can.set(adapter::camera_can());
                    }
                    if !camera {
                        adapter::measure(
                            self.checking.get_untracked().is_some()
                                || self.previewing.get_untracked(),
                        );
                        self.sound_again();
                    }
                    self.devices.set(adapter::devices().await);
                }
                Err(refusal) => {
                    set(false);
                    for on in [self.on, self.on_aside] {
                        on.update(|on| {
                            if camera {
                                on.camera = false;
                            } else {
                                on.microphone = false;
                            }
                        });
                    }
                    self.refusal.set(Some((camera, refusal)));
                }
            }
        });
    }

    /// What was waiting for the microphone goes on.
    fn sound_again(self) {
        for line in [self.here, self.aside] {
            line.joined.update(|_| {});
        }
    }

    fn say(self, note: Note) {
        let count = self.notes.get_value() + 1;
        self.notes.set_value(count);
        self.note.set(Some(note));
        set_timeout(
            move || {
                if self.notes.try_get_value() == Some(count) {
                    self.note.set(None);
                }
            },
            Duration::from_secs(8),
        );
    }

    /// Tells this person about what others did.
    fn notice(self) {
        let called = self.part(|talking| talking.called_at);
        Effect::new(move |before: Option<Option<i64>>| {
            let now = called.get();
            // Only a call that just happened: not the last one, when the page opens.
            let fresh = now.is_some_and(|at| self.link.now.get_untracked() - at < 5_000);
            if fresh && before.is_some_and(|before| before < now) {
                if self.adapter.get_untracked() == Adapter::Ready {
                    spawn_local(async {
                        let _ = adapter::ring().await;
                    });
                }
                // Everyone sees it, and whoever is elsewhere can go straight back.
                self.say(Note::CalledBack);
            }
            now
        });
        let seated = self.part(|talking| {
            let seated = talking.people.iter().filter(|one| one.seat.is_some());
            seated.map(|one| one.id).collect::<BTreeSet<_>>()
        });
        let following = self.part(|talking| talking.you.following);
        Effect::new(move |before: Option<Option<Uuid>>| {
            let now = following.get();
            if let Some(before) = before.flatten().filter(|_| now.is_none()) {
                // They know when they stopped themselves.
                if !seated.with_untracked(|seated| seated.contains(&before)) {
                    self.say(Note::NoLongerFollowing);
                }
            }
            now
        });
    }

    /// The account of whoever sits there.
    pub fn sitter(self, seat: Uuid) -> Memo<Option<Uuid>> {
        self.part(move |talking| {
            let mut people = talking.people.iter();
            people.find(|one| one.seat == Some(seat)).map(|one| one.id)
        })
    }

    /// The seats of everyone who is speaking.
    pub fn speaking_seats(self) -> Memo<BTreeSet<Uuid>> {
        let seats = self.part(|talking| {
            let people = talking.people.iter();
            let seats = people.filter_map(|one| Some((one.id, one.seat?)));
            seats.collect::<Vec<_>>()
        });
        Memo::new(move |_| {
            let line = if self.private.get() {
                self.aside
            } else {
                self.here
            };
            let all = seats.get().into_iter();
            line.speaking.with(|speaking| {
                all.filter(|(who, _)| speaking.contains(who))
                    .map(|(_, seat)| seat)
                    .collect()
            })
        })
    }

    /// Everyone who isn't where this person talks, as far as they may know: by day,
    /// whoever is in another conversation. Someone in a night chat knows who is with
    /// them, so it is everyone else for them. Storytellers know every night chat, so
    /// for them it is also whoever is in one without them. Players know of no other.
    pub fn apart(self) -> Memo<BTreeSet<Uuid>> {
        let private = self.private;
        let places = self.part(|talking| {
            let you = &talking.you;
            let night = you.nights.iter().find(|chat| chat.has(you.id)).cloned();
            let people = talking.people.iter();
            let all = people.map(|one| (one.id, one.at)).collect::<Vec<_>>();
            // A player is sent only their own.
            let others = you.nights.iter().filter(|chat| !chat.has(you.id));
            let others = others
                .flat_map(|chat| std::iter::once(chat.player).chain(chat.tellers.iter().copied()));
            (you.id, you.at, night, all, others.collect::<BTreeSet<_>>())
        });
        Memo::new(move |_| {
            let private = private.get();
            places.with(|(me, at, night, all, others)| {
                let with = |who: Uuid, there: Option<Uuid>| match night {
                    Some(chat) if private => chat.has(who),
                    _ if private => true,
                    _ => there == *at && !others.contains(&who),
                };
                let all = all
                    .iter()
                    .filter(|(who, there)| *who != *me && !with(*who, *there));
                all.map(|(who, _)| *who).collect()
            })
        })
    }

    /// The seats to dim: while this person talks away from the circle, every seat
    /// but those of whoever is with them, empty ones too; otherwise the seats of
    /// everyone apart.
    pub fn apart_seats(self) -> Memo<SeatsApart> {
        let apart = self.apart();
        let private = self.private;
        let seats = self.part(|talking| {
            let you = &talking.you;
            let night = you.nights.iter().any(|chat| chat.has(you.id));
            let people = talking.people.iter();
            let seats = people.filter_map(|one| Some((one.id, one.seat?)));
            (night, you.at.is_some(), seats.collect::<Vec<_>>())
        });
        Memo::new(move |_| {
            let private = private.get();
            apart.with(|apart| {
                seats.with(|(night, at, seats)| {
                    let away = if private { *night } else { *at };
                    let seats = seats.iter().filter(|(who, _)| away != apart.contains(who));
                    SeatsApart {
                        away,
                        seats: seats.map(|(_, seat)| *seat).collect(),
                    }
                })
            })
        })
    }

    /// Takes this person back to the circle from any conversation. False if they
    /// are there already.
    pub fn back_to_circle(self) -> bool {
        let (night, away) = untrack(|| {
            self.link.seen.with(|seen| {
                let talking = seen.as_ref().and_then(|seen| seen.board.talking.as_ref());
                talking.map_or((false, false), |talking| {
                    let you = &talking.you;
                    let night = you.nights.iter().any(|chat| chat.has(you.id));
                    (night, you.at.is_some())
                })
            })
        });
        if night {
            self.link.send(Command::LeaveNightChat);
        } else if away {
            self.link.send(Command::GoTo { to: None });
        }
        night || away
    }

    /// Whether a seat's token is beside a large camera, rather than seen in the circle.
    pub fn in_gallery(self, seat: Uuid) -> Memo<bool> {
        Memo::new(move |_| self.in_gallery.with(|seats| seats.contains(&seat)))
    }

    /// Whether this person is speaking, as far as someone in the same conversation
    /// hears it.
    pub fn speaks(self, who: Memo<Option<Uuid>>) -> Memo<bool> {
        Memo::new(move |_| {
            let line = if self.private.get() {
                self.aside
            } else {
                self.here
            };
            let who = who.get();
            who.is_some_and(|who| line.speaking.with(|speaking| speaking.contains(&who)))
        })
    }

    /// What someone else sends and hears, from the private chat they share with
    /// this person, or else from the circle. Nothing for whoever isn't in either.
    pub fn status(self, who: Memo<Option<Uuid>>) -> Memo<Option<adapter::Status>> {
        Memo::new(move |_| {
            let who = who.get()?;
            let found = |line: Line| line.status.with(|all| all.get(&who).copied());
            found(self.aside).or_else(|| found(self.here))
        })
    }

    /// How loud someone who speaks is, from 0 to 1, as a style.
    pub fn loudness(self, who: Memo<Option<Uuid>>) -> Memo<String> {
        Memo::new(move |_| {
            let line = if self.private.get() {
                self.aside
            } else {
                self.here
            };
            let who = who.get();
            let level = who.and_then(|who| line.loud.with(|loud| loud.get(&who).copied()));
            format!("{:.2}", level.unwrap_or_default())
        })
    }

    /// The microphone and camera as they are for whoever listens now.
    fn current(self) -> RwSignal<On> {
        if self.private.get_untracked() {
            self.on_aside
        } else {
            self.on
        }
    }

    fn is_on(self) -> On {
        let (here, aside) = (self.on.get(), self.on_aside.get());
        if self.private.get() { aside } else { here }
    }

    fn is_usable(self) -> bool {
        untrack(|| self.works() && self.me.with(Option::is_some))
    }

    pub fn toggle_microphone(self) {
        let on = !self.current().get_untracked().microphone;
        if !self.is_usable() || !self.allows(false) {
            return;
        }
        // Whoever speaks hears the others too.
        if self.deaf.get_untracked() {
            self.deaf.set(false);
            self.before_deaf.set_value(None);
            self.kept.update(|kept| kept.deaf = false);
            self.kept.with_untracked(Kept::write);
        }
        if on && !self.kept.with_untracked(|kept| kept.checked) {
            return self.check(On {
                microphone: true,
                camera: false,
            });
        }
        self.turn_microphone(on);
    }

    /// Whether the microphone is on only while its button or key is held.
    pub fn pushes_to_talk(self) -> bool {
        self.kept.with(|kept| kept.push_to_talk)
    }

    /// With push to talk, holding the button or the key turns the microphone on,
    /// and letting go turns it off again. Otherwise it does nothing.
    pub fn hold_microphone(self, held: bool) {
        if !self.kept.with_untracked(|kept| kept.push_to_talk) {
            return;
        }
        let on = self.current().get_untracked().microphone;
        if held && !on {
            self.toggle_microphone();
        } else if !held && on {
            self.turn_microphone(false);
        }
    }

    /// Turns push to talk on or off. Either way, the microphone starts off.
    pub fn push_to_talk(self, on: bool) {
        self.kept.update(|kept| kept.push_to_talk = on);
        self.kept.with_untracked(Kept::write);
        if self.current().get_untracked().microphone {
            self.turn_microphone(false);
        }
    }

    fn turn_microphone(self, on: bool) {
        self.current().update(|now| now.microphone = on);
        self.say_muted(!on);
        self.keep(|kept| kept.microphone_on = on);
    }

    /// Remembers what they chose in the circle. What a night chat changes, and
    /// what changes by itself, it forgets.
    fn keep(self, change: impl FnOnce(&mut Kept)) {
        if self.private.get_untracked() {
            return;
        }
        self.kept.update(change);
        self.kept.with_untracked(Kept::write);
    }

    /// What they had on last time, once they may speak again. Only what they have
    /// tried here, and in the dark the camera waits for the day.
    fn as_before(self) {
        let kept = self.kept.get_untracked();
        let private = self.private.get_untracked();
        let deaf = kept.deaf;
        let microphone = kept.microphone_on
            && kept.checked
            && kept.use_microphone
            && !deaf
            && !private
            && !kept.push_to_talk;
        let camera = kept.camera_on && kept.looked && kept.pictures && kept.use_camera;
        self.deaf.set(deaf);
        self.on.set(On { microphone, camera });
        self.said_muted.update(|said| said.0 = !microphone);
    }

    /// Tells the others where this person is now whether they chose to be muted.
    fn say_muted(self, muted: bool) {
        let private = self.private.get_untracked();
        self.said_muted.update(|said| {
            if private {
                said.1 = muted;
            } else {
                said.0 = muted;
            }
        });
    }

    /// Hears nobody and mutes them, or hears everyone again and gives them back
    /// the microphone as it was, if they are still where they were.
    pub fn toggle_deaf(self) {
        if !self.deaf.get_untracked() {
            let private = self.private.get_untracked();
            let was = self.current().get_untracked().microphone;
            self.before_deaf.set_value(Some((private, was)));
            self.on.update(|on| on.microphone = false);
            self.on_aside.update(|on| on.microphone = false);
            self.deaf.set(true);
            self.kept.update(|kept| kept.deaf = true);
            self.kept.with_untracked(Kept::write);
            return;
        }
        self.deaf.set(false);
        self.kept.update(|kept| kept.deaf = false);
        self.kept.with_untracked(Kept::write);
        let before = self.before_deaf.get_value();
        self.before_deaf.set_value(None);
        let same =
            before.is_some_and(|(private, was)| was && private == self.private.get_untracked());
        if same && self.is_usable() && self.allows(false) {
            self.current().update(|now| now.microphone = true);
            self.say_muted(false);
            self.keep(|kept| kept.microphone_on = true);
        }
    }

    pub fn toggle_camera(self) {
        if !self.kept.with_untracked(|kept| kept.pictures) || !self.allows(true) {
            return;
        }
        let on = !self.current().get_untracked().camera;
        let seen = self.link.seen;
        let night =
            seen.with_untracked(|seen| seen.as_ref().is_some_and(|seen| is_night(&seen.board)));
        // In the dark a camera is only for a private chat.
        if !self.is_usable() || (night && !self.private.get_untracked()) {
            return;
        }
        if on && !self.kept.with_untracked(|kept| kept.looked) {
            return self.check(On {
                microphone: false,
                camera: true,
            });
        }
        self.turn_camera(on);
    }

    /// Lets this browser use the microphone or the camera, or not at all. Off,
    /// it is off at once, everywhere.
    pub fn allow(self, camera: bool, allowed: bool) {
        self.kept.update(|kept| {
            if camera {
                kept.use_camera = allowed;
            } else {
                kept.use_microphone = allowed;
            }
        });
        self.kept.with_untracked(Kept::write);
    }

    fn allows(self, camera: bool) -> bool {
        self.kept.with_untracked(|kept| {
            if camera {
                kept.use_camera
            } else {
                kept.use_microphone
            }
        })
    }

    fn turn_camera(self, on: bool) {
        self.current().update(|now| now.camera = on);
        self.keep(|kept| kept.camera_on = on);
    }

    /// Opens the window for trying the microphone and camera. Nobody hears or sees
    /// what it shows.
    fn check(self, what: On) {
        self.refusal.set(None);
        self.checking.set(Some(what));
    }
}

fn part<T: Clone + PartialEq + Default + Send + Sync + 'static>(
    link: Link,
    of: impl Fn(&Talking) -> T + Send + Sync + 'static,
) -> Memo<T> {
    Memo::new(move |_| {
        link.seen.with(|seen| {
            let talking = seen.as_ref().and_then(|seen| seen.board.talking.as_ref());
            talking.map(&of).unwrap_or_default()
        })
    })
}

/// Whether someone of this kind may speak, once the server has voice.
fn may_speak(kind: Kind) -> bool {
    matches!(kind, Kind::Player | Kind::Storyteller)
}

/// Which seats are not where this person talks.
#[derive(Clone, Default, PartialEq)]
pub struct SeatsApart {
    /// Whether this person talks away from the circle. Then `seats` are those of
    /// whoever is with them, and every other seat is apart.
    away: bool,
    seats: BTreeSet<Uuid>,
}

impl SeatsApart {
    pub fn has(&self, seat: Uuid) -> bool {
        self.away != self.seats.contains(&seat)
    }
}
