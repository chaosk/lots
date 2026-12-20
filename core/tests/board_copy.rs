//! A copy of the board in a night message changes by the board's own rules, except
//! that it shows what it says at once (FR-007 of specs/004-night-communication).

mod support;

use lots_core::command::{Command, Rejection, Says};
use lots_core::game::{Seat, change_copy};
use support::{Table, content, custom, label};
use uuid::Uuid;

/// The seats of a board, to change as a copy.
struct Copy {
    seats: Vec<Seat>,
    made: u128,
}

impl Copy {
    fn of(table: &Table) -> Self {
        Self {
            seats: table.board().seats,
            made: 1000,
        }
    }

    fn change(&mut self, command: &Command) -> Result<(), Rejection> {
        let made = &mut self.made;
        let mut new_id = || {
            *made += 1;
            Uuid::from_u128(*made)
        };
        change_copy(&mut self.seats, &content(), command, &mut new_id)
    }

    fn seat(&self, id: Uuid) -> &Seat {
        self.seats.iter().find(|seat| seat.id == id).unwrap()
    }
}

fn character(seat: Uuid, character: Option<&str>) -> Command {
    Command::SetCharacter {
        seat,
        character: character.map(str::to_string),
    }
}

fn reminder(seat: Uuid, says: Says, duplicates: bool) -> Command {
    Command::AddReminder {
        seat,
        says,
        cause: false,
        duplicates,
    }
}

/// What a seat says, without the ids a copy makes for itself.
fn said(seat: &Seat) -> impl PartialEq + std::fmt::Debug {
    let reminders: Vec<Says> = seat.reminders.iter().map(|one| one.says.clone()).collect();
    (
        seat.character.clone(),
        seat.alignment,
        seat.traveller,
        seat.dead,
        seat.final_vote_spent,
        reminders,
    )
}

#[test]
fn a_copy_changes_as_the_board_does() {
    let mut table = Table::by_day(7);
    let mut copy = Copy::of(&table);
    let [p1, p2, p3] = ["P1", "P2", "P3"].map(|seat| table.id(seat));
    let commands = [
        character(p1, Some("crow-a")),
        // Without a character, they are still on the side they were.
        character(p1, None),
        character(p2, Some("pedlar")),
        character(p2, Some("picker-a")),
        Command::SetAlignment {
            seat: p3,
            alignment: None,
        },
        Command::MarkDeath { seat: p3 },
        Command::SetFinalVote {
            seat: p3,
            spent: true,
        },
        Command::MarkReturn { seat: p3 },
        reminder(p1, label("crow-a", "Pecked"), false),
        reminder(p2, label("crow-a", "Pecked"), false),
        reminder(p2, custom("  In their own words "), false),
    ];
    for command in commands {
        table.tell(command.clone());
        copy.change(&command).unwrap();
        let board = table.board().seats;
        let both = board.iter().zip(&copy.seats);
        for (real, copied) in both {
            assert_eq!(said(copied), said(real), "after {command:?}");
        }
    }
}

#[test]
fn only_characters_for_seats_go_on_seats() {
    let table = Table::by_day(7);
    let mut copy = Copy::of(&table);
    let p1 = table.id("P1");
    let refused = |copy: &mut Copy, id| copy.change(&character(p1, Some(id)));
    assert_eq!(
        refused(&mut copy, "drought"),
        Err(Rejection::WrongKindOfCharacter)
    );
    assert_eq!(
        refused(&mut copy, "nobody"),
        Err(Rejection::NoSuchCharacter)
    );
    let unknown = character(Uuid::from_u128(9), None);
    assert_eq!(copy.change(&unknown), Err(Rejection::NoSuchSeat));
}

/// A copy is of the night, but it isn't announced: it is what the player sees.
#[test]
fn a_death_in_a_copy_shows_at_once() {
    let mut table = Table::dealt(7);
    table.tell(Command::Advance);
    let mut copy = Copy::of(&table);
    let p1 = table.id("P1");
    copy.change(&Command::MarkDeath { seat: p1 }).unwrap();
    assert!(copy.seat(p1).dead);
    assert_eq!(copy.seat(p1).unannounced, None);
    let again = copy.change(&Command::MarkDeath { seat: p1 });
    assert_eq!(again, Err(Rejection::AlreadyDead));
    copy.change(&Command::MarkReturn { seat: p1 }).unwrap();
    assert!(!copy.seat(p1).dead);
    let again = copy.change(&Command::MarkReturn { seat: p1 });
    assert_eq!(again, Err(Rejection::AlreadyLiving));
}

#[test]
fn reminders_in_a_copy_keep_the_boards_limits() {
    let table = Table::by_day(7);
    let mut copy = Copy::of(&table);
    let [p1, p2] = ["P1", "P2"].map(|seat| table.id(seat));
    let add = |copy: &mut Copy, says| copy.change(&reminder(p1, says, false));
    assert_eq!(add(&mut copy, custom(" ")), Err(Rejection::BadText));
    assert_eq!(
        add(&mut copy, label("crow-a", "Ripe")),
        Err(Rejection::NoSuchLabel)
    );
    for _ in 0..30 {
        add(&mut copy, custom("Hm")).unwrap();
    }
    assert_eq!(
        add(&mut copy, custom("Hm")),
        Err(Rejection::TooManyReminders)
    );

    // A character's token that the pack lists once moves, unless both are wanted.
    let pecked = label("crow-a", "Pecked");
    copy.change(&reminder(p2, pecked.clone(), false)).unwrap();
    let p3 = table.id("P3");
    copy.change(&reminder(p3, pecked.clone(), false)).unwrap();
    assert!(copy.seat(p2).reminders.is_empty());
    copy.change(&reminder(p2, pecked, true)).unwrap();
    assert_eq!(copy.seat(p2).reminders.len(), 1);
    assert_eq!(copy.seat(p3).reminders.len(), 1);

    // Only the storyteller's own words can be rewritten.
    let token = copy.seat(p2).reminders[0].id;
    let rewrite = |reminder, text: &str| Command::RewriteReminder {
        reminder,
        text: text.into(),
    };
    assert_eq!(
        copy.change(&rewrite(token, "No")),
        Err(Rejection::NotYourWords)
    );
    let words = copy.seat(p1).reminders[0].id;
    copy.change(&rewrite(words, " Better ")).unwrap();
    assert_eq!(copy.seat(p1).reminders[0].says, custom("Better"));
    let gone = Uuid::from_u128(9);
    assert_eq!(
        copy.change(&rewrite(gone, "No")),
        Err(Rejection::NoSuchReminder)
    );

    copy.change(&Command::RemoveReminder { reminder: words })
        .unwrap();
    assert_eq!(copy.seat(p1).reminders.len(), 29);
    let remove = Command::RemoveReminder { reminder: words };
    assert_eq!(copy.change(&remove), Err(Rejection::NoSuchReminder));
}

#[test]
fn nothing_else_changes_a_copy() {
    let table = Table::by_day(7);
    let mut copy = Copy::of(&table);
    let p1 = table.id("P1");
    for command in [
        Command::Advance,
        Command::Unmark { seat: p1 },
        Command::TurnReminder {
            reminder: Uuid::from_u128(9),
            turned: true,
        },
    ] {
        assert_eq!(copy.change(&command), Err(Rejection::NotAllowed));
    }
}
