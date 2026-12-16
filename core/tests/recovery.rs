//! Going back, cancelling, the final reveal and reopening (User Story 6).

mod support;

use lots_core::command::{Command, Rejection, Warning};
use lots_core::content::Side;
use lots_core::game::Phase;
use lots_core::session::Session;
use support::{TELLER, Table, step};

#[test]
fn going_back_returns_the_phase_as_it_was_left() {
    let mut table = Table::dealt(8);
    table.tell(Command::Advance);
    table.tell(Command::TickStep {
        step: step("dusk", None),
        done: true,
    });
    table.tell(Command::Advance);
    table.vote("P1", "P2", 5);
    let day = table.board();

    table.tell(Command::Advance);
    table.mark("P6");
    assert_eq!(
        table.board().way_back.map(|back| back.phase),
        Some(Phase::Day { number: 1 })
    );
    table.now += 30_000;
    table.tell(Command::GoBack);
    let back = table.board();
    assert_eq!((back.phase, &back.votes), (day.phase, &day.votes));
    // What happened to players since then stays.
    assert!(table.seat("P6").unannounced.is_some());
    // There is no second step back.
    assert_eq!(table.rejected(Command::GoBack), Rejection::TooLateToGoBack);
}

#[test]
fn going_back_to_the_night_returns_its_ticks_and_drops_the_days_votes() {
    let mut table = Table::dealt(8);
    table.tell(Command::Advance);
    table.tell(Command::TickStep {
        step: step("dusk", None),
        done: true,
    });
    table.tell(Command::Advance);
    table.vote("P1", "P2", 5);
    table.mark("P3");
    table.tell(Command::GoBack);
    let board = table.board();
    assert!(board.night[0].done);
    assert!(board.votes.is_empty());
    assert!(table.seat("P3").dead, "changes to players are kept");
}

#[test]
fn a_night_or_day_knows_when_it_began() {
    let mut table = Table::dealt(5);
    assert_eq!(table.board().since, None);
    let night = table.now;
    table.tell(Command::Advance);
    assert_eq!(table.board().since, Some(night));
    table.now += 10_000;
    table.tell(Command::Advance);
    assert_eq!(table.board().since, Some(night + 10_000));
    // The same night goes on.
    table.tell(Command::GoBack);
    assert_eq!(table.board().since, Some(night));
}

#[test]
fn the_way_back_closes_after_thirty_seconds() {
    let mut table = Table::dealt(5);
    table.tell(Command::Advance);
    let until = table.board().way_back.unwrap().until;
    assert_eq!(until, table.now + 30_000);
    table.now += 30_001;
    assert_eq!(table.rejected(Command::GoBack), Rejection::TooLateToGoBack);
}

#[test]
fn characters_can_be_dealt_again_after_going_back_to_setup() {
    let mut table = Table::dealt(5);
    table.tell(Command::Advance);
    table.tell(Command::GoBack);
    table.tell(Command::Deal);
}

#[test]
fn an_open_vote_holds_the_phase() {
    let mut table = Table::by_day(5);
    table.nominate("P1", "P2");
    assert_eq!(table.rejected(Command::GoBack), Rejection::VoteOpen);
    assert_eq!(
        table.rejected(Command::StartReveal { winner: Side::Good }),
        Rejection::VoteOpen
    );
}

#[test]
fn the_winner_is_chosen_first_and_hidden_until_shown() {
    let mut table = Table::by_day(5);
    assert_eq!(table.rejected(Command::RevealWinner), Rejection::NoReveal);
    table.tell(Command::StartReveal { winner: Side::Evil });
    let reveal = table.board().reveal.unwrap();
    assert_eq!((reveal.winner, reveal.seats.len()), (None, 0));
    let (four, one) = (table.id("P4"), table.id("P1"));
    table.tell(Command::RevealSeat { seat: four });
    table.tell(Command::RevealSeat { seat: one });
    table.tell(Command::RevealSeat { seat: one });
    assert_eq!(table.board().reveal.unwrap().seats, [four, one]);
    table.tell(Command::RevealWinner);
    assert_eq!(table.board().reveal.unwrap().winner, Some(Side::Evil));
}

#[test]
fn a_cancelled_reveal_changes_nothing() {
    let mut table = Table::by_day(5);
    let before = table.board();
    table.tell(Command::StartReveal { winner: Side::Evil });
    let seat = table.id("P4");
    table.tell(Command::RevealSeat { seat });
    table.tell(Command::RevealWinner);
    assert_eq!(table.rejected(Command::Advance), Rejection::RevealOpen);
    assert_eq!(
        table.rejected(Command::MarkDeath { seat }),
        Rejection::RevealOpen
    );
    table.tell(Command::CancelReveal);
    assert_eq!(table.board(), before);
    table.mark("P4");
}

#[test]
fn finishing_the_reveal_ends_the_game() {
    let mut table = Table::by_day(5);
    table.tell(Command::StartReveal { winner: Side::Good });
    table.tell(Command::FinishReveal);
    let board = table.board();
    assert_eq!(board.phase, Phase::Ended);
    let reveal = board.reveal.unwrap();
    assert_eq!((reveal.winner, reveal.seats.len()), (Some(Side::Good), 5));
    assert_eq!(table.rejected(Command::CancelReveal), Rejection::GameEnded);
    assert_eq!(table.rejected(Command::Advance), Rejection::GameEnded);
}

#[test]
fn a_game_reopens_exactly_as_it_was() {
    let mut table = Table::by_day(8);
    table.add_traveller("Guest");
    table.mark("P7");
    table.vote("P1", "P2", 4);
    table.nominate("P2", "Guest");
    table.tell(Command::StartTimer { seconds: 90 });
    let saved = serde_json::to_string(&table.session).unwrap();
    let opened: Session = serde_json::from_str(&saved).unwrap();
    assert_eq!(opened, table.session);
    assert_eq!(
        opened.view(&table.content, TELLER, &table.around),
        table.see(TELLER)
    );
}

#[test]
fn one_acknowledged_warning_does_not_cover_another() {
    let mut table = Table::by_day(8);
    table.vote("P1", "P2", 2);
    table.mark("P1");
    let (one, two) = (table.id("P1"), table.id("P2"));
    let before = table.session.game.clone();
    let command = Command::Nominate {
        nominator: one,
        nominee: two,
    };
    let some = [Warning::DeadNominator { seat: one }];
    assert!(table.ask(TELLER, &command, &some).is_err());
    assert_eq!(table.session.game, before);
    assert_eq!(table.insist(command).len(), 3);
}
