//! Marking and announcing deaths, and returns to life (User Story 4).

mod support;

use lots_core::command::{Command, Rejection};
use lots_core::game::Change;
use support::{Table, custom};

/// The second night.
fn at_night() -> Table {
    let mut table = Table::by_day(8);
    table.tell(Command::Advance);
    table
}

#[test]
fn a_death_at_night_is_marked_but_not_shown() {
    let mut table = at_night();
    table.mark("P3");
    let seat = table.seat("P3");
    assert!(!seat.dead);
    assert_eq!(seat.unannounced, Some(Change::Death));
}

#[test]
fn a_mark_can_be_taken_back() {
    let mut table = at_night();
    let before = table.seat("P3");
    table.mark("P3");
    table.tell(Command::Unmark { seat: before.id });
    assert_eq!(table.seat("P3"), before);
}

#[test]
fn deaths_are_announced_by_day_one_at_a_time() {
    let mut table = at_night();
    table.mark("P3");
    table.mark("P4");
    let (three, four) = (table.id("P3"), table.id("P4"));
    assert_eq!(
        table.rejected(Command::Announce { seat: three }),
        Rejection::OnlyByDay
    );
    table.tell(Command::Advance);
    // Nothing is announced by itself.
    assert!(table.board().seats.iter().all(|seat| !seat.dead));
    table.tell(Command::Announce { seat: three });
    assert!(table.seat("P3").dead && table.seat("P3").unannounced.is_none());
    // The other can wait for another night and day.
    table.tell(Command::Advance);
    table.tell(Command::Advance);
    assert_eq!(table.seat("P4").unannounced, Some(Change::Death));
    table.tell(Command::Announce { seat: four });
    assert!(table.seat("P4").dead);
    assert_eq!(
        table.rejected(Command::Announce { seat: four }),
        Rejection::NothingToAnnounce
    );
}

#[test]
fn a_death_by_day_shows_at_once() {
    let mut table = Table::by_day(8);
    table.mark("P3");
    let seat = table.seat("P3");
    assert!(seat.dead && seat.unannounced.is_none() && !seat.final_vote_spent);
    assert_eq!(
        table.rejected(Command::MarkDeath { seat: seat.id }),
        Rejection::AlreadyDead
    );
}

#[test]
fn returning_to_life_works_the_same_way() {
    let mut table = Table::by_day(8);
    table.mark("P3");
    table.mark("P4");
    let (three, four) = (table.id("P3"), table.id("P4"));
    table.tell(Command::MarkReturn { seat: four });
    assert!(!table.seat("P4").dead);
    assert_eq!(
        table.rejected(Command::MarkReturn { seat: four }),
        Rejection::AlreadyLiving
    );
    table.tell(Command::Advance);
    table.tell(Command::MarkReturn { seat: three });
    assert!(table.seat("P3").dead);
    assert_eq!(table.seat("P3").unannounced, Some(Change::Return));
    table.tell(Command::Advance);
    table.tell(Command::Announce { seat: three });
    assert!(!table.seat("P3").dead);
}

#[test]
fn the_opposite_mark_takes_one_back() {
    let mut table = at_night();
    table.mark("P3");
    let seat = table.id("P3");
    table.tell(Command::MarkReturn { seat });
    assert_eq!(table.seat("P3").unannounced, None);
    assert!(!table.seat("P3").dead);
}

#[test]
fn what_says_why_goes_once_the_death_is_settled() {
    let mut table = at_night();
    let (three, four) = (table.id("P3"), table.id("P4"));
    let add = |seat, text, cause| Command::AddReminder {
        seat,
        says: custom(text),
        cause,
        duplicates: false,
    };
    for name in ["P3", "P4"] {
        table.mark(name);
    }
    for seat in [three, four] {
        table.tell(add(seat, "Lost at sea", true));
        table.tell(add(seat, "Keeps watch", false));
    }
    let says = |table: &Table, name| {
        let reminders = table.seat(name).reminders.into_iter();
        reminders.map(|reminder| reminder.says).collect::<Vec<_>>()
    };
    table.tell(Command::Unmark { seat: four });
    assert_eq!(says(&table, "P4"), [custom("Keeps watch")]);
    table.tell(Command::Advance);
    assert_eq!(says(&table, "P3").len(), 2);
    table.tell(Command::Announce { seat: three });
    assert_eq!(says(&table, "P3"), [custom("Keeps watch")]);
}

#[test]
fn votes_count_an_unannounced_death_as_living() {
    let mut table = at_night();
    table.mark("P3");
    table.mark("P4");
    table.tell(Command::Advance);
    let vote = table.nominate("P1", "P2");
    table.voted(vote, "P1");
    // Half of eight.
    assert_eq!(table.board().votes[0].required, 4);
    let seat = table.id("P3");
    table.tell(Command::Announce { seat });
    table.mark("P4");
    // While a vote is open it follows the living.
    assert_eq!(table.board().votes[0].required, 3);
    table.tell(Command::CloseVote { nomination: vote });
    table.mark("P5");
    table.mark("P6");
    assert_eq!(table.board().votes[0].required, 3, "history stays");
}
