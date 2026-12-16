//! What everyone sees of the final reveal (User Story 7, FR-034).

mod support;

use lots_core::command::Command;
use lots_core::content::Side;
use lots_core::game::Phase;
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
