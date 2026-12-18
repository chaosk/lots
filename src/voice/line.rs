//! One session's line to the voice server. The session says how things should
//! be and never waits. A worker makes it so, and tries again until it is.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use lots_core::talk::Sends;
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until, timeout};
use uuid::Uuid;

use super::{Removal, Voice};
use crate::clock::Clock;
use crate::error::Result;

/// How long someone who is elsewhere now has to leave by themselves.
const LEAVE_WITHIN: Duration = Duration::from_secs(3);
/// How long the end of a night waits for its chats to close.
const CLOSE_WITHIN: Duration = Duration::from_secs(1);
const TRY_AGAIN_AFTER: [Duration; 4] = [
    Duration::from_millis(200),
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
];

/// How things should be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    /// By their names at the voice server.
    pub conversations: BTreeMap<String, Conversation>,
    /// Everyone in the session. Others are taken out at once.
    pub known: BTreeSet<Uuid>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conversation {
    /// Goes up when the voice server may have lost it.
    pub again: u32,
    pub people: BTreeMap<Uuid, Person>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Person {
    pub sends: Sends,
    /// Once their browser said that it is connected: another number each time.
    pub arrived: Option<u64>,
}

/// How things are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Conversations that exist, each with the `again` it was opened for.
    pub open: BTreeMap<String, u32>,
    /// Whether the voice server doesn't do what it is told.
    pub failing: bool,
}

pub struct Line {
    wanted: watch::Sender<Wanted>,
    report: watch::Receiver<Report>,
}

impl Line {
    pub fn new(voice: Voice, clock: Clock) -> Self {
        let (wanted, wants) = watch::channel(Wanted::default());
        let (reports, report) = watch::channel(Report::default());
        tokio::spawn(work(voice, clock, wants, reports));
        Self { wanted, report }
    }

    pub fn want(&self, wanted: Wanted) {
        self.wanted.send_if_modified(|before| {
            let changed = *before != wanted;
            *before = wanted;
            changed
        });
    }

    pub fn report(&self) -> Report {
        self.report.borrow().clone()
    }

    /// Hears about every new report.
    pub fn reports(&self) -> watch::Receiver<Report> {
        self.report.clone()
    }

    /// Closes these before anything else happens, but doesn't wait for a voice
    /// server that is slow.
    pub async fn close_first(&self, names: &BTreeSet<String>) {
        self.wanted.send_modify(|wanted| {
            wanted.conversations.retain(|name, _| !names.contains(name));
        });
        let mut report = self.report.clone();
        let closed = report.wait_for(|report| !report.open.keys().any(|one| names.contains(one)));
        if timeout(CLOSE_WITHIN, closed).await.is_err() {
            tracing::warn!("a night ended before its chats were closed");
        }
    }
}

/// What the voice server was told so far.
#[derive(Default)]
struct Told {
    conversations: BTreeMap<String, Open>,
}

#[derive(Default)]
struct Open {
    again: u32,
    people: BTreeMap<Uuid, There>,
}

struct There {
    /// What they were allowed since they arrived, if anything.
    sends: Sends,
    arrived: Option<u64>,
    /// When they have to be gone, once they belong elsewhere.
    until: Option<Instant>,
}

async fn work(
    voice: Voice,
    clock: Clock,
    mut wants: watch::Receiver<Wanted>,
    reports: watch::Sender<Report>,
) {
    let mut told = Told::default();
    let mut failures: usize = 0;
    loop {
        let wanted = wants.borrow_and_update().clone();
        let outcome = told.follow(&voice, &clock, &wanted).await;
        if let Err(err) = &outcome {
            if failures == 0 {
                tracing::warn!("the voice server didn't follow: {err}");
            }
            failures += 1;
        } else {
            failures = 0;
        }
        let open = told.conversations.iter();
        let report = Report {
            open: open.map(|(name, one)| (name.clone(), one.again)).collect(),
            failing: failures > 0,
        };
        reports.send_if_modified(|before| {
            let changed = *before != report;
            *before = report;
            changed
        });
        let retry = failures
            .checked_sub(1)
            .map(|tries| TRY_AGAIN_AFTER[tries.min(TRY_AGAIN_AFTER.len() - 1)])
            .map(|wait| Instant::now() + wait);
        let next = retry.or_else(|| told.next_leaving());
        tokio::select! {
            changed = wants.changed() => {
                if changed.is_err() {
                    break;
                }
            }
            () = until(next) => {}
        }
    }
    // Nobody has the session open any more.
    for name in told.conversations.keys() {
        if let Err(err) = voice.close(name).await {
            tracing::warn!("a conversation stays open for now: {err}");
        }
    }
}

async fn until(then: Option<Instant>) {
    match then {
        Some(then) => sleep_until(then).await,
        None => std::future::pending().await,
    }
}

/// Keeps the first failure, and goes on.
struct Outcome(Result<()>);

impl Outcome {
    /// Whether it worked.
    fn note<T>(&mut self, result: Result<T>) -> Option<T> {
        match result {
            Ok(done) => Some(done),
            Err(err) => {
                if self.0.is_ok() {
                    self.0 = Err(err);
                }
                None
            }
        }
    }
}

impl Told {
    fn next_leaving(&self) -> Option<Instant> {
        let people = self
            .conversations
            .values()
            .flat_map(|one| one.people.values());
        people.filter_map(|one| one.until).min()
    }

    /// Does whatever is missing. What stops someone comes first.
    async fn follow(&mut self, voice: &Voice, clock: &Clock, wanted: &Wanted) -> Result<()> {
        let mut outcome = Outcome(Ok(()));

        let names: Vec<String> = self.conversations.keys().cloned().collect();
        for name in names {
            if !wanted.conversations.contains_key(&name)
                && outcome.note(voice.close(&name).await).is_some()
            {
                self.conversations.remove(&name);
            }
        }
        for (name, open) in &mut self.conversations {
            let Some(goal) = wanted.conversations.get(name) else {
                continue;
            };
            open.stop(voice, clock, wanted, name, goal, &mut outcome)
                .await;
        }

        for (name, goal) in &wanted.conversations {
            let open = self.conversations.get(name);
            if open.is_none_or(|open| open.again != goal.again)
                && outcome.note(voice.open(name).await).is_some()
            {
                let open = self.conversations.entry(name.clone()).or_default();
                open.again = goal.again;
            }
            if let Some(open) = self.conversations.get_mut(name) {
                open.let_speak(voice, name, goal, &mut outcome).await;
            }
        }
        outcome.0
    }
}

impl Open {
    /// Takes people out who belong elsewhere, and permissions that they lost.
    async fn stop(
        &mut self,
        voice: &Voice,
        clock: &Clock,
        wanted: &Wanted,
        name: &str,
        goal: &Conversation,
        outcome: &mut Outcome,
    ) {
        let now = Instant::now();
        let mut gone = Vec::new();
        for (who, there) in &mut self.people {
            if let Some(person) = goal.people.get(who) {
                there.until = None;
                let sends = Sends {
                    microphone: there.sends.microphone && person.sends.microphone,
                    camera: there.sends.camera && person.sends.camera,
                    shown: there.sends.shown,
                };
                if sends != there.sends {
                    let allowed = voice.allow(name, *who, sends).await;
                    if outcome.note(allowed).is_some() {
                        there.sends = sends;
                    }
                }
                continue;
            }
            let removal = if wanted.known.contains(who) {
                Removal::Moved
            } else {
                Removal::ForGood
            };
            let arrived =
                |one: &Conversation| one.people.get(who).is_some_and(|one| one.arrived.is_some());
            let elsewhere = wanted.conversations.values().any(arrived);
            let until = there.until.get_or_insert(now + LEAVE_WITHIN);
            if removal == Removal::ForGood || elsewhere || *until <= now {
                let removed = voice.remove(name, *who, removal, clock.now()).await;
                if outcome.note(removed).is_some() {
                    gone.push(*who);
                }
            }
        }
        for who in gone {
            self.people.remove(&who);
        }
    }

    async fn let_speak(
        &mut self,
        voice: &Voice,
        name: &str,
        goal: &Conversation,
        outcome: &mut Outcome,
    ) {
        for (who, person) in &goal.people {
            // A pass only lets them listen.
            let listening = Sends {
                shown: person.sends.shown,
                ..Sends::default()
            };
            let there = self.people.entry(*who).or_insert(There {
                sends: listening,
                arrived: None,
                until: None,
            });
            if person.arrived.is_none() {
                continue;
            }
            if there.arrived != person.arrived {
                there.arrived = person.arrived;
                there.sends = listening;
            }
            if there.sends != person.sends
                && let Some(true) = outcome.note(voice.allow(name, *who, person.sends).await)
            {
                // Otherwise they have left again, and their browser will say so.
                there.sends = person.sends;
            }
        }
    }
}
