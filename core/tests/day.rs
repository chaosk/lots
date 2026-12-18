//! Nominations, votes and the timer (User Story 5).

mod support;

use lots_core::command::{Command, Rejection};
use lots_core::content::{DeadVotes, Limits, Ties};
use lots_core::game::{Aim, Timer, VoteState};
use support::Table;

#[test]
fn votes_are_counted_and_change_nothing() {
    let mut table = Table::by_day(8);
    let seats = table.board().seats;
    let vote = table.vote("P1", "P2", 3);
    assert_eq!((vote.total(), vote.required, vote.passes()), (3, 4, false));
    assert!(table.vote("P2", "P3", 4).passes());
    assert_eq!(table.board().seats, seats, "only the storyteller decides");
}

#[test]
fn earlier_days_stay_in_the_history() {
    let mut table = Table::by_day(8);
    let began = table.now;
    let first = table.vote("P1", "P2", 7);
    assert_eq!((first.day, first.at), (1, began));
    table.now += 60_000;
    table.tell(Command::Advance);
    table.tell(Command::Advance);
    let began = table.now;
    let second = table.vote("P1", "P2", 4);
    assert_eq!((second.day, second.at), (2, began));
    assert_eq!(table.board().votes, [first, second]);
}

#[test]
fn odd_numbers_round_up_and_the_dead_do_not_count() {
    let mut table = Table::by_day(7);
    assert_eq!(table.vote("P1", "P2", 3).required, 4);
    table.mark("P7");
    table.mark("P6");
    assert_eq!(table.vote("P2", "P3", 3).required, 3);
}

#[test]
fn final_votes_are_spent_when_a_vote_closes() {
    let mut table = Table::by_day(8);
    table.mark("P8");
    let first = table.nominate("P1", "P2");
    table.voted(first, "P8");
    table.voted(first, "P1");
    table.finish();
    assert!(!table.seat("P8").final_vote_spent);
    table.tell(Command::CloseVote { nomination: first });
    assert!(table.seat("P8").final_vote_spent);
    assert!(!table.seat("P1").final_vote_spent, "the living keep voting");
    let seat = table.id("P8");
    table.tell(Command::SetFinalVote { seat, spent: false });
    assert!(!table.seat("P8").final_vote_spent);
}

#[test]
fn closing_a_vote_that_has_not_started_takes_it_back() {
    let mut table = Table::by_day(8);
    let vote = table.nominate("P1", "P2");
    table.tell(Command::CloseVote { nomination: vote });
    assert_eq!(table.board().votes[0].state, VoteState::Cancelled);
    // It doesn't use up anyone's nomination.
    let (nominator, nominee) = (table.id("P1"), table.id("P2"));
    table.tell(Command::Nominate { nominator, nominee });
    assert_eq!(
        table.rejected(Command::CloseVote { nomination: vote }),
        Rejection::VoteClosed
    );
}

#[test]
fn closing_early_counts_those_who_were_asked() {
    let mut table = Table::by_day(8);
    table.mark("P5");
    let vote = table.nominate("P1", "P2");
    table.voted(vote, "P3");
    table.voted(vote, "P5");
    table.now += 600;
    table.tell(Command::CloseVote { nomination: vote });
    let closed = &table.board().votes[0];
    assert_eq!((closed.total(), closed.state), (1, VoteState::Closed));
    assert!(!table.seat("P5").final_vote_spent);
}

/// What the open vote needs: to tie, and to execute.
fn needs(table: &Table) -> (Option<u32>, u32, Aim) {
    let votes = table.board().votes;
    let vote = votes.last().unwrap();
    (vote.tie, vote.required, vote.aim)
}

#[test]
fn later_votes_have_to_beat_the_highest() {
    let mut table = Table::by_day(8);
    table.vote("P1", "P2", 3);
    table.nominate("P2", "P3");
    assert_eq!(needs(&table), (None, 4, Aim::Majority), "three was too few");
    let vote = table.board().votes[1].id;
    table.tell(Command::CloseVote { nomination: vote });
    table.vote("P2", "P3", 5);
    let vote = table.vote("P3", "P4", 5);
    assert_eq!((vote.tie, vote.required), (Some(5), 6));
    assert!(!vote.passes());
    // Tying again isn't possible after a tie.
    table.nominate("P4", "P5");
    assert_eq!(needs(&table), (None, 6, Aim::Highest));
    let vote = table.board().votes[4].id;
    table.tell(Command::CloseVote { nomination: vote });
    table.add_traveller("Guest");
    table.nominate("P4", "Guest");
    assert_eq!(needs(&table), (None, 5, Aim::Majority), "exiles are apart");
    let vote = table.board().votes[5].id;
    table.tell(Command::CloseVote { nomination: vote });
    // The next day begins again.
    table.tell(Command::Advance);
    table.tell(Command::Advance);
    table.nominate("P1", "P2");
    assert_eq!(needs(&table), (None, 5, Aim::Majority));
}

#[test]
fn the_pack_says_who_a_tie_is_for() {
    for (ties, after_one, after_two) in [
        (Ties::Nobody, (Some(5), 6), (None, 6)),
        (Ties::First, (None, 6), (None, 6)),
        (Ties::Last, (None, 5), (None, 5)),
    ] {
        let mut table = Table::by_day(8);
        table.content.votes.ties = ties;
        table.vote("P1", "P2", 5);
        let second = table.vote("P2", "P3", 5);
        assert_eq!((second.tie, second.required), after_one, "{ties:?}");
        assert_eq!(second.passes(), ties == Ties::Last);
        table.nominate("P3", "P4");
        let (tie, required, aim) = needs(&table);
        assert_eq!(((tie, required), aim), (after_two, Aim::Highest));
    }
}

#[test]
fn a_vote_below_the_highest_is_no_tie_for_the_last() {
    let mut table = Table::by_day(8);
    table.content.votes.ties = Ties::Last;
    table.vote("P1", "P2", 6);
    assert!(!table.vote("P2", "P3", 5).passes());
    assert!(table.vote("P3", "P4", 6).passes());
    table.nominate("P4", "P5");
    assert_eq!(needs(&table), (None, 6, Aim::Highest));
}

#[test]
fn the_pack_says_how_often_someone_nominates() {
    let mut table = Table::by_day(8);
    table.content.votes.nominations = Limits {
        made: Some(2),
        received: None,
    };
    let (nominator, nominee) = (table.id("P1"), table.id("P2"));
    let again = Command::Nominate { nominator, nominee };
    for _ in 0..2 {
        // Neither of them asks anything.
        table.tell(again.clone());
        let nomination = table.board().votes.last().unwrap().id;
        table.tell(Command::StartPointer {
            nomination,
            per_seat_ms: 500,
            countdown: false,
        });
        table.finish();
        table.tell(Command::CloseVote { nomination });
    }
    // Nor does a third: the storyteller keeps to the pack, not the app.
    table.tell(again);
}

#[test]
fn dead_players_have_a_final_vote_only_where_the_pack_says_so() {
    for dead in [DeadVotes::Never, DeadVotes::Always] {
        let mut table = Table::by_day(8);
        table.content.votes.dead = dead;
        table.mark("P8");
        let nomination = table.nominate("P1", "P2");
        table.voted(nomination, "P8");
        table.finish();
        table.tell(Command::CloseVote { nomination });
        let seat = table.seat("P8");
        assert!(!seat.final_vote_spent);
        let spend = Command::SetFinalVote {
            seat: seat.id,
            spent: true,
        };
        assert_eq!(table.rejected(spend), Rejection::NotAllowed);
    }
}

#[test]
fn the_storyteller_can_choose_how_many_it_takes() {
    let mut table = Table::by_day(8);
    table.vote("P1", "P2", 4);
    let nomination = table.nominate("P2", "P3");
    let set = |votes| Command::SetNeeded { nomination, votes };
    table.tell(set(Some(2)));
    table.mark("P8");
    assert_eq!(needs(&table), (None, 2, Aim::Chosen));
    for votes in [0, 21] {
        assert_eq!(table.rejected(set(Some(votes))), Rejection::BadNumber);
    }
    table.tell(set(None));
    assert_eq!(needs(&table), (Some(4), 5, Aim::Highest));
}

#[test]
fn marking_can_skip_the_vote() {
    let mut table = Table::by_day(5);
    let nomination = table.nominate("P1", "P2");
    table.tell(Command::Mark { nomination });
    assert_eq!(table.board().marked, Some(table.id("P2")));
    assert_eq!(table.board().votes[0].state, VoteState::Closed);
}

#[test]
fn marking_waits_for_everyone_and_kills_nobody() {
    let mut table = Table::by_day(5);
    let first = table.nominate("P1", "P2");
    let mark = |nomination| Command::Mark { nomination };
    table.voted(first, "P1");
    assert_eq!(table.rejected(mark(first)), Rejection::NotDoneYet);
    table.finish();
    // One vote is too few, but the storyteller decides.
    table.tell(mark(first));
    let board = table.board();
    assert_eq!(board.marked, Some(table.id("P2")));
    assert_eq!(board.votes[0].state, VoteState::Closed);
    assert!(board.seats.iter().all(|seat| !seat.dead));
    let wren = table.join(1, "Wren");
    assert_eq!(table.public(wren).marked, board.marked);

    let second = table.nominate("P2", "P3");
    table.voted(second, "P1");
    table.finish();
    table.tell(mark(second));
    assert_eq!(table.board().marked, Some(table.id("P3")));
    table.tell(Command::RemoveMark);
    assert_eq!(table.board().marked, None);
    assert_eq!(table.rejected(Command::RemoveMark), Rejection::NobodyMarked);
    table.add_traveller("Guest");
    let exile = table.nominate("P1", "Guest");
    assert_eq!(table.rejected(mark(exile)), Rejection::OnlyExecutions);
}

#[test]
fn a_mark_goes_with_the_day_and_the_seat() {
    let mut table = Table::by_day(5);
    let mark = |table: &mut Table, who, whom| {
        let nomination = table.nominate(who, whom);
        table.voted(nomination, who);
        table.finish();
        table.tell(Command::Mark { nomination });
    };
    mark(&mut table, "P1", "P2");
    table.tell(Command::Advance);
    assert_eq!(table.board().marked, None);
    table.tell(Command::GoBack);
    let seat = table.id("P2");
    assert_eq!(table.board().marked, Some(seat));
    table.tell(Command::RemoveSeat { seat });
    assert_eq!(table.board().marked, None);
}

#[test]
fn nominating_twice_asks_nothing() {
    let mut table = Table::by_day(8);
    table.vote("P1", "P2", 2);
    let (one, two, three) = (table.id("P1"), table.id("P2"), table.id("P3"));
    table.tell(Command::Nominate {
        nominator: one,
        nominee: three,
    });
    let vote = table.board().votes[1].id;
    table.tell(Command::CloseVote { nomination: vote });
    table.tell(Command::Nominate {
        nominator: three,
        nominee: two,
    });
}

#[test]
fn a_dead_nominator_is_not_questioned() {
    let mut table = Table::by_day(8);
    table.mark("P1");
    let (one, two) = (table.id("P1"), table.id("P2"));
    // Without anything to acknowledge.
    table.tell(Command::Nominate {
        nominator: one,
        nominee: two,
    });
}

#[test]
fn one_vote_at_a_time_and_only_by_day() {
    let mut table = Table::by_day(8);
    table.nominate("P1", "P2");
    let (three, four) = (table.id("P3"), table.id("P4"));
    let another = Command::Nominate {
        nominator: three,
        nominee: four,
    };
    assert_eq!(table.rejected(another.clone()), Rejection::VoteOpen);
    assert_eq!(table.rejected(Command::Advance), Rejection::VoteOpen);
    let vote = table.board().votes[0].id;
    table.tell(Command::CloseVote { nomination: vote });
    table.tell(Command::Advance);
    assert_eq!(table.rejected(another), Rejection::OnlyByDay);
}

#[test]
fn the_circle_stays_as_it_is_during_a_vote() {
    let mut table = Table::by_day(8);
    table.nominate("P1", "P2");
    let (one, two) = (table.id("P1"), table.id("P2"));
    for command in [
        Command::AddSeat {
            name: "New".into(),
            to: None,
        },
        Command::RemoveSeat { seat: one },
        Command::RenameSeat {
            seat: one,
            name: "New".into(),
        },
        Command::MoveSeat { seat: one, to: 3 },
        Command::SwapSeats { seats: [one, two] },
        Command::ShuffleSeats,
        Command::ClearSeats,
    ] {
        assert_eq!(table.rejected(command), Rejection::VoteOpen);
    }
}

#[test]
fn the_timer_can_be_paused_extended_and_stopped() {
    let mut table = Table::by_day(5);
    let before = table.board();
    table.tell(Command::StartTimer { seconds: 60 });
    assert_eq!(
        table.board().timer,
        Timer::Running {
            ends_at: table.now + 60_000
        }
    );
    table.now += 20_000;
    table.tell(Command::ExtendTimer { seconds: 30 });
    table.tell(Command::PauseTimer);
    assert_eq!(table.board().timer, Timer::Paused { left_ms: 70_000 });
    table.now += 500_000;
    table.tell(Command::ExtendTimer { seconds: 5 });
    table.tell(Command::ResumeTimer);
    assert_eq!(
        table.board().timer,
        Timer::Running {
            ends_at: table.now + 75_000
        }
    );
    // Long over, and nothing happened. More time counts from now.
    table.now += 100_000;
    table.tell(Command::ExtendTimer { seconds: 10 });
    assert_eq!(
        table.board().timer,
        Timer::Running {
            ends_at: table.now + 10_000
        }
    );
    table.tell(Command::StopTimer);
    assert_eq!(table.board(), before);
    assert_eq!(table.rejected(Command::PauseTimer), Rejection::NoTimer);
    assert_eq!(
        table.rejected(Command::StartTimer { seconds: 0 }),
        Rejection::BadTime
    );
    assert_eq!(
        table.rejected(Command::StartTimer {
            seconds: 4 * 60 * 60
        }),
        Rejection::BadTime
    );
}
