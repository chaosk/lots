//! The live connection to a room. What the server confirmed is what the board
//! shows. While the connection is lost, the board can only be read.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::web_sys::{CloseEvent, MessageEvent, WebSocket};
use lots_types::ErrorCode;
use lots_types::rooms::command::{Command, Warning};
use lots_types::rooms::content::Content;
use lots_types::rooms::view::{Board, View};
use lots_types::rooms::{Asked, Told, closed};
use uuid::Uuid;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::api;

/// A command without an answer for this long means that the line is dead.
const ANSWER_WITHIN_MS: f64 = 6000.0;
const TICK: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Opening,
    Open,
    /// Trying to get back.
    Lost,
    /// The room isn't there, or isn't theirs.
    Gone,
}

#[derive(Clone, Copy)]
pub struct Link {
    code: StoredValue<String>,
    pub state: RwSignal<State>,
    pub board: RwSignal<Option<Arc<Board>>>,
    pub content: RwSignal<Option<Arc<Content>>>,
    /// Why the last command was refused.
    pub refused: RwSignal<Option<String>>,
    /// How many commands were refused, so that fields can go back.
    pub refusals: RwSignal<u32>,
    /// A command that breaks a usual rule, waiting for a yes.
    pub doubt: RwSignal<Option<(Command, Vec<Warning>)>>,
    /// The time on the server, several times a second.
    pub now: RwSignal<i64>,
    ahead: RwSignal<i64>,
    line: StoredValue<Line, LocalStorage>,
}

#[derive(Default)]
struct Line {
    socket: Option<Socket>,
    /// Commands without an answer, and when each was last sent.
    waiting: VecDeque<(Asked, f64)>,
    /// Which files `Link::content` holds.
    content: String,
    /// Connections that failed in a row.
    failures: u32,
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

/// Only has to differ from this room's other recent commands.
fn new_id() -> Uuid {
    let part = || (js_sys::Math::random() * 4_294_967_296.0) as u32;
    let parts = [part(), part(), part(), part()].map(u32::to_be_bytes);
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&parts.concat());
    uuid::Builder::from_random_bytes(bytes).into_uuid()
}

impl Link {
    /// Connects to a room, until the page that asked goes away.
    pub fn open(code: String) -> Self {
        let link = Self {
            code: StoredValue::new(code),
            state: RwSignal::new(State::Opening),
            board: RwSignal::new(None),
            content: RwSignal::new(None),
            refused: RwSignal::new(None),
            refusals: RwSignal::new(0),
            doubt: RwSignal::new(None),
            now: RwSignal::new(js_sys::Date::now() as i64),
            ahead: RwSignal::new(0),
            line: StoredValue::new_local(Line::default()),
        };
        link.connect();
        if let Ok(ticking) = set_interval_with_handle(move || link.tick(), TICK) {
            on_cleanup(move || ticking.clear());
        }
        on_cleanup(move || {
            link.line.try_update_value(|line| line.socket.take());
        });
        link
    }

    pub fn code(self) -> String {
        self.code.get_value()
    }

    fn connect(self) {
        let location = window().location();
        let (Ok(protocol), Ok(host)) = (location.protocol(), location.host()) else {
            return;
        };
        let protocol = if protocol == "https:" { "wss" } else { "ws" };
        let code = api::encode(&self.code());
        let address = format!("{protocol}://{host}/api/rooms/{code}/live");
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
            line.socket = Some(Socket {
                socket,
                _message: message,
                _close: close,
            });
        });
    }

    fn lost(self, code: u16) {
        let Some(was) = self.state.try_get_untracked() else {
            return;
        };
        match code {
            closed::SIGNED_OUT => return api::reload(),
            closed::GONE => return self.state.set(State::Gone),
            _ => {}
        }
        if was == State::Gone {
            return;
        }
        if was == State::Open {
            self.state.set(State::Lost);
        } else {
            // The browser doesn't say why it couldn't connect, so ask.
            self.look_for_the_room();
        }
        let failures = self
            .line
            .try_update_value(|line| {
                line.failures += 1;
                line.failures
            })
            .unwrap_or_default();
        let wait = Duration::from_millis(match failures {
            0 | 1 => 200,
            2 => 1000,
            3 => 2000,
            _ => 4000,
        });
        set_timeout(
            move || {
                let here = self.state.try_get_untracked();
                if here.is_some_and(|state| state != State::Gone) {
                    self.connect();
                }
            },
            wait,
        );
    }

    fn look_for_the_room(self) {
        spawn_local(async move {
            // Someone signed out is sent to sign in.
            let found = api::room_content(&self.code()).await;
            if matches!(found, Err(problem) if problem.code == ErrorCode::NotFound) {
                self.state.try_set(State::Gone);
            }
        });
    }

    fn hear(self, told: Told) {
        match told {
            Told::View {
                now, content, view, ..
            } => {
                let View::Storyteller(board) = view;
                self.ahead.set(now - js_sys::Date::now() as i64);
                self.now.set(now);
                let known = self.line.with_value(|line| line.content == content);
                if known {
                    self.show(board);
                } else {
                    self.fetch_content(content, board);
                }
            }
            Told::Accepted { command_id } => drop(self.answered(command_id)),
            Told::Rejected { command_id, reason } => {
                self.answered(command_id);
                self.refusals.update(|count| *count += 1);
                self.refused.set(Some(reason));
            }
            Told::Warning {
                command_id,
                warnings,
            } => {
                self.refusals.update(|count| *count += 1);
                if let Some(asked) = self.answered(command_id) {
                    self.doubt.set(Some((asked.command, warnings)));
                }
            }
        }
    }

    /// The board can't be drawn without its files.
    fn fetch_content(self, name: String, board: Box<Board>) {
        spawn_local(async move {
            match api::room_content(&self.code()).await {
                Ok(content) => {
                    if self.state.try_get_untracked().is_none() {
                        return;
                    }
                    self.line.update_value(|line| line.content = name);
                    self.content.set(Some(Arc::new(content)));
                    self.show(board);
                }
                // Connecting again tries this again too.
                Err(_) => {
                    self.line.try_update_value(|line| line.socket.take());
                    self.lost(0);
                }
            }
        });
    }

    fn show(self, board: Box<Board>) {
        self.board.set(Some(Arc::new(*board)));
        if self.state.get_untracked() != State::Open {
            self.state.set(State::Open);
            // The server forgets nothing it confirmed, so what it heard before
            // the line broke has no second effect.
            self.line.update_value(|line| {
                line.failures = 0;
                let Line {
                    socket, waiting, ..
                } = line;
                for (asked, sent) in waiting {
                    *sent = js_sys::Date::now();
                    transmit(socket.as_ref(), asked);
                }
            });
        }
    }

    fn answered(self, id: Uuid) -> Option<Asked> {
        self.line
            .try_update_value(|line| {
                let at = line
                    .waiting
                    .iter()
                    .position(|(asked, _)| asked.command_id == id)?;
                line.waiting.remove(at).map(|(asked, _)| asked)
            })
            .flatten()
    }

    fn tick(self) {
        let clock = js_sys::Date::now();
        self.now.set(clock as i64 + self.ahead.get_untracked());
        let dead = self.line.with_value(|line| {
            line.waiting
                .front()
                .is_some_and(|(_, sent)| clock - sent > ANSWER_WITHIN_MS)
        });
        if dead && self.state.get_untracked() == State::Open {
            self.line.update_value(|line| line.socket = None);
            self.lost(0);
        }
    }

    /// Whether everything sent so far has been answered.
    pub fn settled(self) -> bool {
        self.line.with_value(|line| line.waiting.is_empty())
    }

    pub fn send(self, command: Command) {
        self.insist(command, Vec::new());
    }

    /// Sends a command whose warnings the storyteller has seen.
    pub fn insist(self, command: Command, acknowledged: Vec<Warning>) {
        if self.state.get_untracked() != State::Open {
            return;
        }
        self.refused.set(None);
        let asked = Asked {
            command_id: new_id(),
            command,
            acknowledged,
        };
        self.line.update_value(|line| {
            transmit(line.socket.as_ref(), &asked);
            line.waiting.push_back((asked, js_sys::Date::now()));
        });
    }
}

fn transmit(socket: Option<&Socket>, asked: &Asked) {
    if let (Some(socket), Ok(text)) = (socket, serde_json::to_string(asked)) {
        let _ = socket.socket.send_with_str(&text);
    }
}
