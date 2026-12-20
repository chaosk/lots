//! One session's line to the voice server. The session says how things should
//! be and never waits. A worker makes it so, and tries again until it is.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use jiff::Timestamp;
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
    /// Who was given passes to each, and when the last of them was made, while
    /// they still work. Whoever doesn't belong there any more loses them, even if
    /// they were never there.
    pub passes: BTreeMap<String, BTreeMap<Uuid, Timestamp>>,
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
    /// Passes made up to then no longer work.
    taken_back: BTreeMap<Uuid, Timestamp>,
}

struct There {
    /// What they were allowed since they arrived, if anything.
    sends: Sends,
    arrived: Option<u64>,
    /// When they have to be gone, once they belong elsewhere.
    until: Option<Instant>,
    /// When the last pass they were given was made, if it is known.
    pass: Option<Timestamp>,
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
            open.remember(wanted, name, None);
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
                // Old passes work again. Whoever has one and doesn't belong there is
                // taken out once they could have left by themselves.
                open.remember(wanted, name, Some(Instant::now() + LEAVE_WITHIN));
            }
            if let Some(open) = self.conversations.get_mut(name) {
                open.let_speak(voice, name, goal, &mut outcome).await;
            }
        }
        outcome.0
    }
}

impl Open {
    /// Counts in everyone who was given a pass here that still works, so that
    /// it can be taken back.
    fn remember(&mut self, wanted: &Wanted, name: &str, until: Option<Instant>) {
        let passes = wanted.passes.get(name);
        self.taken_back
            .retain(|who, _| passes.is_some_and(|passes| passes.contains_key(who)));
        for (who, made) in passes.into_iter().flatten() {
            if self.taken_back.get(who).is_some_and(|back| back >= made) {
                continue;
            }
            let there = self.people.entry(*who).or_insert(There {
                sends: Sends::default(),
                arrived: None,
                until,
                pass: None,
            });
            there.pass = there.pass.max(Some(*made));
        }
    }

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
                let at = clock.now();
                // A pass from the second of a move still works, so it waits a second.
                let made_now = |made: &Timestamp| made.as_second() >= at.as_second();
                if removal == Removal::Moved && there.pass.as_ref().is_some_and(made_now) {
                    *until = now + Duration::from_secs(1);
                    continue;
                }
                let removed = voice.remove(name, *who, removal, at).await;
                if outcome.note(removed).is_some() {
                    gone.push((*who, there.pass));
                }
            }
        }
        for (who, pass) in gone {
            self.people.remove(&who);
            if let Some(pass) = pass {
                self.taken_back.insert(who, pass);
            }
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
                pass: None,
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
