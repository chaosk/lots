pub mod account;
pub mod admin;
pub mod file;
pub mod home;
pub mod library;
pub mod open_link;
pub mod session;
pub mod sign_in;
pub mod welcome;

use leptos::html::Input;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_query_map;
use lots_types::ErrorCode;

use crate::Person;
use crate::api::{Answer, Problem};

/// Whether the browser has taken over the page. Until then a form would submit
/// itself the old way, putting what was typed in the address bar, so its
/// button waits.
pub fn awake() -> ReadSignal<bool> {
    let (awake, wake) = signal(false);
    Effect::new(move |_| wake.set(true));
    awake
}

/// What is in a field now. Fields are read when a form is sent, not followed
/// with a signal, which would erase anything typed before the page woke up.
pub fn typed(field: NodeRef<Input>) -> String {
    field
        .get_untracked()
        .map(|field| field.value())
        .unwrap_or_default()
}

/// A request that one part of a page makes, and how it went.
#[derive(Clone, Copy)]
pub struct Task {
    pub busy: RwSignal<bool>,
    pub trouble: RwSignal<Option<Problem>>,
    awake: ReadSignal<bool>,
    turn: StoredValue<u32>,
    /// Whether something changed while it was being sent.
    queued: StoredValue<bool>,
}

impl Task {
    pub fn new() -> Self {
        Self {
            busy: RwSignal::new(false),
            trouble: RwSignal::new(None),
            awake: awake(),
            turn: StoredValue::new(0),
            queued: StoredValue::new(false),
        }
    }

    /// Runs a request, then `done` if it worked. Does nothing while another is
    /// still running.
    pub fn run<T: 'static>(
        self,
        request: impl Future<Output = Answer<T>> + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.trouble.set(None);
        spawn_local(async move {
            match request.await {
                Ok(answer) => done(answer),
                Err(problem) => self.trouble.set(Some(problem)),
            }
            self.busy.set(false);
        });
    }

    /// Sends what `newest` gives, one request at a time. A change made while one
    /// is on its way is sent after it, as it is by then, so changes arrive in
    /// order and the last one wins, and nothing has to wait to be changed.
    pub fn send_newest<T: 'static, A: 'static, F: Future<Output = Answer<A>> + 'static>(
        self,
        newest: impl Fn() -> Option<T> + 'static,
        send: impl Fn(T) -> F + 'static,
    ) {
        if self.busy.get_untracked() {
            self.queued.set_value(true);
            return;
        }
        let Some(first) = newest() else {
            return;
        };
        self.busy.set(true);
        self.trouble.set(None);
        spawn_local(async move {
            let mut next = first;
            loop {
                if let Err(problem) = send(next).await {
                    _ = self.trouble.try_set(Some(problem));
                }
                // The page may also be gone by now.
                if self.queued.try_get_value() != Some(true) {
                    break;
                }
                self.queued.set_value(false);
                match newest() {
                    Some(now) => next = now,
                    None => break,
                }
            }
            _ = self.busy.try_set(false);
        });
    }

    /// Runs a request that replaces any still running, whose answers are then
    /// ignored. For showing what the address asks for, which can change again
    /// before the first answer.
    pub fn run_latest<T: 'static>(
        self,
        request: impl Future<Output = Answer<T>> + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        self.turn.update_value(|turn| *turn += 1);
        let turn = self.turn.get_value();
        self.busy.set(true);
        self.trouble.set(None);
        spawn_local(async move {
            let answer = request.await;
            // The page may also be gone by now.
            if self.turn.try_get_value() != Some(turn) {
                return;
            }
            match answer {
                Ok(answer) => done(answer),
                Err(problem) => self.trouble.set(Some(problem)),
            }
            self.busy.set(false);
        });
    }

    /// Whether its buttons should wait.
    pub fn waits(self) -> bool {
        !self.awake.get() || self.busy.get()
    }

    /// Whether the browser has taken over the page.
    pub fn ready(self) -> bool {
        self.awake.get()
    }

    pub fn refuse(self, message: &str) {
        self.trouble.set(Some(Problem {
            code: ErrorCode::InvalidRequest,
            message: message.into(),
            retry_after_seconds: None,
            errors: Vec::new(),
        }));
    }
}

/// Said while what `task` asked for is on its way, once that takes a moment,
/// unless asking went wrong, which `Trouble` says instead.
#[component]
pub fn Loading(task: Task, what: &'static str) -> impl IntoView {
    view! {
        <Show when=move || task.trouble.with(Option::is_none)>
            <p class="loading" role="status">
                <span class="loading-dots" aria-hidden="true">
                    <span></span>
                    <span></span>
                    <span></span>
                </span>
                {what}
            </p>
        </Show>
    }
}

/// What went wrong, read out as soon as it appears.
#[component]
pub fn Trouble(task: Task) -> impl IntoView {
    let text = move || {
        let problem = task.trouble.get()?;
        Some(match problem.retry_after_seconds {
            Some(seconds) => {
                let minutes = seconds.div_ceil(60);
                let unit = if minutes == 1 { "minute" } else { "minutes" };
                format!("Too many requests. Try again in {minutes} {unit}.")
            }
            None => problem.message,
        })
    };
    view! { <p class="trouble" role="alert">{text}</p> }
}

/// What went wrong on the way back to this page, such as on Discord. The
/// address names one of our own codes, and nothing else from it is shown.
#[component]
pub fn ReturnTrouble() -> impl IntoView {
    let query = use_query_map();
    move || {
        let name = query.with(|query| query.get("problem"))?;
        let code: ErrorCode = serde_json::from_value(name.into()).ok()?;
        Some(view! { <p class="trouble" role="alert">{code.message()}</p> })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    SignedOut,
    Nameless,
    Member,
}

/// A page for members. Anyone else signs in, or chooses a name, in its place
/// and then gets the page they asked for.
#[component]
pub fn ForMembers(children: ChildrenFn) -> impl IntoView {
    let Person(person) = expect_context();
    let stage = Memo::new(move |_| {
        person.with(|me| match me {
            None => Stage::SignedOut,
            Some(me) if me.display_name.is_none() => Stage::Nameless,
            Some(_) => Stage::Member,
        })
    });
    move || match stage.get() {
        Stage::SignedOut => view! { <sign_in::SignIn/> }.into_any(),
        Stage::Nameless => view! { <welcome::Welcome/> }.into_any(),
        Stage::Member => children().into_any(),
    }
}
