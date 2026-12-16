//! The current time, which tests can move forward.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{DateTime, Duration, Utc};

#[derive(Clone, Default)]
pub struct Clock {
    seconds_ahead: Arc<AtomicI64>,
}

impl Clock {
    pub fn now(&self) -> DateTime<Utc> {
        Utc::now() + Duration::seconds(self.seconds_ahead.load(Ordering::Relaxed))
    }

    pub fn advance(&self, by: Duration) {
        self.seconds_ahead
            .fetch_add(by.num_seconds(), Ordering::Relaxed);
    }
}
