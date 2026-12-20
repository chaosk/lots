//! What everyone sees of the final reveal (User Story 7, FR-034).

mod support;

use lots_core::command::{Command, Rejection, Sign};
use lots_core::content::Side;
use lots_core::game::{Phase, Timer};
use support::Table;

#[test]
fn everyone_sees_each_step_and_nothing_early() {
    let mut table = Table::by_day(8);
    let ada = table.join_at(1, "P1");
    let wren = table.join(2, "Wren");
    table.add_traveller("Tess");
    let quiet = [ada, wren].map(|who| table.see(who));
    let seat = table.id("P4");
    let truth = table.seat("P4");

    table.tell(Command::StartReveal { winner: Side::Evil });
    for who in [ada, wren] {
        let seen = table.public(who);
        let reveal = seen.reveal.unwrap();
        assert_eq!((reveal.winner, reveal.seats.len()), (None, 0));
        assert!(seen.seats.iter().all(|seat| seat.alignment.is_none()));
    }
    table.tell(Command::RevealSeat { seat });
    for who in [ada, wren] {
        for one in table.public(who).seats {
            if one.id == seat {
                assert_eq!(
                    (&one.character, one.alignment),
                    (&truth.character, truth.alignment)
                );
            } else {
                assert!(one.traveller || one.character.is_none());
            }
        }
    }
    table.tell(Command::RevealWinner);
    assert_eq!(table.public(wren).reveal.unwrap().winner, Some(Side::Evil));
    table.tell(Command::CancelReveal);
    assert_eq!([ada, wren].map(|who| table.see(who)), quiet);

    table.tell(Command::StartReveal { winner: Side::Good });
    table.tell(Command::FinishReveal);
    for who in [ada, wren] {
        let seen = table.public(who);
        assert_eq!(seen.phase, Phase::Ended);
        assert_eq!(seen.reveal.unwrap().winner, Some(Side::Good));
        assert!(seen.seats.iter().all(|seat| seat.character.is_some()));
        assert_eq!(seen.seats[8].alignment, Some(Side::Evil));
    }
    // The next one hides everything again.
    table.insist(Command::StartAnotherGame);
    let seen = table.public(ada);
    assert_eq!((seen.phase, seen.reveal), (Phase::Setup, None));
    assert!(
        seen.seats
            .iter()
            .all(|seat| seat.character.is_none() && !seat.dead)
    );
}

#[test]
fn the_next_game_is_set_up_over_a_finished_reveal() {
    let mut table = Table::by_day(8);
    let ada = table.join_at(1, "P1");
    table.tell(Command::StartReveal { winner: Side::Good });
    assert_eq!(table.rejected(Command::AddEmptySeat), Rejection::RevealOpen);
    table.tell(Command::FinishReveal);
    // What it showed stays, and the circle can be changed for the next game.
    table.tell(Command::AddEmptySeat);
    assert!(table.public(ada).reveal.is_some());
    assert_eq!(table.rejected(Command::Advance), Rejection::GameEnded);
}

#[test]
fn someone_who_played_as_another_character_is_shown_as_what_they_are() {
    let mut table = Table::by_day(8);
    let ada = table.join_at(1, "P1");
    let wren = table.join(2, "Wren");
    let (seat, other) = (table.id("P4"), table.id("P5"));
    let played = table.seat("P4").character.unwrap();
    let put = |table: &mut Table, seat, label: &str| {
        table.tell(Command::AddReminder {
            seat,
            says: support::label("scarecrow", label),
            cause: false,
            // The same token on two seats, to see that only a face-up one counts.
            duplicates: true,
        });
    };
    put(&mut table, seat, "Is the Scarecrow");
    put(&mut table, seat, "Straw");
    // Only the one reminder says so, and not while it is upside down.
    put(&mut table, other, "Straw");
    let last = table.id("P6");
    put(&mut table, last, "Is the Scarecrow");
    let reminder = table.seat("P6").reminders[0].id;
    table.tell(Command::TurnReminder {
        reminder,
        turned: true,
    });
    let quiet = table.see(wren);
    let board = table.board();
    assert_eq!(board.seats, table.session.game.seats);
    assert!(board.played_as.is_empty());

    table.tell(Command::StartReveal { winner: Side::Good });
    // A storyteller can see it coming, and nobody else.
    let board = table.board();
    let real = |id| {
        let seat = board.seats.iter().find(|one| one.id == id).unwrap();
        seat.character.clone().unwrap()
    };
    assert_eq!(real(seat), "scarecrow");
    assert_eq!(real(other), table.seat("P5").character.unwrap());
    assert_eq!(real(last), table.seat("P6").character.unwrap());
    assert_eq!(board.played_as, [(seat, played.clone())].into());
    for who in [ada, wren] {
        for one in table.public(who).seats {
            assert_eq!((one.character, one.played_as), (None, None));
        }
    }
    table.tell(Command::RevealSeat { seat });
    for who in [ada, wren] {
        let seats = table.public(who).seats;
        let shown = seats.iter().find(|one| one.id == seat).unwrap();
        assert_eq!(shown.character.as_deref(), Some("scarecrow"));
        assert_eq!(shown.played_as.as_ref(), Some(&played));
        assert_eq!(shown.alignment, Some(Side::Good));
        assert_eq!(
            seats.iter().filter(|one| one.played_as.is_some()).count(),
            1
        );
    }
    table.tell(Command::CancelReveal);
    assert_eq!(table.see(wren), quiet);
    assert_eq!(table.seat("P4").character, Some(played));
}

#[test]
fn hands_go_up_once_the_game_has_ended() {
    let mut table = Table::by_day(8);
    let ada = table.join_at(1, "P1");
    table.tell(Command::StartReveal { winner: Side::Good });
    table.tell(Command::FinishReveal);
    let raise = |raised| Command::RaiseHand {
        raised,
        hands: None,
        sign: Sign::Hand,
    };
    table.tell_as(ada, raise(true));
    table.tell(raise(true));
    let seat = table.id("P1");
    let teller = table.session.owner;
    assert_eq!(table.public(ada).hands, vec![seat, teller]);
    table.tell_as(ada, raise(false));
    assert_eq!(table.public(ada).hands, vec![teller]);
}

#[test]
fn the_timer_runs_once_the_game_has_ended() {
    let mut table = Table::by_day(8);
    let ada = table.join_at(1, "P1");
    table.tell(Command::StartReveal { winner: Side::Good });
    table.tell(Command::FinishReveal);
    table.tell(Command::StartTimer { seconds: 60 });
    let ends_at = table.now + 60_000;
    assert_eq!(table.public(ada).timer, Timer::Running { ends_at });
    table.tell(Command::StopTimer);
    assert_eq!(table.public(ada).timer, Timer::Stopped);
}
