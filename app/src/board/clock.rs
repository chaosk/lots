//! Agreeing with the server on what time it is, so that the pointer is at the
//! same player on every screen.

/// How many measurements to choose from. Older ones are forgotten, because
/// clocks drift and computers sleep.
const KEPT: usize = 8;

/// Compares two clocks by asking the server for its time. An answer took some
/// time to arrive, so the fastest one says the most.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    /// How long each answer took, and how far ahead the server seemed then.
    measured: Vec<(i64, i64)>,
}

impl Clock {
    /// The server said that it was `there` between two moments here.
    pub fn heard(&mut self, asked: i64, there: i64, answered: i64) {
        let took = answered - asked;
        // Someone may have set this computer's clock in between.
        if took < 0 {
            return self.measured.clear();
        }
        if self.measured.len() == KEPT {
            self.measured.remove(0);
        }
        self.measured
            .push((took, there - i64::midpoint(asked, answered)));
    }

    /// How far the server's clock is ahead of this one. Nothing until it has
    /// answered.
    pub fn ahead(&self) -> Option<i64> {
        let fastest = self.measured.iter().min_by_key(|(took, _)| *took);
        fastest.map(|(_, ahead)| *ahead)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A browser whose clock is wrong, on a line that is slow in an uneven way.
    fn settle(wrong: i64, delays: &[(i64, i64)]) -> i64 {
        let mut clock = Clock::default();
        let mut now = 1_000_000;
        for (there, back) in delays {
            clock.heard(now + wrong, now + there, now + there + back + wrong);
            now += 200;
        }
        // What this browser thinks the server's clock says, against what it does.
        now + wrong + clock.ahead().unwrap() - now
    }

    #[test]
    fn browsers_with_slow_lines_and_wrong_clocks_agree() {
        let lines: [(i64, &[(i64, i64)]); 4] = [
            (0, &[(5, 5), (6, 4)]),
            (90_000, &[(150, 150), (420, 160), (151, 149)]),
            (-3_600_000, &[(40, 300), (900, 60), (55, 45), (60, 700)]),
            (250, &[(300, 900), (110, 130)]),
        ];
        for (wrong, delays) in lines {
            let off = settle(wrong, delays);
            assert!(off.abs() <= 10, "{off} ms off with {delays:?}");
        }
    }

    #[test]
    fn it_follows_a_clock_that_is_set_while_playing() {
        let mut clock = Clock::default();
        clock.heard(0, 50, 100);
        assert_eq!(clock.ahead(), Some(0));
        clock.heard(200, 250, 150);
        assert_eq!(clock.ahead(), None);
        for round in 0..KEPT as i64 + 1 {
            let at = 10_000 + round * 1000;
            clock.heard(at, at - 4000 + 60, at + 120);
        }
        assert_eq!(clock.ahead(), Some(-4000));
    }
}
