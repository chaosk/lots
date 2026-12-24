//! People in seats: sitting, leaving, and taking over (FR-003, FR-022 to
//! FR-026, FR-030).

mod support;

use lots_core::command::{Command, Rejection, Warning};
use lots_core::part::Part;
use lots_core::session::{BRIEFLY_MS, SEAT_KEPT_MS};
use lots_core::view::Sitter;
use support::{TELLER, Table, custom};
use uuid::Uuid;

fn sitter(table: &Table, seat: Uuid, seen_by: Uuid) -> Sitter {
    let seats = table.public(seen_by).seats;
    seats.iter().find(|one| one.id == seat).unwrap().sitter
}

#[test]
fn a_spectator_sits_down_and_gives_the_seat_their_name() {
    let mut table = Table::seated(5);
    let seat = table.id("P2");
    let (wren, finch) = (table.join(1, "Wren"), table.join(2, "Finch"));
    assert_eq!(sitter(&table, seat, finch), Sitter::Nobody);
    assert_eq!(table.public(finch).spectators.len(), 2);
    table.tell_as(wren, Command::Sit { seat });
    assert_eq!(table.session.part_of(wren), Some(Part::Player { seat }));
    assert_eq!(sitter(&table, seat, finch), Sitter::Here);
    assert_eq!(table.names()[1], "Wren");
    assert_eq!(table.public(finch).spectators.len(), 1);
    // The second one to choose it is told, and so is whoever sits already.
    assert_eq!(
        table.rejected_as(finch, Command::Sit { seat }),
        Rejection::SeatTaken
    );
    let other = table.id("P3");
    assert_eq!(
        table.rejected_as(wren, Command::Sit { seat: other }),
        Rejection::NotAllowed
    );
    let nowhere = Uuid::from_u128(5);
    assert_eq!(
        table.rejected_as(finch, Command::Sit { seat: nowhere }),
        Rejection::NoSuchSeat
    );
}

#[test]
fn everyone_sees_storytellers_pronouns_as_they_see_players() {
    let mut table = Table::seated(5);
    table.around.names.insert(TELLER, "Morgan".into());
    let ada = table.join_at(1, "P1");
    let wren = table.join(2, "Wren");
    for (who, pronouns) in [(TELLER, "she/her"), (ada, "they/them")] {
        table.around.pronouns.insert(who, pronouns.into());
    }
    for seen_by in [ada, wren] {
        let public = table.public(seen_by);
        let teller = public.storytellers.iter().find(|one| one.id == TELLER);
        assert_eq!(teller.unwrap().pronouns.as_deref(), Some("she/her"));
        let seat = public.seats.iter().find(|one| one.name == "P1").unwrap();
        assert_eq!(seat.pronouns.as_deref(), Some("they/them"));
    }
    let board = table.board();
    assert_eq!(board.storytellers[0].pronouns.as_deref(), Some("she/her"));
    // Without any, there are none to show.
    table.around.pronouns.remove(&TELLER);
    assert_eq!(table.public(wren).storytellers[0].pronouns, None);
}

#[test]
fn leaving_or_being_freed_empties_a_seat_at_once() {
    let mut table = Table::seated(5);
    let (wren, finch) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    let (one, two) = (table.id("P1"), table.id("P2"));
    table.tell_as(wren, Command::LeaveSeat);
    table.tell(Command::FreeSeat { seat: two });
    for (person, seat) in [(wren, one), (finch, two)] {
        assert_eq!(table.session.part_of(person), Some(Part::Spectator));
        assert_eq!(table.session.sitter(seat), None);
    }
    assert_eq!(
        table.rejected(Command::FreeSeat { seat: two }),
        Rejection::NotHere
    );
    table.tell_as(wren, Command::Sit { seat: two });
}

#[test]
fn someone_whose_seat_goes_becomes_a_spectator() {
    let mut table = Table::seated(5);
    let (wren, finch) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    let seat = table.id("P1");
    table.tell(Command::RemoveSeat { seat });
    assert_eq!(table.session.part_of(wren), Some(Part::Spectator));
    assert!(matches!(
        table.session.part_of(finch),
        Some(Part::Player { .. })
    ));
    assert_eq!(table.insist(Command::ClearSeats), [Warning::ClearsSeats]);
    assert_eq!(table.session.part_of(finch), Some(Part::Spectator));
}

#[test]
fn an_absent_players_seat_is_kept_for_three_minutes() {
    let mut table = Table::by_day(5);
    let ada = table.join_at(1, "P1");
    let wren = table.join(2, "Wren");
    let seat = table.id("P1");
    table.tell_as(
        ada,
        Command::AddNote {
            seat,
            says: custom("secret"),
            duplicates: true,
        },
    );
    table.mark("P1");

    let left = table.now;
    table.around.away.insert(ada, left);
    assert_eq!(sitter(&table, seat, wren), Sitter::Away { since: left });
    table.now = left + SEAT_KEPT_MS - 1;
    assert_eq!(
        table.rejected_as(wren, Command::Sit { seat }),
        Rejection::SeatTaken
    );
    table.now += 1;
    table.tell_as(wren, Command::Sit { seat });
    assert_eq!(table.session.part_of(ada), Some(Part::Spectator));

    // The newcomer gets a blank screen, and what everyone knows.
    let view = table.player(wren);
    assert_eq!((&view.own.character, view.own.alignment), (&None, None));
    assert!(view.own.suspicions.is_empty() && view.own.bluffs.is_empty());
    assert!(view.public.seats[0].dead);
    assert!(!serde_json::to_string(&view).unwrap().contains("secret"));
}

#[test]
fn a_screen_waits_for_its_player_until_someone_else_sits_there() {
    let mut table = Table::seated(5);
    let ada = table.join_at(1, "P1");
    let wren = table.join(2, "Wren");
    let (seat, other) = (table.id("P1"), table.id("P2"));
    table.choose(4, 1);
    table.tell(Command::Deal);
    let before = table.player(ada).own;
    assert!(before.character.is_some());

    table.tell_as(ada, Command::LeaveSeat);
    table.tell_as(ada, Command::Sit { seat: other });
    assert_eq!(table.player(ada).own.character, None);
    table.tell_as(ada, Command::LeaveSeat);
    table.tell_as(ada, Command::Sit { seat });
    assert_eq!(table.player(ada).own, before);

    table.tell_as(ada, Command::LeaveSeat);
    table.tell_as(wren, Command::Sit { seat });
    table.tell_as(wren, Command::LeaveSeat);
    table.tell_as(ada, Command::Sit { seat });
    assert_eq!(table.player(ada).own.character, None);
}

#[test]
fn whoever_is_away_too_long_goes_to_watch() {
    let mut table = Table::dealt(5);
    let (ada, wren) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    let teller = table.session.owner;
    let seat = table.id("P1");
    let left = table.now;
    table.around.away.insert(ada, left);
    table.around.away.insert(teller, left + 1);
    let at = table.session.makes_way_at(&table.around);
    assert_eq!(at, Some(left + SEAT_KEPT_MS));
    assert!(
        table
            .session
            .make_way(left + SEAT_KEPT_MS - 1, &table.around)
            .is_none()
    );

    let session = table
        .session
        .make_way(left + SEAT_KEPT_MS, &table.around)
        .unwrap();
    assert_eq!(session.part_of(ada), Some(Part::Spectator));
    assert_eq!(session.sitter(seat), None);
    // The seat keeps what is on it, for whoever sits there next.
    assert!(session.game.seat(seat).unwrap().character.is_some());
    // Whoever is here stays, and the storyteller has a moment longer.
    assert_eq!(
        session.part_of(wren),
        Some(Part::Player {
            seat: table.id("P2")
        })
    );
    assert_eq!(session.part_of(teller), Some(Part::Storyteller));
    // Watching and still away, Ada is gone too, at once.
    assert_eq!(session.makes_way_at(&table.around), Some(left + BRIEFLY_MS));
    let session = session
        .make_way(left + SEAT_KEPT_MS, &table.around)
        .unwrap();
    assert_eq!(session.part_of(ada), None);

    let session = session
        .make_way(left + 1 + SEAT_KEPT_MS, &table.around)
        .unwrap();
    assert_eq!(session.part_of(teller), Some(Part::Spectator));
    // The session's owner stays, to find it again.
    assert_eq!(session.owner, teller);
    assert_eq!(session.makes_way_at(&table.around), None);
}

#[test]
fn a_spectator_who_is_away_is_gone_once_a_reload_would_be_over() {
    let mut table = Table::seated(5);
    let finch = table.join(2, "Finch");
    let left = table.now;
    table.around.away.insert(finch, left);
    let at = table.session.makes_way_at(&table.around);
    assert_eq!(at, Some(left + BRIEFLY_MS));
    assert!(
        table
            .session
            .make_way(left + BRIEFLY_MS - 1, &table.around)
            .is_none()
    );
    let session = table
        .session
        .make_way(left + BRIEFLY_MS, &table.around)
        .unwrap();
    assert_eq!(session.part_of(finch), None);
    // Coming back, they are new, and not kept out.
    assert!(session.enter(finch, left + BRIEFLY_MS + 1).is_some());
}
