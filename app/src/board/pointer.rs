//! Where the pointer of a running vote is. Every browser works it out from the
//! server's clock, so nothing has to arrive at the right moment.

use leptos::leptos_dom::helpers::AnimationFrameRequestHandle;
use leptos::prelude::*;
use lots_types::sessions::game::{Pointer, Run};
use uuid::Uuid;

use super::desk::open_vote;
use super::link::Link;
use super::motion::moves;

/// How much of its time at each player the hand spends on the way there. After
/// that it stops for a moment.
const ON_THE_WAY: f64 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointing {
    /// The place of the seat whose choice locks next, in the circle. This goes on
    /// counting after a full round, so that the hand never turns back.
    pub turn: usize,
    /// Seconds until it moves. It is at the nominee until then.
    pub countdown: i64,
    pub paused: bool,
    /// Everyone has been asked.
    pub done: bool,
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
        done: pointer.is_done(),
    }
}

/// Where the hand is drawn: between two seats while it moves on.
fn swept(pointer: &Pointer, nominee: usize, now: i64) -> f64 {
    let Some(place) = pointer.place(now) else {
        return nominee as f64;
    };
    let moving = pointer.elapsed(now) - pointer.countdown_ms;
    let here = moving - pointer.per_seat_ms * place as i64;
    let way = (here as f64 / (pointer.per_seat_ms as f64 * ON_THE_WAY)).min(1.0);
    // Starts and stops gently.
    let way = way * way * (3.0 - 2.0 * way);
    (nominee + place) as f64 + way
}

#[derive(Clone, Copy)]
pub struct Hand {
    pub pointing: Memo<Option<Pointing>>,
    pub swept: Memo<Option<f64>>,
}

/// Nothing, unless a vote with a pointer is open.
pub fn follow(link: Link) -> Hand {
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
            vote.as_ref().is_some_and(|(pointer, _)| {
                !pointer.is_done() && matches!(pointer.run, Run::Running { .. })
            })
        })
    });
    let beat = RwSignal::new(());
    let next = StoredValue::new(None::<AnimationFrameRequestHandle>);
    let stop = move || {
        if let Some(next) = next.try_update_value(Option::take).flatten() {
            next.cancel();
        }
    };
    Effect::new(move |_| {
        stop();
        if running.get() {
            each_frame(beat, next);
        }
    });
    on_cleanup(stop);
    let still = !moves();
    Hand {
        pointing: Memo::new(move |_| {
            beat.track();
            vote.with(|vote| {
                let (pointer, nominee) = vote.as_ref()?;
                Some(pointing(pointer, *nominee, link.time()))
            })
        }),
        swept: Memo::new(move |_| {
            beat.track();
            vote.with(|vote| {
                let (pointer, nominee) = vote.as_ref()?;
                let now = link.time();
                Some(if still {
                    pointing(pointer, *nominee, now).turn as f64
                } else {
                    swept(pointer, *nominee, now)
                })
            })
        }),
    }
}

/// Keeps going until `next` is cancelled.
fn each_frame(beat: RwSignal<()>, next: StoredValue<Option<AnimationFrameRequestHandle>>) {
    let frame = move || {
        if beat.try_set(()).is_none() {
            each_frame(beat, next);
        }
    };
    next.try_set_value(request_animation_frame_with_handle(frame).ok());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_stops_at_each_player() {
        let pointer = Pointer {
            order: (0..4).map(Uuid::from_u128).collect(),
            countdown_ms: 3000,
            per_seat_ms: 1000,
            run: Run::Running { since: 0 },
            locked: 0,
            counts: Default::default(),
        };
        let at = |now| swept(&pointer, 2, now);
        assert_eq!((at(0), at(3000)), (2.0, 2.0));
        assert!((at(3375) - 2.5).abs() < 0.001);
        assert_eq!((at(3750), at(3999), at(4000)), (3.0, 3.0, 3.0));
        assert_eq!((at(6800), at(99_999)), (6.0, 6.0));
        // It never goes back.
        let way: Vec<f64> = (2900..7200).step_by(16).map(at).collect();
        assert!(way.is_sorted());
    }

    #[test]
    fn it_counts_down_at_the_nominee_and_then_goes_around_once() {
        let mut pointer = Pointer {
            order: (0..4).map(Uuid::from_u128).collect(),
            countdown_ms: 3000,
            per_seat_ms: 700,
            run: Run::Running { since: 1000 },
            locked: 0,
            counts: Default::default(),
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
        // The last one is the nominee again, and the hand stays there.
        assert_eq!(at(&pointer, 6100), (0, 6));
        assert_eq!(at(&pointer, 9999), (0, 6));
        pointer.run = Run::Paused { after_ms: 3700 };
        assert_eq!(at(&pointer, 99_999), (0, 4));
        assert!(pointing(&pointer, 2, 0).paused);
    }
}
