//! Stands in for the voice server in tests, and remembers what it was told.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lots_core::talk::Sends;
use uuid::Uuid;

use super::Removal;
use crate::error::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    Open(String),
    Close(String),
    Allow(String, Uuid, Sends),
    Remove(String, Uuid, Removal),
}

#[derive(Clone, Default)]
pub struct Recorder(Arc<Mutex<Inner>>);

#[derive(Default)]
struct Inner {
    orders: Vec<Order>,
    down: bool,
    slow: Option<Duration>,
}

impl Recorder {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn note(&self, order: Order) -> Result<()> {
        let mut inner = self.inner();
        if inner.down {
            return Err(Error::Internal("the voice server is down".into()));
        }
        inner.orders.push(order);
        Ok(())
    }

    pub(super) fn pass(&self, conversation: &str, who: Uuid, shown: bool) -> String {
        format!("{conversation} {who} {shown}")
    }

    /// Everything it was told so far.
    pub fn orders(&self) -> Vec<Order> {
        self.inner().orders.clone()
    }

    /// Takes as long as a slow voice server would, if it is set to.
    pub(super) async fn wait(&self) {
        let slow = self.inner().slow;
        if let Some(slow) = slow {
            tokio::time::sleep(slow).await;
        }
    }

    /// Makes every answer take this long.
    pub fn set_slow(&self, slow: Option<Duration>) {
        self.inner().slow = slow;
    }

    /// While down, it refuses everything.
    pub fn set_down(&self, down: bool) {
        self.inner().down = down;
    }
}
