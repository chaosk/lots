//! Where the pointer of a running vote is. Every browser works it out from the
//! server's clock, so nothing has to arrive at the right moment.

use std::time::Duration;

use leptos::leptos_dom::helpers::IntervalHandle;
use leptos::prelude::*;
use lots_types::sessions::game::{Pointer, Run};
use uuid::Uuid;

use super::desk::open_vote;
use super::link::Link;

/// Often enough to look smooth.
const BEAT: Duration = Duration::from_millis(40);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointing {
    /// The place of the seat it is at, in the circle. This goes on counting after
    /// a full round, so that the pointer never turns back.
    pub turn: usize,
    /// Seconds until it moves. It is at the nominee until then.
    pub countdown: i64,
    pub paused: bool,
}

/// `nominee` is the place of their seat.
fn pointing(pointer: &Pointer, nominee: usize, now: i64) -> Pointing {
    let (turn, countdown) = match pointer.place(now) {
        Some(place) => (nominee + 1 + place, 0),
        None => {
            let left = pointer.countdown_ms - pointer.elapsed(now);
            (nominee, (left + 999).div_euclid(1000))
        }
    };
    Pointing {
        turn,
        countdown,
        paused: matches!(pointer.run, Run::Paused { .. }),
    }
}

/// Nothing, unless a vote with a pointer is open.
pub fn follow(link: Link) -> Memo<Option<Pointing>> {
    let vote = Memo::new(move |_| {
        link.seen.with(|seen| {
            let board = &seen.as_ref()?.board;
            let vote = open_vote(board)?;
            let place = |id: Uuid| board.seats.iter().position(|seat| seat.id == id);
            Some((vote.pointer.clone()?, place(vote.nominee)?))
        })
    });
    let running = Memo::new(move |_| {
        vote.with(|vote| {
            let pointer = vote.as_ref().map(|(pointer, _)| pointer);
            pointer.is_some_and(|pointer| matches!(pointer.run, Run::Running { .. }))
        })
    });
    let beat = RwSignal::new(());
    let beating = StoredValue::new(None::<IntervalHandle>);
    let stop = move || {
        if let Some(handle) = beating.try_update_value(Option::take).flatten() {
            handle.clear();
        }
    };
    Effect::new(move |_| {
        stop();
        if running.get() {
            let handle = set_interval_with_handle(
                move || {
                    let _ = beat.try_set(());
                },
                BEAT,
            );
            beating.set_value(handle.ok());
        }
    });
    on_cleanup(stop);
    Memo::new(move |_| {
        beat.track();
        vote.with(|vote| {
            let (pointer, nominee) = vote.as_ref()?;
            Some(pointing(pointer, *nominee, link.time()))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_down_at_the_nominee_and_then_goes_around_once() {
        let mut pointer = Pointer {
            order: (0..4).map(Uuid::from_u128).collect(),
            countdown_ms: 3000,
            per_seat_ms: 700,
            run: Run::Running { since: 1000 },
            locked: 0,
        };
        let at = |pointer: &Pointer, now| {
            let now = pointing(pointer, 2, now);
            (now.countdown, now.turn)
        };
        assert_eq!(at(&pointer, 1000), (3, 2));
        assert_eq!(at(&pointer, 3999), (1, 2));
        assert_eq!(at(&pointer, 4000), (0, 3));
        assert_eq!(at(&pointer, 4699), (0, 3));
        assert_eq!(at(&pointer, 4700), (0, 4));
        // The last one is the nominee again, until the server closes the vote.
        assert_eq!(at(&pointer, 6100), (0, 6));
        assert_eq!(at(&pointer, 9999), (0, 6));
        pointer.run = Run::Paused { after_ms: 3700 };
        assert_eq!(at(&pointer, 99_999), (0, 4));
        assert!(pointing(&pointer, 2, 0).paused);
    }
}
