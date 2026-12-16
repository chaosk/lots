//! The countdown. It is only for people to look at: nothing happens when it
//! runs out.

use super::{Outcome, Table, Timer};
use crate::command::Rejection;

const LONGEST: u32 = 3 * 60 * 60;

fn milliseconds(seconds: u32) -> Result<i64, Rejection> {
    if (1..=LONGEST).contains(&seconds) {
        Ok(i64::from(seconds) * 1000)
    } else {
        Err(Rejection::BadTime)
    }
}

impl Table<'_, '_> {
    pub(super) fn start_timer(&mut self, seconds: u32) -> Outcome {
        let ends_at = self.given.now + milliseconds(seconds)?;
        self.game.timer = Timer::Running { ends_at };
        Ok(())
    }

    pub(super) fn pause_timer(&mut self) -> Outcome {
        if let Timer::Running { ends_at } = self.game.timer {
            let left_ms = (ends_at - self.given.now).max(0);
            self.game.timer = Timer::Paused { left_ms };
        }
        self.going()
    }

    pub(super) fn resume_timer(&mut self) -> Outcome {
        if let Timer::Paused { left_ms } = self.game.timer {
            let ends_at = self.given.now + left_ms;
            self.game.timer = Timer::Running { ends_at };
        }
        self.going()
    }

    pub(super) fn extend_timer(&mut self, seconds: u32) -> Outcome {
        let more = milliseconds(seconds)?;
        let longest = i64::from(LONGEST) * 1000;
        match &mut self.game.timer {
            Timer::Stopped => {}
            Timer::Paused { left_ms } => *left_ms = (*left_ms + more).min(longest),
            Timer::Running { ends_at } => {
                let now = self.given.now;
                *ends_at = ((*ends_at).max(now) + more).min(now + longest);
            }
        }
        self.going()
    }

    fn going(&self) -> Outcome {
        match self.game.timer {
            Timer::Stopped => Err(Rejection::NoTimer),
            _ => Ok(()),
        }
    }
}
