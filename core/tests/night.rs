//! Running the night (User Story 3).

mod support;

use lots_core::command::{Command, Rejection};
use lots_core::game::Phase;
use support::{Table, custom, label};

/// Five players with known characters.
fn table() -> Table {
    let mut table = Table::dealt(5);
    for (name, character) in [
        ("P1", "crow-a"),
        ("P2", "picker-a"),
        ("P3", "picker-b"),
        ("P4", "picker-c"),
        ("P5", "picker-d"),
    ] {
        table.deal_to(name, character);
    }
    table
}

#[test]
fn phases_follow_each_other() {
    let mut table = table();
    assert_eq!(table.board().phase, Phase::Setup);
    for phase in [
        Phase::Night { number: 1 },
        Phase::Day { number: 1 },
        Phase::Night { number: 2 },
        Phase::Day { number: 2 },
    ] {
        table.tell(Command::Advance);
        assert_eq!(table.board().phase, phase);
    }
}

#[test]
fn reminders_can_come_from_any_character_or_say_anything() {
    let mut table = table();
    let seat = table.id("P2");
    // Crow c isn't in play.
    table.tell(Command::AddReminder {
        seat,
        says: label("crow-c", "Pecked"),
        cause: false,
    });
    table.tell(Command::AddReminder {
        seat,
        says: custom(" Ask about the map "),
        cause: false,
    });
    let says: Vec<_> = table
        .seat("P2")
        .reminders
        .into_iter()
        .map(|reminder| reminder.says)
        .collect();
    assert_eq!(
        says,
        [label("crow-c", "Pecked"), custom("Ask about the map")]
    );
    assert_eq!(
        table.rejected(Command::AddReminder {
            seat,
            says: label("crow-c", "Ripe"),
            cause: false
        }),
        Rejection::NoSuchLabel
    );
    assert_eq!(
        table.rejected(Command::AddReminder {
            seat,
            says: label("nobody", "Ripe"),
            cause: false
        }),
        Rejection::NoSuchCharacter
    );
    for text in ["", "  ", &"x".repeat(101)] {
        assert_eq!(
            table.rejected(Command::AddReminder {
                seat,
                says: custom(text),
                cause: false
            }),
            Rejection::BadText
        );
    }
}

#[test]
fn reminders_stay_until_removed() {
    let mut table = table();
    let seat = table.id("P2");
    table.tell(Command::AddReminder {
        seat,
        says: label("crow-a", "Pecked"),
        cause: false,
    });
    table.deal_to("P1", "picker-e");
    for _ in 0..4 {
        table.tell(Command::Advance);
    }
    let reminder = table.seat("P2").reminders[0].id;
    table.tell(Command::TurnReminder {
        reminder,
        turned: true,
    });
    assert!(table.seat("P2").reminders[0].turned);
    let text = "Other words".to_string();
    assert_eq!(
        table.rejected(Command::RewriteReminder { reminder, text }),
        Rejection::NotYourWords
    );
    table.tell(Command::RemoveReminder { reminder });
    assert!(table.seat("P2").reminders.is_empty());
    assert_eq!(
        table.rejected(Command::RemoveReminder { reminder }),
        Rejection::NoSuchReminder
    );
}

#[test]
fn own_words_can_be_rewritten() {
    let mut table = table();
    let seat = table.id("P2");
    table.tell(Command::AddReminder {
        seat,
        says: custom("Saw a light"),
        cause: false,
    });
    let reminder = table.seat("P2").reminders[0].id;
    let write = |text: &str| Command::RewriteReminder {
        reminder,
        text: text.into(),
    };
    table.tell(write("  Saw two lights "));
    assert_eq!(table.seat("P2").reminders[0].says, custom("Saw two lights"));
    assert_eq!(table.rejected(write(" ")), Rejection::BadText);
}

#[test]
fn a_seat_holds_only_so_many_reminders() {
    let mut table = table();
    let seat = table.id("P2");
    for number in 0..30 {
        table.tell(Command::AddReminder {
            seat,
            says: custom(&number.to_string()),
            cause: false,
        });
    }
    assert_eq!(
        table.rejected(Command::AddReminder {
            seat,
            says: custom("31"),
            cause: false
        }),
        Rejection::TooManyReminders
    );
}
