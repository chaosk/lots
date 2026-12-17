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
fn markers_can_come_from_any_character_or_say_anything() {
    let mut table = table();
    let seat = table.id("P2");
    // Crow c isn't in play.
    table.tell(Command::AddMarker {
        seat,
        says: label("crow-c", "Pecked"),
        cause: false,
    });
    table.tell(Command::AddMarker {
        seat,
        says: custom(" Ask about the map "),
        cause: false,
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
            says: label("crow-c", "Ripe"),
            cause: false
        }),
        Rejection::NoSuchLabel
    );
    assert_eq!(
        table.rejected(Command::AddMarker {
            seat,
            says: label("nobody", "Ripe"),
            cause: false
        }),
        Rejection::NoSuchCharacter
    );
    for text in ["", "  ", &"x".repeat(101)] {
        assert_eq!(
            table.rejected(Command::AddMarker {
                seat,
                says: custom(text),
                cause: false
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
        cause: false,
    });
    table.deal_to("P1", "picker-e");
    for _ in 0..4 {
        table.tell(Command::Advance);
    }
    let marker = table.seat("P2").markers[0].id;
    table.tell(Command::TurnMarker {
        marker,
        turned: true,
    });
    assert!(table.seat("P2").markers[0].turned);
    let text = "Other words".to_string();
    assert_eq!(
        table.rejected(Command::RewriteMarker { marker, text }),
        Rejection::NotYourWords
    );
    table.tell(Command::RemoveMarker { marker });
    assert!(table.seat("P2").markers.is_empty());
    assert_eq!(
        table.rejected(Command::RemoveMarker { marker }),
        Rejection::NoSuchMarker
    );
}

#[test]
fn own_words_can_be_rewritten() {
    let mut table = table();
    let seat = table.id("P2");
    table.tell(Command::AddMarker {
        seat,
        says: custom("Saw a light"),
        cause: false,
    });
    let marker = table.seat("P2").markers[0].id;
    let write = |text: &str| Command::RewriteMarker {
        marker,
        text: text.into(),
    };
    table.tell(write("  Saw two lights "));
    assert_eq!(table.seat("P2").markers[0].says, custom("Saw two lights"));
    assert_eq!(table.rejected(write(" ")), Rejection::BadText);
}

#[test]
fn a_seat_holds_only_so_many_markers() {
    let mut table = table();
    let seat = table.id("P2");
    for number in 0..30 {
        table.tell(Command::AddMarker {
            seat,
            says: custom(&number.to_string()),
            cause: false,
        });
    }
    assert_eq!(
        table.rejected(Command::AddMarker {
            seat,
            says: custom("31"),
            cause: false
        }),
        Rejection::TooManyMarkers
    );
}
