//! The live connection to a session. What the server confirmed is what the board
//! shows. While the connection is lost, the board can only be read.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::web_sys::{CloseEvent, MessageEvent, WebSocket};
use lots_types::sessions::command::{Command, Warning};
use lots_types::sessions::content::Content;
use lots_types::sessions::view::View;
use lots_types::sessions::{Asked, ChatMessage, NewMessage, Said, Talk, Told, VoiceSaid, closed};
use lots_types::{ErrorCode, changes};
use uuid::Uuid;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use super::clock::Clock;
use super::seen::Seen;
use super::voice::Placing;
use crate::api;

/// Something said without an answer for this long means that the line is dead.
const ANSWER_WITHIN_MS: f64 = 6000.0;
const TICK: Duration = Duration::from_millis(250);
/// How often to ask for the server's time: often at first, to get one quick
/// answer, and then to notice when the line is dead.
const ASK_SOON_MS: f64 = 250.0;
const ASK_LATER_MS: f64 = 10_000.0;
const SOON: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Opening,
    Open,
    /// The server asked everyone to connect again, as when the files change.
    /// Nobody is told the line broke, unless coming back fails.
    Rejoining,
    /// Trying to get back.
    Lost,
    /// They aren't in the session, or no longer. `Link::why` says more.
    Out,
}

impl State {
    pub fn is_open(self) -> bool {
        self == Self::Open
    }
}

/// Why someone isn't in the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// No session has this code, or it isn't there any more.
    NoSession,
    /// The server's words, such as that the session is locked.
    KeptOut(String),
    Removed,
    Deleted,
    StorytellerGone,
    OpenElsewhere,
}

#[derive(Clone, Copy)]
pub struct Link {
    /// What opens the session. A storyteller can change it.
    pub code: RwSignal<String>,
    /// What the session is called inside. This never changes.
    id: StoredValue<Option<Uuid>>,
    pub state: RwSignal<State>,
    pub why: RwSignal<Why>,
    pub seen: RwSignal<Option<Seen>>,
    pub content: RwSignal<Option<Arc<Content>>>,
    /// Why the last command was refused.
    pub refused: RwSignal<Option<String>>,
    /// How many commands were refused, so that fields can go back.
    pub refusals: RwSignal<u32>,
    /// How many commands were answered, either way. The views that they led to
    /// come first.
    pub answers: RwSignal<u32>,
    /// A command that breaks a usual rule, waiting for a yes.
    pub doubt: RwSignal<Option<(Command, Vec<Warning>)>>,
    /// What people here write, as far as this person may see it.
    pub chat: RwSignal<Vec<ChatMessage>>,
    /// A message that was refused, and why.
    pub unsent: RwSignal<Option<(NewMessage, String)>>,
    /// Messages that players are passing to each other right now.
    pub passing: RwSignal<Vec<Passing>>,
    /// Where this page belongs for sound, on a server with voice.
    pub placing: RwSignal<Option<Placing>>,
    /// The time on the server, several times a second.
    pub now: RwSignal<i64>,
    /// Whether this is a copy of the board, which changes by itself and sends nothing.
    pub is_copy: bool,
    /// How long the server last took to answer, in milliseconds.
    pub round_trip: RwSignal<Option<i64>>,
    ahead: StoredValue<i64>,
    line: StoredValue<Line, LocalStorage>,
}

/// Sends something that is kept until the server has taken it.
#[derive(Clone, Copy)]
pub struct Sending {
    link: Link,
    /// How many commands had been refused before it.
    waiting: RwSignal<Option<u32>>,
}

impl Sending {
    /// `taken` is called once the server has accepted it.
    pub fn new(link: Link, taken: impl Fn() + 'static) -> Self {
        let waiting = RwSignal::new(None);
        Effect::new(move |_| {
            link.answers.track();
            let refusals = waiting.get_untracked().filter(|_| link.settled());
            if let Some(before) = refusals {
                waiting.set(None);
                if link.refusals.get_untracked() == before {
                    taken();
                }
            }
        });
        Self { link, waiting }
    }

    pub fn send(self, command: Command) {
        if self.link.state.get_untracked().is_open() {
            let refusals = self.link.refusals.get_untracked();
            self.waiting.set(Some(refusals));
            self.link.send(command);
        }
    }

    pub fn is_waiting(self) -> bool {
        self.waiting.get().is_some()
    }
}

/// A message between two players, of which others see only this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passing {
    pub id: Uuid,
    /// The seats.
    pub from: Uuid,
    pub to: Uuid,
    length: u32,
}

impl Passing {
    /// How long it is, from 0 to 1. Few write more than 200 characters.
    pub fn size(self) -> f64 {
        (f64::from(self.length) / 200.0).min(1.0)
    }

    /// For how many milliseconds it is seen. A longer one takes a little longer.
    pub fn takes(self) -> u64 {
        700 + (self.size() * 500.0) as u64
    }
}

#[derive(Default)]
struct Line {
    socket: Option<Socket>,
    /// What has no answer yet, and when each was last sent.
    waiting: VecDeque<(Said, f64)>,
    /// Which files `Link::content` holds.
    content: String,
    /// What to show once its files are here.
    next: Option<(String, View)>,
    /// The last view on this connection, which the next changes are to.
    last: Option<Last>,
    clock: Clock,
    /// Questions about the time on this connection, and when the last one was
    /// asked and whether it was answered.
    asked: u32,
    asked_at: f64,
    answered: bool,
    /// Connections that failed in a row.
    failures: u32,
}

struct Last {
    number: u64,
    view: serde_json::Value,
    code: String,
    content: String,
}

struct Socket {
    socket: WebSocket,
    _message: Closure<dyn FnMut(MessageEvent)>,
    _close: Closure<dyn FnMut(CloseEvent)>,
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.socket.set_onmessage(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}

fn id_of(said: &Said) -> Option<Uuid> {
    match said {
        Said::Ping { .. } | Said::Voice(_) => None,
        Said::Asked(asked) => Some(asked.command_id),
        Said::Chat(message) => Some(message.id),
    }
}

/// Only has to differ from this session's other recent commands.
pub fn new_id() -> Uuid {
    let part = || (js_sys::Math::random() * 4_294_967_296.0) as u32;
    let parts = [part(), part(), part(), part()].map(u32::to_be_bytes);
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&parts.concat());
    uuid::Builder::from_random_bytes(bytes).into_uuid()
}

impl Link {
    /// Connects to a session, until the page that asked goes away.
    pub fn open(code: String) -> Self {
        let link = Self {
            code: RwSignal::new(code),
            id: StoredValue::new(None),
            state: RwSignal::new(State::Opening),
            why: RwSignal::new(Why::NoSession),
            seen: RwSignal::new(None),
            content: RwSignal::new(None),
            refused: RwSignal::new(None),
            refusals: RwSignal::new(0),
            answers: RwSignal::new(0),
            doubt: RwSignal::new(None),
            chat: RwSignal::new(Vec::new()),
            unsent: RwSignal::new(None),
            passing: RwSignal::new(Vec::new()),
            placing: RwSignal::new(None),
            now: RwSignal::new(js_sys::Date::now() as i64),
            is_copy: false,
            round_trip: RwSignal::new(None),
            ahead: StoredValue::new(0),
            line: StoredValue::new_local(Line::default()),
        };
        link.enter();
        if let Ok(ticking) = set_interval_with_handle(move || link.tick(), TICK) {
            on_cleanup(move || ticking.clear());
        }
        on_cleanup(move || {
            link.line.try_update_value(|line| line.socket.take());
        });
        link
    }

    /// A board of its own, with nobody at the other end.
    pub fn copy(self, seen: Seen) -> Self {
        Self {
            state: RwSignal::new(State::Open),
            seen: RwSignal::new(Some(seen)),
            refused: RwSignal::new(None),
            doubt: RwSignal::new(None),
            passing: RwSignal::new(Vec::new()),
            is_copy: true,
            line: StoredValue::new_local(Line::default()),
            ..self
        }
    }

    pub fn id(self) -> Uuid {
        self.id.get_value().unwrap_or_default()
    }

    /// The server's clock at this moment.
    pub fn time(self) -> i64 {
        js_sys::Date::now() as i64 + self.ahead.try_get_value().unwrap_or_default()
    }

    fn out(self, why: Why) {
        self.why.set(why);
        self.state.set(State::Out);
    }

    /// Asks to be let in, which newcomers are as spectators.
    fn enter(self) {
        let code = self.code.get_untracked();
        spawn_local(async move {
            let answer = api::enter_session(&code).await;
            // They may have gone elsewhere in the meantime.
            if self.state.try_get_untracked().is_none() {
                return;
            }
            match answer {
                Ok(entered) => {
                    self.id.set_value(Some(entered.id));
                    self.connect();
                }
                Err(problem) => match problem.code {
                    ErrorCode::NotFound => self.out(Why::NoSession),
                    ErrorCode::RemovedFromSession => self.out(Why::Removed),
                    // That one takes them to sign in.
                    ErrorCode::SignedOut => {}
                    ErrorCode::ServerError => set_timeout(
                        move || {
                            if self.state.try_get_untracked().is_some() {
                                self.enter();
                            }
                        },
                        Duration::from_secs(2),
                    ),
                    _ => self.out(Why::KeptOut(problem.message)),
                },
            }
        });
    }

    fn connect(self) {
        let location = window().location();
        let (Ok(protocol), Ok(host)) = (location.protocol(), location.host()) else {
            return;
        };
        let protocol = if protocol == "https:" { "wss" } else { "ws" };
        let address = format!("{protocol}://{host}/api/sessions/{}/live", self.id());
        let Ok(socket) = WebSocket::new(&address) else {
            return self.lost(0);
        };
        let message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let text = event.data().as_string().unwrap_or_default();
            if let Ok(told) = serde_json::from_str(&text) {
                self.hear(told);
            }
        });
        let close = Closure::<dyn FnMut(CloseEvent)>::new(move |event: CloseEvent| {
            self.lost(event.code());
        });
        socket.set_onmessage(Some(message.as_ref().unchecked_ref()));
        socket.set_onclose(Some(close.as_ref().unchecked_ref()));
        self.line.try_update_value(|line| {
            line.last = None;
            line.socket = Some(Socket {
                socket,
                _message: message,
                _close: close,
            });
            (line.asked, line.asked_at, line.answered) = (0, 0.0, true);
        });
    }

    fn lost(self, code: u16) {
        let Some(was) = self.state.try_get_untracked() else {
            return;
        };
        match code {
            closed::SIGNED_OUT => return api::reload(),
            closed::REMOVED => return self.out(Why::Removed),
            closed::GONE => return self.out(Why::Deleted),
            closed::STORYTELLER_GONE => return self.out(Why::StorytellerGone),
            closed::TOO_MANY => return self.out(Why::OpenElsewhere),
            _ => {}
        }
        if was == State::Out {
            return;
        }
        if was == State::Open && code == closed::RECONNECT {
            self.state.set(State::Rejoining);
            self.after_a_while(Self::connect);
        } else if matches!(was, State::Open | State::Rejoining) {
            self.state.set(State::Lost);
            self.after_a_while(Self::connect);
        } else {
            // The browser doesn't say why it couldn't connect, so ask.
            self.look_for_the_session();
        }
    }

    /// Tries again later, and later still after each failure.
    fn after_a_while(self, next: fn(Self)) {
        let failures = self
            .line
            .try_update_value(|line| {
                line.failures += 1;
                line.failures
            })
            .unwrap_or_default();
        let wait: u64 = match failures {
            0 | 1 => 200,
            2 => 1000,
            3 => 2000,
            _ => 4000,
        };
        // Up to twice as long, so that everyone the server let go of at once
        // doesn't come back at once.
        let wait = wait + (js_sys::Math::random() * wait as f64) as u64;
        let wait = Duration::from_millis(wait);
        set_timeout(
            move || {
                let here = self.state.try_get_untracked();
                if here.is_some_and(|state| state != State::Out) {
                    next(self);
                }
            },
            wait,
        );
    }

    /// Someone away for long enough is let go of, even between entering and
    /// connecting. Entering again, with the code, says whether they may come
    /// back, and whether the session is there at all.
    fn look_for_the_session(self) {
        spawn_local(async move {
            // Someone signed out is sent to sign in.
            let found = api::session_here(self.id()).await;
            if self.state.try_get_untracked().is_none() {
                return;
            }
            match found {
                Err(problem) if problem.code == ErrorCode::NotFound => {
                    self.after_a_while(Self::enter);
                }
                _ => self.after_a_while(Self::connect),
            }
        });
    }

    fn hear(self, told: Told) {
        match told {
            Told::View {
                number,
                now,
                code,
                content,
                view,
            } => {
                let last = serde_json::to_value(&view).ok().map(|value| Last {
                    number,
                    view: value,
                    code: code.clone(),
                    content: content.clone(),
                });
                self.line.update_value(|line| line.last = last);
                self.see(now, code, content, view);
            }
            Told::Changes {
                number,
                now,
                changes,
            } => {
                let next = self.line.try_update_value(|line| {
                    let last = line.last.as_mut()?;
                    let fits =
                        last.number + 1 == number && changes::apply(&mut last.view, &changes);
                    let view = fits.then(|| serde_json::from_value(last.view.clone()).ok());
                    match view.flatten() {
                        Some(view) => {
                            last.number = number;
                            Some((last.code.clone(), last.content.clone(), view))
                        }
                        None => {
                            line.last = None;
                            None
                        }
                    }
                });
                match next.flatten() {
                    Some((code, content, view)) => self.see(now, code, content, view),
                    // Whatever went wrong, a whole view comes after connecting again.
                    None => {
                        self.line.try_update_value(|line| line.socket.take());
                        self.lost(0);
                    }
                }
            }
            Told::Chat { afresh, messages } => self.chat.update(|chat| {
                if afresh {
                    chat.clear();
                }
                chat.extend(messages);
            }),
            Told::Passed { from, to, length } => self.pass(from, to, length),
            Told::Voice {
                state,
                here,
                aside,
                watch,
            } => {
                self.placing.set(Some(Placing {
                    state,
                    here,
                    aside,
                    watch,
                }));
            }
            Told::Pong { ping, now } => {
                let here = js_sys::Date::now() as i64;
                self.round_trip
                    .set(Some(here - ping).filter(|took| *took >= 0));
                let ahead = self.line.try_update_value(|line| {
                    line.answered = true;
                    line.clock.heard(ping, now, here);
                    line.clock.ahead()
                });
                if let Some(ahead) = ahead.flatten() {
                    self.ahead.set_value(ahead);
                }
            }
            Told::Accepted { command_id } => drop(self.answered(command_id)),
            Told::Rejected { command_id, reason } => {
                match self.answered(command_id) {
                    Some(Said::Chat(message)) => return self.unsent.set(Some((message, reason))),
                    // The hand shows where it is. Too late is nothing to read about.
                    Some(Said::Asked(Asked {
                        command: Command::RaiseHand { .. },
                        ..
                    })) => return,
                    _ => {}
                }
                self.refusals.update(|count| *count += 1);
                self.refused.set(Some(reason));
            }
            Told::Warning {
                command_id,
                warnings,
            } => {
                self.refusals.update(|count| *count += 1);
                if let Some(Said::Asked(asked)) = self.answered(command_id) {
                    self.doubt.set(Some((asked.command, warnings)));
                }
            }
        }
    }

    /// The address stays right for whoever loads the page again.
    /// Shows a view, once its files are here.
    fn see(self, now: i64, code: String, content: String, view: View) {
        // Before the first answer about the time, this has to do.
        if self.line.with_value(|line| line.clock.ahead().is_none()) {
            self.ahead.set_value(now - js_sys::Date::now() as i64);
        }
        self.now.set(self.time());
        self.follow_the_code(code);
        let known = self.line.with_value(|line| line.content == content);
        if known {
            self.show(view);
        } else {
            self.fetch_content(content, view);
        }
    }

    fn follow_the_code(self, code: String) {
        if self.code.get_untracked() == code {
            return;
        }
        let address = format!("/sessions/{}", api::encode(&code));
        if let Ok(history) = window().history() {
            let state = history.state().unwrap_or_default();
            let _ = history.replace_state_with_url(&state, "", Some(&address));
        }
        self.code.set(code);
    }

    /// The board can't be drawn without its files.
    fn fetch_content(self, name: String, view: View) {
        let fetching = self.line.try_update_value(|line| {
            let before = line.next.replace((name.clone(), view));
            before.is_some_and(|(before, _)| before == name)
        });
        if fetching != Some(false) {
            return;
        }
        spawn_local(async move {
            let answer = api::session_content(self.id()).await;
            let next = self.line.try_update_value(|line| match &line.next {
                Some((next, _)) if *next == name => line.next.take(),
                // Other files have been chosen in the meantime.
                _ => None,
            });
            let Some(Some((name, view))) = next else {
                return;
            };
            match answer {
                Ok(content) => {
                    self.line.update_value(|line| line.content = name);
                    self.content.set(Some(Arc::new(content)));
                    self.show(view);
                }
                // Connecting again tries this again too.
                Err(_) => {
                    self.line.try_update_value(|line| line.socket.take());
                    self.lost(0);
                }
            }
        });
    }

    fn show(self, view: View) {
        let seen = Seen::from(view);
        // What was written comes again, with what someone's new part may see.
        let same = self.seen.with_untracked(|before| {
            before.as_ref().map(|one| one.you.kind) == Some(seen.you.kind)
        });
        if !same || self.state.get_untracked() != State::Open {
            self.chat.set(Vec::new());
        }
        self.seen.set(Some(seen));
        if self.state.get_untracked() != State::Open {
            self.state.set(State::Open);
            // The server forgets nothing it confirmed, so what it heard before
            // the line broke has no second effect.
            self.line.update_value(|line| {
                line.failures = 0;
                let Line {
                    socket, waiting, ..
                } = line;
                for (said, sent) in waiting {
                    *sent = js_sys::Date::now();
                    transmit(socket.as_ref(), said);
                }
            });
        }
    }

    fn answered(self, id: Uuid) -> Option<Said> {
        let said = self.line.try_update_value(|line| {
            let mut waiting = line.waiting.iter();
            let at = waiting.position(|(said, _)| id_of(said) == Some(id))?;
            line.waiting.remove(at).map(|(said, _)| said)
        });
        self.answers.update(|count| *count += 1);
        said.flatten()
    }

    fn tick(self) {
        let clock = js_sys::Date::now();
        self.now.set(self.time());
        if self.state.get_untracked() != State::Open {
            return;
        }
        let dead = self.line.try_update_value(|line| {
            let (said, late) = (line.waiting.front(), clock - ANSWER_WITHIN_MS);
            if said.is_some_and(|(_, sent)| *sent < late) || !line.answered && line.asked_at < late
            {
                return true;
            }
            let next = if line.asked < SOON {
                ASK_SOON_MS
            } else {
                ASK_LATER_MS
            };
            if line.answered && clock - line.asked_at >= next {
                (line.asked, line.asked_at, line.answered) = (line.asked + 1, clock, false);
                let ping = clock as i64;
                transmit(line.socket.as_ref(), &Said::Ping { ping });
            }
            false
        });
        if dead == Some(true) {
            self.line.update_value(|line| line.socket = None);
            self.lost(0);
        }
    }

    /// Whether everything sent so far has been answered.
    pub fn settled(self) -> bool {
        self.line.with_value(|line| line.waiting.is_empty())
    }

    pub fn send(self, command: Command) {
        if self.is_copy {
            let mut refused = None;
            self.seen.update(|seen| {
                if let Some(seen) = seen {
                    let board = Arc::make_mut(&mut seen.board);
                    refused = super::copy::change(board, self.content, &command).err();
                }
            });
            self.refused.set(refused.clone());
            if refused.is_some() {
                self.refusals.update(|count| *count += 1);
            }
            return;
        }
        self.insist(command, Vec::new());
    }

    /// Sends a command whose warnings the storyteller has seen.
    pub fn insist(self, command: Command, acknowledged: Vec<Warning>) {
        if self.state.get_untracked() != State::Open {
            return;
        }
        self.refused.set(None);
        self.say(Said::Asked(Asked {
            command_id: new_id(),
            command,
            acknowledged,
        }));
    }

    pub fn write(self, to: Talk, text: String) {
        self.unsent.set(None);
        let id = new_id();
        self.say(Said::Chat(NewMessage { id, to, text }));
    }

    /// Says something about this page's sound. It has no answer, and is worth nothing
    /// on the next connection.
    pub fn say_voice(self, said: VoiceSaid) {
        if self.state.try_get_untracked() == Some(State::Open) {
            self.line
                .with_value(|line| transmit(line.socket.as_ref(), &Said::Voice(said)));
        }
    }

    /// Shows a message on its way from one seat to another, until it is there. Its
    /// words stay a little after, for those who hear the page read.
    fn pass(self, from: Uuid, to: Uuid, length: u32) {
        let id = new_id();
        let passing = Passing {
            id,
            from,
            to,
            length,
        };
        self.passing.update(|all| all.push(passing));
        let gone = move || {
            self.passing
                .try_update(|all| all.retain(|one| one.id != id));
        };
        set_timeout(gone, Duration::from_millis(passing.takes() + 2_000));
    }

    fn say(self, said: Said) {
        self.line.update_value(|line| {
            transmit(line.socket.as_ref(), &said);
            line.waiting.push_back((said, js_sys::Date::now()));
        });
    }
}

/// Says nothing on a line that is closing. Commands go out again on the next.
fn transmit(socket: Option<&Socket>, said: &Said) {
    let open = socket.filter(|one| one.socket.ready_state() == web_sys::WebSocket::OPEN);
    if let (Some(socket), Ok(text)) = (open, serde_json::to_string(said)) {
        let _ = socket.socket.send_with_str(&text);
    }
}
