//! Players' own screens: what is sent to them, and what they write down
//! (FR-009, FR-011, FR-026, FR-028 to FR-030, FR-048).

mod support;

use lots_core::command::{Command, Rejection, Warning};
use lots_core::content::Side;
use lots_core::game::Before;
use support::{TELLER, Table, custom, label};
use uuid::Uuid;

#[test]
fn assigning_sends_every_seated_player_their_own_character() {
    let mut table = Table::seated(8);
    let (ada, bo) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    let wren = table.join(3, "Wren");
    assert_eq!(table.rejected(Command::SendCharacters), Rejection::NotDealt);
    let mut before = table.public(wren);
    table.choose(6, 2);
    table.tell(Command::Deal);
    for (person, name) in [(ada, "P1"), (bo, "P2")] {
        let (own, seat) = (table.player(person).own, table.seat(name));
        assert!(own.character.is_some());
        assert_eq!(
            (own.character, own.alignment),
            (seat.character, seat.alignment)
        );
    }
    // Everyone else only hears that the game can begin.
    before.before = Before::Prepared;
    assert_eq!(table.public(wren), before);
    assert!(table.board().unsent.is_empty());
    assert_eq!(
        table.rejected(Command::SendCharacters),
        Rejection::CharactersSent
    );

    // Others would only replace them if the storyteller is sure.
    assert_eq!(table.insist(Command::Deal), [Warning::CharactersSeen]);
    assert_eq!(table.player(ada).own.character, table.seat("P1").character);

    // Nobody hears of later changes.
    table.tell(Command::Advance);
    let sent = table.see(ada);
    table.set_character("P1", "picker-j");
    let seat = table.id("P1");
    table.tell(Command::SetAlignment {
        seat,
        alignment: Some(Side::Evil),
    });
    assert_eq!(table.see(ada), sent);
}

#[test]
fn whoever_sits_down_later_is_sent_what_the_seat_was_assigned() {
    let mut table = Table::seated(8);
    let ada = table.join_at(1, "P1");
    let (wren, finch) = (table.join(2, "Wren"), table.join(3, "Finch"));
    table.choose(6, 2);
    table.tell(Command::Deal);
    let (one, five) = (table.id("P1"), table.id("P5"));
    table.tell_as(wren, Command::Sit { seat: five });
    assert_eq!(table.player(wren).own.character, None);
    assert_eq!(table.board().unsent, [five]);

    // What they really are by now is the storytellers' business.
    table.tell(Command::Advance);
    table.set_character("Wren", "picker-j");
    let first = table.seat("Wren").dealt;
    let others = table.see(ada);
    table.tell(Command::SendCharacters);
    let own = table.player(wren).own;
    assert_eq!(own.character, first);
    assert!(own.character.is_some() && own.alignment.is_some());
    assert_eq!(table.see(ada), others);
    assert!(table.board().unsent.is_empty());

    // Taking over a seat whose player has seen theirs gives nothing.
    table.tell_as(ada, Command::LeaveSeat);
    table.tell_as(finch, Command::Sit { seat: one });
    assert!(table.board().unsent.is_empty());
    assert_eq!(table.player(finch).own.character, None);
    assert_eq!(
        table.rejected(Command::SendCharacters),
        Rejection::CharactersSent
    );
}

#[test]
fn a_travellers_character_is_public_and_their_side_is_not() {
    let mut table = Table::dealt(8);
    let ada = table.join_at(1, "P1");
    let wren = table.join(2, "Wren");
    table.tell(Command::SendCharacters);
    assert!(table.player(ada).own.character.is_some());
    table.set_character("P1", "pedlar");
    let seat = table.id("P1");
    table.tell(Command::SetAlignment {
        seat,
        alignment: Some(Side::Evil),
    });
    for who in [ada, wren] {
        let one = &table.public(who).seats[0];
        assert!(one.traveller);
        assert_eq!(
            (one.character.as_deref(), one.alignment),
            (Some("pedlar"), None)
        );
    }
    let own = table.player(ada).own;
    assert_eq!((own.character, own.alignment), (None, None));
}

#[test]
fn what_a_player_writes_down_is_only_theirs() {
    let mut table = Table::dealt(8);
    let (ada, bo) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    let others = [TELLER, bo].map(|who| table.see(who));
    let game = table.session.game.clone();
    let two = table.id("P2");
    let crow = || Some("crow-a".to_string());
    table.tell_as(ada, Command::SetOwnCharacter { character: crow() });
    table.tell_as(
        ada,
        Command::SetOwnAlignment {
            alignment: Some(Side::Evil),
        },
    );
    table.tell_as(
        ada,
        Command::SetOwnBluffs {
            characters: vec!["picker-a".into(), "picker-b".into()],
        },
    );
    table.tell_as(
        ada,
        Command::Suspect {
            seat: two,
            character: crow(),
            alignment: Some(Side::Good),
        },
    );
    table.tell_as(
        ada,
        Command::AddNote {
            seat: two,
            says: label("crow-a", "Pecked"),
        },
    );
    table.tell_as(
        ada,
        Command::AddNote {
            seat: two,
            says: custom("  quiet today "),
        },
    );
    assert_eq!([TELLER, bo].map(|who| table.see(who)), others);
    assert_eq!(table.session.game, game);

    let own = table.player(ada).own;
    assert_eq!((own.character, own.alignment), (crow(), Some(Side::Evil)));
    assert_eq!(own.bluffs, ["picker-a", "picker-b"]);
    let suspicion = &own.suspicions[&two];
    assert_eq!(
        (&suspicion.character, suspicion.alignment),
        (&crow(), Some(Side::Good))
    );
    assert_eq!(suspicion.notes[1].says, custom("quiet today"));

    let note = suspicion.notes[0].id;
    table.tell_as(ada, Command::RemoveNote { note });
    assert_eq!(table.player(ada).own.suspicions[&two].notes.len(), 1);
}

#[test]
fn notes_are_checked_like_the_boards() {
    let mut table = Table::dealt(8);
    let ada = table.join_at(1, "P1");
    let seat = table.id("P2");
    let unknown = || Some("nobody".to_string());
    let long = "x".repeat(101);
    for (command, rejection) in [
        (
            Command::SetOwnCharacter {
                character: unknown(),
            },
            Rejection::NoSuchCharacter,
        ),
        (
            Command::Suspect {
                seat,
                character: unknown(),
                alignment: None,
            },
            Rejection::NoSuchCharacter,
        ),
        (
            Command::Suspect {
                seat: Uuid::nil(),
                character: None,
                alignment: None,
            },
            Rejection::NoSuchSeat,
        ),
        (
            Command::AddNote {
                seat,
                says: label("crow-a", "Other"),
            },
            Rejection::NoSuchLabel,
        ),
        (
            Command::AddNote {
                seat,
                says: custom(&long),
            },
            Rejection::BadText,
        ),
        (
            Command::SetOwnBluffs {
                characters: vec!["drought".into()],
            },
            Rejection::NoSuchCharacter,
        ),
        (
            Command::SetOwnBluffs {
                characters: ["a", "b", "c"].map(|l| format!("picker-{l}")).into(),
            },
            Rejection::TooManyBluffs { most: 2 },
        ),
    ] {
        assert_eq!(table.rejected_as(ada, command), rejection);
    }
    for _ in 0..20 {
        table.tell_as(
            ada,
            Command::AddNote {
                seat,
                says: custom("x"),
            },
        );
    }
    let one_more = Command::AddNote {
        seat,
        says: custom("x"),
    };
    assert_eq!(table.rejected_as(ada, one_more), Rejection::TooManyMarkers);
}

#[test]
fn notes_move_and_go_with_their_seats() {
    let mut table = Table::dealt(8);
    let ada = table.join_at(1, "P1");
    let (two, three) = (table.id("P2"), table.id("P3"));
    for seat in [two, three] {
        table.tell_as(
            ada,
            Command::AddNote {
                seat,
                says: custom("x"),
            },
        );
    }
    let before = table.player(ada).own;
    table.tell(Command::SwapSeats {
        seats: [two, three],
    });
    table.tell(Command::MoveSeat { seat: two, to: 0 });
    assert_eq!(table.player(ada).own, before);
    table.tell(Command::RemoveSeat { seat: two });
    let seats: Vec<_> = table.player(ada).own.suspicions.into_keys().collect();
    assert_eq!(seats, [three]);
}

#[test]
fn another_game_starts_with_blank_screens_and_the_same_people() {
    let mut table = Table::by_day(8);
    let ada = table.join_at(1, "P1");
    let seat = table.id("P1");
    table.tell_as(
        ada,
        Command::AddNote {
            seat,
            says: custom("x"),
        },
    );
    assert_eq!(
        table.insist(Command::StartAnotherGame),
        [Warning::ClearsGame]
    );
    let view = table.player(ada);
    assert_eq!((view.own.seat, view.public.number), (seat, 2));
    assert!(view.own.suspicions.is_empty());
    assert!(!table.session.game.has_begun());
    // Notes on an empty board are no reason to ask, which would give them away.
    table.tell_as(
        ada,
        Command::AddNote {
            seat,
            says: custom("x"),
        },
    );
    table.tell(Command::StartAnotherGame);
    table.tell_as(
        ada,
        Command::AddNote {
            seat,
            says: custom("x"),
        },
    );
}

#[test]
fn only_those_who_see_the_board_have_earlier_votes() {
    let mut table = Table::by_day(5);
    let (ada, wren) = (table.join_at(1, "P1"), table.join(2, "Wren"));
    let first = table.vote("P1", "P2", 3);
    for who in [ada, wren] {
        assert_eq!(table.public(who).votes, std::slice::from_ref(&first));
    }
    let second = table.vote("P2", "P3", 1);
    assert_eq!(table.board().votes.len(), 2);
    for who in [ada, wren] {
        assert_eq!(table.public(who).votes, std::slice::from_ref(&second));
    }
    table.tell(Command::Advance);
    table.tell(Command::Advance);
    for who in [ada, wren] {
        assert!(table.public(who).votes.is_empty());
    }
}
