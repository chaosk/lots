//! Nominations, votes and the timer (User Story 5).

mod support;

use lots_core::command::{Command, Rejection, Warning};
use lots_core::game::{Timer, VoteState};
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
    let first = table.vote("P1", "P2", 7);
    assert_eq!((first.day, first.at), (1, table.now));
    table.now += 60_000;
    table.tell(Command::Advance);
    table.tell(Command::Advance);
    let second = table.vote("P1", "P2", 4);
    assert_eq!((second.day, second.at), (2, table.now));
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
fn a_vote_can_be_taken_back_while_it_is_open() {
    let mut table = Table::by_day(5);
    let vote = table.nominate("P1", "P2");
    table.voted(vote, "P1");
    table.voted(vote, "P3");
    assert_eq!(table.board().votes[0].total(), 2);
    let seat = table.id("P3");
    table.tell(Command::SetVoter {
        nomination: vote,
        seat,
        voted: false,
    });
    assert_eq!(table.board().votes[0].total(), 1);
}

#[test]
fn final_votes_are_spent_when_a_vote_closes() {
    let mut table = Table::by_day(8);
    table.mark("P8");
    let first = table.nominate("P1", "P2");
    table.voted(first, "P8");
    table.voted(first, "P1");
    assert!(!table.seat("P8").final_vote_spent);
    table.tell(Command::CloseVote { nomination: first });
    assert!(table.seat("P8").final_vote_spent);
    assert!(!table.seat("P1").final_vote_spent, "the living keep voting");

    let second = table.nominate("P2", "P3");
    let seat = table.id("P8");
    let again = Command::SetVoter {
        nomination: second,
        seat,
        voted: true,
    };
    assert_eq!(table.insist(again), [Warning::FinalVoteSpent { seat }]);
    table.tell(Command::CancelVote { nomination: second });
    table.tell(Command::SetFinalVote { seat, spent: false });
    let third = table.nominate("P2", "P3");
    table.voted(third, "P8");
}

#[test]
fn a_cancelled_vote_never_happened() {
    let mut table = Table::by_day(8);
    table.mark("P8");
    let vote = table.nominate("P1", "P2");
    for name in ["P1", "P2", "P3", "P4", "P8"] {
        table.voted(vote, name);
    }
    table.tell(Command::CancelVote { nomination: vote });
    assert!(!table.seat("P8").final_vote_spent);
    assert_eq!(table.board().votes[0].state, VoteState::Cancelled);
    // It doesn't use up anyone's nomination.
    let (nominator, nominee) = (table.id("P1"), table.id("P2"));
    table.tell(Command::Nominate { nominator, nominee });
    assert_eq!(
        table.rejected(Command::CancelVote { nomination: vote }),
        Rejection::VoteClosed
    );
}

#[test]
fn nominating_twice_warns() {
    let mut table = Table::by_day(8);
    table.vote("P1", "P2", 2);
    let (one, two, three) = (table.id("P1"), table.id("P2"), table.id("P3"));
    let again = table.insist(Command::Nominate {
        nominator: one,
        nominee: three,
    });
    assert_eq!(again, [Warning::HasNominated { seat: one }]);
    let vote = table.board().votes[1].id;
    table.tell(Command::CancelVote { nomination: vote });
    let again = table.insist(Command::Nominate {
        nominator: three,
        nominee: two,
    });
    assert_eq!(again, [Warning::WasNominated { seat: two }]);
}

#[test]
fn a_dead_nominator_warns() {
    let mut table = Table::by_day(8);
    table.mark("P1");
    let (one, two) = (table.id("P1"), table.id("P2"));
    let warned = table.insist(Command::Nominate {
        nominator: one,
        nominee: two,
    });
    assert_eq!(warned, [Warning::DeadNominator { seat: one }]);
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
