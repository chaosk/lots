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

pub fn browser_error(kind: &'static str) {
    METRICS
        .browser_errors
        .add(1, &[KeyValue::new("kind", kind)]);
}
