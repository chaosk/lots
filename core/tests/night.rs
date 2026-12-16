//! Running the night (User Story 3).

mod support;

use lots_core::command::{Command, Rejection};
use lots_core::game::Phase;
use support::{Table, custom, label, step};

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
        table.set_character(name, character);
    }
    table
}

#[test]
fn phases_follow_each_other() {
    let mut table = table();
    assert_eq!(table.board().phase, Phase::Setup);
    assert!(table.board().night.is_empty());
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
fn the_order_holds_characters_in_play_and_the_packs_steps() {
    let mut table = table();
    table.tell(Command::AddMutator {
        character: "drought".into(),
    });
    table.tell(Command::Advance);
    assert_eq!(table.night(), ["dusk", "picker-b/P3", "picker-a/P2"]);
    assert_eq!(
        table.board().night[0].reminder.as_deref(),
        Some("Eyes closed.")
    );
    table.add_traveller("Guest");
    table.tell(Command::Advance);
    table.tell(Command::Advance);
    assert_eq!(
        table.night(),
        [
            "dusk",
            "picker-a/P2",
            "pedlar/Guest",
            "crow-a/P1",
            "drought"
        ]
    );
}

#[test]
fn two_seats_with_one_character_have_a_step_each() {
    let mut table = table();
    table.set_character("P5", "picker-a");
    table.tell(Command::Advance);
    assert_eq!(
        table.night(),
        ["dusk", "picker-b/P3", "picker-a/P2", "picker-a/P5"]
    );
    let (two, five) = (table.id("P2"), table.id("P5"));
    table.tell(Command::TickStep {
        step: step("picker-a", Some(five)),
        done: true,
    });
    let done: Vec<bool> = table.board().night.iter().map(|line| line.done).collect();
    assert_eq!(done, [false, false, false, true]);
    table.tell(Command::TickStep {
        step: step("picker-a", Some(five)),
        done: false,
    });
    assert!(table.board().night.iter().all(|line| !line.done));
    assert_eq!(
        table.rejected(Command::TickStep {
            step: step("picker-b", Some(two)),
            done: true
        }),
        Rejection::NoSuchStep
    );
}

#[test]
fn ticks_are_cleared_each_night() {
    let mut table = table();
    table.tell(Command::Advance);
    table.tell(Command::TickStep {
        step: step("dusk", None),
        done: true,
    });
    table.tell(Command::Advance);
    assert_eq!(
        table.rejected(Command::TickStep {
            step: step("dusk", None),
            done: true
        }),
        Rejection::OnlyAtNight
    );
    table.tell(Command::Advance);
    assert!(table.board().night.iter().all(|line| !line.done));
}

#[test]
fn steps_of_dead_players_stay_and_are_marked() {
    let mut table = table();
    table.tell(Command::Advance);
    table.tell(Command::Advance);
    table.mark("P2");
    table.tell(Command::Advance);
    table.mark("P1");
    assert_eq!(table.night(), ["dusk", "picker-a/P2", "crow-a/P1"]);
    let night = table.board().night;
    assert!(night[1].dead && night[1].unannounced.is_none());
    // Not announced yet: living to everyone else, with the mark beside it.
    assert!(!night[2].dead && night[2].unannounced.is_some());
}

#[test]
fn markers_can_come_from_any_character_or_say_anything() {
    let mut table = table();
    let seat = table.id("P2");
    // Crow c isn't in play.
    table.tell(Command::AddMarker {
        seat,
        says: label("crow-c", "Pecked"),
    });
    table.tell(Command::AddMarker {
        seat,
        says: custom(" Ask about the map "),
    });
    let says: Vec<_> = table
        .seat("P2")
        .markers
        .into_iter()
        .map(|marker| marker.says)
        .collect();
    assert_eq!(
        says,
        [label("crow-c", "Pecked"), custom("Ask about the map")]
    );
    assert_eq!(
        table.rejected(Command::AddMarker {
            seat,
            says: label("crow-c", "Ripe")
        }),
        Rejection::NoSuchLabel
    );
    assert_eq!(
        table.rejected(Command::AddMarker {
            seat,
            says: label("nobody", "Ripe")
        }),
        Rejection::NoSuchCharacter
    );
    for text in ["", "  ", &"x".repeat(101)] {
        assert_eq!(
            table.rejected(Command::AddMarker {
                seat,
                says: custom(text)
            }),
            Rejection::BadText
        );
    }
}

#[test]
fn markers_stay_until_removed() {
    let mut table = table();
    let seat = table.id("P2");
    table.tell(Command::AddMarker {
        seat,
        says: label("crow-a", "Pecked"),
    });
    table.set_character("P1", "picker-e");
    for _ in 0..4 {
        table.tell(Command::Advance);
    }
    let marker = table.seat("P2").markers[0].id;
    let to = table.id("P4");
    table.tell(Command::MoveMarker { marker, seat: to });
    assert!(table.seat("P2").markers.is_empty());
    assert_eq!(table.seat("P4").markers[0].id, marker);
    table.tell(Command::RemoveMarker { marker });
    assert!(table.seat("P4").markers.is_empty());
    assert_eq!(
        table.rejected(Command::RemoveMarker { marker }),
        Rejection::NoSuchMarker
    );
}

#[test]
fn a_seat_holds_only_so_many_markers() {
    let mut table = table();
    let seat = table.id("P2");
    for number in 0..30 {
        table.tell(Command::AddMarker {
            seat,
            says: custom(&number.to_string()),
        });
    }
    assert_eq!(
        table.rejected(Command::AddMarker {
            seat,
            says: custom("31")
        }),
        Rejection::TooManyMarkers
    );
}
