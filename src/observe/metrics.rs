//! What LOTS counts, sent once a minute when metrics are exported. See
//! SELF-HOSTING.md for the list.

use std::sync::{LazyLock, OnceLock};
use std::time::Duration;

use opentelemetry::KeyValue;
use opentelemetry::global;
use opentelemetry::metrics::{Counter, Histogram, ObservableGauge, UpDownCounter};

use super::SERVICE;

/// How a command ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It changed the game.
    Accepted,
    /// It would break a usual rule, and waits to be sent again.
    Warned,
    /// It can't be done.
    Rejected,
    /// It couldn't be saved.
    Failed,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Warned => "warned",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
        }
    }
}

struct Metrics {
    commands: Counter<u64>,
    command_time: Histogram<f64>,
    windows: UpDownCounter<i64>,
    browser_errors: Counter<u64>,
    save_time: Histogram<f64>,
    state_size: Histogram<u64>,
    show_time: Histogram<f64>,
    check_time: Histogram<f64>,
    message_size: Histogram<u64>,
    behind: Counter<u64>,
    overtaken: Counter<u64>,
}

/// From a millisecond to five seconds.
fn seconds() -> Vec<f64> {
    vec![
        0.0001, 0.00025, 0.0005, 0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5,
        5.0,
    ]
}

/// From a hundred bytes to four megabytes.
fn bytes() -> Vec<f64> {
    vec![
        100.0,
        256.0,
        1024.0,
        4096.0,
        16_384.0,
        65_536.0,
        262_144.0,
        1_048_576.0,
        4_194_304.0,
    ]
}

static METRICS: LazyLock<Metrics> = LazyLock::new(|| {
    let meter = global::meter(SERVICE);
    let windows = meter
        .i64_up_down_counter("lots.windows")
        .with_description("Open live connections: a browser tab on a session")
        .build();
    // From nothing, so that the series is there before anyone comes.
    windows.add(0, &[]);
    Metrics {
        commands: meter
            .u64_counter("lots.commands")
            .with_description("Commands people sent to sessions")
            .build(),
        command_time: meter
            .f64_histogram("lots.command.duration")
            .with_unit("s")
            .with_description("How long a command took, saving included")
            .with_boundaries(vec![
                0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0,
            ])
            .build(),
        windows,
        browser_errors: meter
            .u64_counter("lots.browser.errors")
            .with_description("Panics reported by browsers, most often hydration mismatches")
            .build(),
        save_time: meter
            .f64_histogram("lots.session.save.duration")
            .with_unit("s")
            .with_description("How long writing a session to the database took")
            .with_boundaries(seconds())
            .build(),
        state_size: meter
            .u64_histogram("lots.session.state.size")
            .with_unit("By")
            .with_description("How much of a session each save wrote, night messages apart")
            .with_boundaries(bytes())
            .build(),
        show_time: meter
            .f64_histogram("lots.session.show.duration")
            .with_unit("s")
            .with_description("How long making and sending everyone's view of a change took")
            .with_boundaries(seconds())
            .build(),
        check_time: meter
            .f64_histogram("lots.session.check.duration")
            .with_unit("s")
            .with_description("How long a running session's look at the database took")
            .with_boundaries(seconds())
            .build(),
        message_size: meter
            .u64_histogram("lots.message.size")
            .with_unit("By")
            .with_description("What was sent to browsers on live connections, one message each")
            .with_boundaries(bytes())
            .build(),
        behind: meter
            .u64_counter("lots.windows.behind")
            .with_description("Live connections let go of because the browser didn't keep up")
            .build(),
        overtaken: meter
            .u64_counter("lots.sessions.overtaken")
            .with_description(
                "Times a running session found it had been changed elsewhere, so everyone in \
                 it connected again",
            )
            .build(),
    }
});

/// Kept for as long as the process runs, so that its callback is asked.
static RUNNING: OnceLock<ObservableGauge<u64>> = OnceLock::new();

/// Reports how many sessions are running here, by asking each time.
pub fn watch_sessions(count: impl Fn() -> usize + Send + Sync + 'static) {
    let gauge = global::meter(SERVICE)
        .u64_observable_gauge("lots.sessions.running")
        .with_description("Sessions with a task on this server")
        .with_callback(move |observer| observer.observe(count() as u64, &[]))
        .build();
    let _ = RUNNING.set(gauge);
    LazyLock::force(&METRICS);
}

/// The pool's connections now: in use, idle, and how many tasks wait for one.
pub struct Pool {
    pub busy: usize,
    pub idle: usize,
    pub waiting: usize,
}

/// Kept for as long as the process runs, like [`RUNNING`].
static POOL: OnceLock<[ObservableGauge<u64>; 2]> = OnceLock::new();

/// Reports the database connections, by asking each time.
pub fn watch_pool(status: impl Fn() -> Pool + Send + Sync + 'static) {
    let status = std::sync::Arc::new(status);
    let meter = global::meter(SERVICE);
    let asked = status.clone();
    let connections = meter
        .u64_observable_gauge("lots.db.connections")
        .with_description("Database connections this server has, by `state` (busy or idle)")
        .with_callback(move |observer| {
            let pool = asked();
            observer.observe(pool.busy as u64, &[KeyValue::new("state", "busy")]);
            observer.observe(pool.idle as u64, &[KeyValue::new("state", "idle")]);
        })
        .build();
    let waiting = meter
        .u64_observable_gauge("lots.db.waiting")
        .with_description("Tasks waiting for a database connection")
        .with_callback(move |observer| observer.observe(status().waiting as u64, &[]))
        .build();
    let _ = POOL.set([connections, waiting]);
}

/// One command, of a kind such as `addReminder`.
pub fn command(kind: &str, outcome: Outcome, took: Duration) {
    let labels = [
        KeyValue::new("kind", kind.to_string()),
        KeyValue::new("outcome", outcome.name()),
    ];
    METRICS.commands.add(1, &labels);
    METRICS.command_time.record(took.as_secs_f64(), &labels);
}

pub fn window_opened() {
    METRICS.windows.add(1, &[]);
}

pub fn window_closed() {
    METRICS.windows.add(-1, &[]);
}

pub fn saved(took: Duration) {
    METRICS.save_time.record(took.as_secs_f64(), &[]);
}

/// A session written, of this many bytes.
pub fn state_written(size: usize) {
    METRICS.state_size.record(size as u64, &[]);
}

pub fn shown(took: Duration) {
    METRICS.show_time.record(took.as_secs_f64(), &[]);
}

pub fn checked(took: Duration) {
    METRICS.check_time.record(took.as_secs_f64(), &[]);
}

/// One message on a live connection, of this many bytes.
pub fn sent(size: usize) {
    METRICS.message_size.record(size as u64, &[]);
}

pub fn fell_behind() {
    METRICS.behind.add(1, &[]);
}

/// Another server, or a request beside the session's task, changed it first.
pub fn overtaken() {
    METRICS.overtaken.add(1, &[]);
}

pub fn browser_error(kind: &'static str) {
    METRICS
        .browser_errors
        .add(1, &[KeyValue::new("kind", kind)]);
}
