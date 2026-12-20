//! Running the night (User Story 3).

mod support;

use lots_core::command::{Command, Rejection, Says};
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

/// A pack's own tokens belong to no character, and only those it lists are there.
#[test]
fn the_pack_has_reminders_of_its_own() {
    let mut table = table();
    let seat = table.id("P2");
    let pack = |text: &str| Command::AddReminder {
        seat,
        says: Says::Pack {
            reminder: text.into(),
        },
        cause: false,
        duplicates: false,
    };
    table.tell(pack("Sweet"));
    table.tell(pack("Sour"));
    let reminders = table.seat("P2").reminders;
    let says: Vec<_> = reminders.iter().map(|one| one.says.clone()).collect();
    let sweet = Says::Pack {
        reminder: "Sweet".into(),
    };
    assert_eq!(says[0], sweet);
    assert_eq!(table.rejected(pack("Bitter")), Rejection::NoSuchLabel);
    // Their words are the pack's.
    let rewrite = Command::RewriteReminder {
        reminder: reminders[0].id,
        text: "Bitter".into(),
    };
    assert_eq!(table.rejected(rewrite), Rejection::NotYourWords);
    // Saved, they read back as they were.
    let saved = serde_json::to_string(&sweet).unwrap();
    assert_eq!(serde_json::from_str::<Says>(&saved).unwrap(), sweet);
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
        duplicates: false,
    });
    table.tell(Command::AddReminder {
        seat,
        says: custom(" Ask about the map "),
        cause: false,
        duplicates: false,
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
            cause: false,
            duplicates: false,
        }),
        Rejection::NoSuchLabel
    );
    assert_eq!(
        table.rejected(Command::AddReminder {
            seat,
            says: label("nobody", "Ripe"),
            cause: false,
            duplicates: false,
        }),
        Rejection::NoSuchCharacter
    );
    for text in ["", "  ", &"x".repeat(101)] {
        assert_eq!(
            table.rejected(Command::AddReminder {
                seat,
                says: custom(text),
                cause: false,
                duplicates: false,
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
        duplicates: false,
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
        duplicates: false,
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
            duplicates: false,
        });
    }
    assert_eq!(
        table.rejected(Command::AddReminder {
            seat,
            says: custom("31"),
            cause: false,
            duplicates: false,
        }),
        Rejection::TooManyReminders
    );
}

fn place(table: &mut Table, seat: &str, says: lots_core::command::Says, duplicates: bool) {
    let seat = table.id(seat);
    table.tell(Command::AddReminder {
        seat,
        says,
        cause: false,
        duplicates,
    });
}

fn count(table: &Table, seat: &str) -> usize {
    table.seat(seat).reminders.len()
}

#[test]
fn a_token_is_out_once_unless_duplicates_are_wanted() {
    let mut table = table();
    let pecked = || label("crow-a", "Pecked");
    place(&mut table, "P2", pecked(), false);
    // Placed again, it moves.
    place(&mut table, "P3", pecked(), false);
    assert_eq!((count(&table, "P2"), count(&table, "P3")), (0, 1));
    place(&mut table, "P4", pecked(), true);
    assert_eq!((count(&table, "P3"), count(&table, "P4")), (1, 1));
    // Placed again without duplicates, it is only in its new place.
    place(&mut table, "P5", pecked(), false);
    let counts: Vec<usize> = ["P3", "P4", "P5"].map(|seat| count(&table, seat)).into();
    assert_eq!(counts, [0, 0, 1]);
    // A storyteller's own character's tokens count too.
    place(&mut table, "P1", label("crow-a", "Pecked"), false);
    let teller = support::TELLER;
    table.tell(Command::AddReminder {
        seat: teller,
        says: pecked(),
        cause: false,
        duplicates: false,
    });
    assert_eq!(count(&table, "P1"), 0);
    // Other tokens, and the storyteller's own words, aren't touched.
    place(&mut table, "P2", label("picker-a", "Ripe"), false);
    place(&mut table, "P2", custom("Hm"), false);
    place(&mut table, "P3", custom("Hm"), false);
    assert_eq!((count(&table, "P2"), count(&table, "P3")), (2, 1));
}

#[test]
fn a_token_the_pack_lists_twice_is_out_twice() {
    let mut table = table().traits();
    let kept = || label("keeper", "Kept");
    for seat in ["P1", "P2", "P3"] {
        place(&mut table, seat, kept(), false);
    }
    // The one placed first went.
    let counts: Vec<usize> = ["P1", "P2", "P3"].map(|seat| count(&table, seat)).into();
    assert_eq!(counts, [0, 1, 1]);
    place(&mut table, "P1", kept(), false);
    let counts: Vec<usize> = ["P1", "P2", "P3"].map(|seat| count(&table, seat)).into();
    assert_eq!(counts, [1, 0, 1]);
}

/// Where the extra steps of this night come, by the step they follow.
fn turns(table: &Table, first: bool) -> Vec<(String, String, Vec<uuid::Uuid>, uuid::Uuid)> {
    let content = &table.content;
    let steps = if first {
        &content.first_night
    } else {
        &content.other_night
    };
    let seats = table.board().seats;
    let taken = lots_core::game::turns_taken(content, &seats, steps);
    taken
        .into_iter()
        .map(|turn| {
            let after = steps[turn.after].id.clone();
            (after, turn.character, turn.holders, turn.at)
        })
        .collect()
}

#[test]
fn a_token_wakes_its_character_at_the_step_of_the_seat_it_lies_on() {
    let mut table = table().traits();
    table.deal_to("P5", "sleeper");
    let dreaming = || label("sleeper", "Dreaming");
    // Picker a wakes on both nights, crow a on the others, and picker c never.
    for seat in ["P2", "P1", "P4"] {
        place(&mut table, seat, dreaming(), true);
    }
    let (p1, p2, p5) = (table.id("P1"), table.id("P2"), table.id("P5"));
    let sleeper = || "sleeper".to_string();
    assert_eq!(
        turns(&table, true),
        [("picker-a".into(), sleeper(), vec![p5], p2)]
    );
    assert_eq!(
        turns(&table, false),
        [
            ("picker-a".into(), sleeper(), vec![p5], p2),
            ("crow-a".into(), sleeper(), vec![p5], p1),
        ]
    );
    // Upside down, it counts for nothing.
    let reminder = table.seat("P2").reminders[0].id;
    table.tell(Command::TurnReminder {
        reminder,
        turned: true,
    });
    assert_eq!(
        turns(&table, false),
        [("crow-a".into(), sleeper(), vec![p5], p1)]
    );
    // Other tokens on the seat don't.
    place(&mut table, "P3", label("picker-a", "Ripe"), true);
    assert_eq!(turns(&table, true), []);
    // Players aren't sent the tokens, and so nothing of the steps.
    let ada = table.join_at(7, "P5");
    let public = table.public(ada);
    assert!(public.seats.iter().all(|seat| seat.reminders.is_empty()));
}

#[test]
fn with_a_condition_only_while_the_holder_has_that_token() {
    let mut table = table().traits();
    table.deal_to("P5", "sprite");
    place(&mut table, "P2", label("sprite", "Charmed"), false);
    assert_eq!(turns(&table, false), []);
    // On another seat, it isn't the holder's.
    place(&mut table, "P3", label("sprite", "Awake"), false);
    assert_eq!(turns(&table, false), []);
    place(&mut table, "P5", label("sprite", "Awake"), false);
    let (p2, p5) = (table.id("P2"), table.id("P5"));
    assert_eq!(
        turns(&table, false),
        [("picker-a".into(), "sprite".into(), vec![p5], p2)]
    );
    let reminder = table.seat("P5").reminders[0].id;
    table.tell(Command::TurnReminder {
        reminder,
        turned: true,
    });
    assert_eq!(turns(&table, false), []);
}
