//! Votes over slow connections (SC-004 of specs/003-remote-sessions).

mod support;

use std::sync::Arc;
use std::time::Duration;

use lots_types::sessions::command::Command;
use lots_types::sessions::game::{Nomination, VoteState};
use lots_types::sessions::view::View;
use support::TestApp;
use support::live::{Live, asking};
use tokio::sync::Barrier;
use tokio::task::JoinSet;
use uuid::Uuid;

const SESSIONS: usize = 25;
/// In each session. Each has another nominator and nominee, so nobody is asked
/// whether they are sure.
const VOTES: usize = 4;

/// The vote that the player in this place asked for. Each asks for one, and only
/// storytellers are sent those from before the newest.
fn vote_of(view: &View, place: usize) -> Option<&Nomination> {
    let (votes, seat) = match view {
        View::Storyteller(board) => (&board.votes, board.seats.get(place)?.id),
        View::Player(view) => (&view.public.votes, view.public.seats.get(place)?.id),
        View::Spectator(view) => (&view.public.votes, view.public.seats.get(place)?.id),
    };
    votes.iter().find(|vote| vote.nominator == seat)
}

/// Who voted, once this vote is over.
async fn result(live: &mut Live, vote: usize) -> Vec<Uuid> {
    let over =
        |view: &View| vote_of(view, vote).is_some_and(|vote| vote.state == VoteState::Closed);
    live.sees(over).await;
    let seen = vote_of(live.view.as_ref().unwrap(), vote);
    let mut voters = seen.unwrap().voters.clone();
    voters.sort();
    voters
}

/// Delays that look random and are the same each time.
struct Delays(u64);

impl Delays {
    async fn wait(&mut self, at_most: u64) {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        tokio::time::sleep(Duration::from_millis((self.0 >> 33) % at_most)).await;
    }
}

/// Changes their mind for as long as they can. Gives each vote's result as
/// they saw it, and the last choice that they were told counts.
async fn vote(
    mut live: Live,
    mut delays: Delays,
    slowest: u64,
    together: Arc<Barrier>,
    finished: Arc<Barrier>,
) -> Vec<(Vec<Uuid>, bool)> {
    let mut seen = Vec::new();
    for vote in 0..VOTES {
        let started = |view: &View| vote_of(view, vote).is_some_and(|vote| vote.pointer.is_some());
        live.sees(started).await;
        let mut counts = false;
        loop {
            // Nothing is read while waiting either, so views pile up.
            delays.wait(slowest).await;
            let raised = !counts;
            let answer = live
                .ask(&asking(Command::RaiseHand {
                    raised,
                    hands: None,
                    sign: Default::default(),
                }))
                .await;
            if !matches!(answer, lots_types::sessions::Told::Accepted { .. }) {
                break;
            }
            counts = raised;
        }
        // Once the vote is closed, a raised hand only asks to speak.
        finished.wait().await;
        seen.push((result(&mut live, vote).await, counts));
        together.wait().await;
    }
    seen
}

#[tokio::test(flavor = "multi_thread")]
async fn every_screen_ends_with_the_same_choices() {
    let app = TestApp::start().await;
    let mut players = Vec::new();
    for name in ["Bo", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal", "Ivy"] {
        players.push(app.signed_in(name).await);
    }
    let jo = app.signed_in("Jo").await;

    let mut sessions = JoinSet::new();
    for session in 0..SESSIONS {
        let ada = app.signed_in("Ada").await;
        let code = ada.start_session().await;
        let mut board = ada.open(&code).await;
        board.play_to_day().await;
        let seats: Vec<Uuid> = board.board.seats.iter().map(|seat| seat.id).collect();
        assert_eq!(seats.len(), players.len());
        // The next vote waits for presses that came too late for this one.
        let together = Arc::new(Barrier::new(players.len() + 1));
        // The storyteller closes it once nobody can change their vote.
        let finished = Arc::new(Barrier::new(players.len() + 1));
        let mut voting = JoinSet::new();
        for (at, player) in players.iter().enumerate() {
            let mut live = player.open(&code).await;
            live.sit(&format!("P{}", at + 1)).await;
            let delays = Delays((session * 10 + at + 1) as u64);
            let seat = seats[at];
            // From a good connection to a very bad one.
            let slowest = 50 + 200 * at as u64;
            let (together, finished) = (together.clone(), finished.clone());
            voting.spawn(async move {
                let seen = vote(live, delays, slowest, together, finished).await;
                (seat, seen)
            });
        }
        let mut watching = jo.open(&code).await;
        sessions.spawn(async move {
            let mut right = Vec::new();
            for vote in 0..VOTES {
                let nominate = Command::Nominate {
                    nominator: seats[vote],
                    nominee: seats[(vote + 1) % seats.len()],
                };
                board.tell(nominate).await;
                let start = Command::StartPointer {
                    nomination: board.board.votes[vote].id,
                    per_seat_ms: 500,
                    countdown: false,
                };
                board.tell(start).await;
                // Once everyone has been asked, the storyteller closes it.
                let asked = |view: &View| match view {
                    View::Storyteller(board) => board.votes[vote]
                        .pointer
                        .as_ref()
                        .is_some_and(|pointer| pointer.is_done()),
                    _ => false,
                };
                board.sees(asked).await;
                finished.wait().await;
                let nomination = board.board.votes[vote].id;
                board.tell(Command::CloseVote { nomination }).await;
                right.push(result(&mut board, vote).await);
                assert_eq!(result(&mut watching, vote).await, right[vote]);
                together.wait().await;
            }
            for (seat, seen) in voting.join_all().await {
                for (vote, (voters, counts)) in seen.into_iter().enumerate() {
                    assert_eq!(voters, right[vote], "vote {vote} of session {session}");
                    assert_eq!(
                        voters.contains(&seat),
                        counts,
                        "vote {vote} of session {session}"
                    );
                }
            }
            right
        });
    }
    let results = sessions.join_all().await.concat();
    assert_eq!(results.len(), SESSIONS * VOTES);
    // They weren't all the same by having nobody or everybody in them.
    assert!(results.iter().any(|voters| (1..8).contains(&voters.len())));
}
