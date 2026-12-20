//! The current time, which tests can move forward.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use jiff::{SignedDuration, Timestamp};

#[derive(Clone, Default)]
pub struct Clock {
    seconds_ahead: Arc<AtomicI64>,
}

impl Clock {
    pub fn now(&self) -> Timestamp {
        Timestamp::now() + SignedDuration::from_secs(self.seconds_ahead.load(Ordering::Relaxed))
    }

    pub fn advance(&self, by: SignedDuration) {
        self.seconds_ahead
            .fetch_add(by.as_secs(), Ordering::Relaxed);
    }
}
