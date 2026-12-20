//! What a session can do before its files are chosen, and what stays when they
//! change (User Story 8, FR-023, FR-047).

mod support;

use lots_core::command::{Command, Refusal, Rejection, Says};
use lots_core::content::{Content, Side};
use lots_core::game::{Game, Phase, Timer};
use support::{TELLER, Table};

fn without_files() -> Table {
    let mut table = Table::new();
    table.content = Content::none();
    table
}

fn add(name: &str) -> Command {
    Command::AddSeat {
        name: name.into(),
        to: None,
    }
}

#[test]
fn files_are_either_chosen_or_not() {
    assert!(Content::none().is_none());
    assert!(!support::content().is_none());
}

#[test]
fn players_can_sit_down_before_files_are_chosen() {
    let mut table = without_files();
    for name in ["Ada", "Bo", "Cy"] {
        table.tell(add(name));
    }
    let [ada, bo, cy] = [0, 1, 2].map(|at| table.session.game.seats[at].id);
    table.tell(Command::SwapSeats { seats: [ada, cy] });
    table.tell(Command::MoveSeat { seat: bo, to: 0 });
    table.tell(Command::RenameSeat {
        seat: bo,
        name: "Bea".into(),
    });
    table.tell(Command::ShuffleSeats);
    table.tell(Command::RemoveSeat { seat: cy });
    table.tell(Command::StartTimer { seconds: 60 });
    table.tell(Command::StopTimer);
    let board = table.board();
    assert_eq!(board.seats.len(), 2);
    assert_eq!((board.size, board.usual), (None, None));
}

#[test]
fn everything_else_waits_for_the_files() {
    let mut table = without_files();
    table.tell(add("Ada"));
    let seat = table.session.game.seats[0].id;
    let before = table.session.game.clone();
    let says = Says::Custom { text: "Hm".into() };
    for command in [
        Command::Advance,
        Command::Deal,
        Command::ChooseCharacters {
            characters: Vec::new(),
        },
        Command::MarkDeath { seat },
        Command::AddReminder {
            seat,
            says,
            cause: false,
            duplicates: false,
        },
        Command::SetCharacter {
            seat,
            character: Some("pedlar".into()),
        },
        Command::StartReveal { winner: Side::Good },
    ] {
        let answer = table.ask(TELLER, &command, &[]);
        assert_eq!(
            answer,
            Err(Refusal::Rejected(Rejection::NoFiles)),
            "{command:?}"
        );
    }
    assert_eq!(table.session.game, before);
}

#[test]
fn starting_over_keeps_who_sits_where_and_nothing_else() {
    let mut table = Table::by_day(8);
    table.add_traveller("Tess");
    let [one, two] = [0, 1].map(|at| table.session.game.seats[at].id);
    table.tell(Command::MarkDeath { seat: one });
    table.tell(Command::AddReminder {
        seat: two,
        says: Says::Custom { text: "Hm".into() },
        cause: false,
        duplicates: false,
    });
    table.tell(Command::StartTimer { seconds: 60 });
    let before = table.session.game.clone();
    let after = before.start_over();

    let sitting = |game: &Game| -> Vec<_> {
        let seats = game.seats.iter();
        seats.map(|seat| (seat.id, seat.name.clone())).collect()
    };
    assert_eq!(sitting(&after), sitting(&before));
    for seat in &after.seats {
        assert!(!seat.traveller && !seat.dead && !seat.final_vote_spent);
        assert_eq!(
            (&seat.character, &seat.dealt, seat.alignment),
            (&None, &None, None)
        );
        assert!(seat.reminders.is_empty() && seat.unannounced.is_none());
    }
    assert_eq!((after.phase, after.timer), (Phase::Setup, Timer::Stopped));
    // The rest is as in a game that never began.
    let mut rest = after;
    rest.seats.clear();
    assert_eq!(rest, Game::new());
}

#[test]
fn only_people_in_their_places_can_be_kept() {
    let mut table = Table::seated(8);
    assert!(!table.session.game.has_begun());
    let seat = table.session.game.seats[0].id;
    table.tell(Command::RemoveSeat { seat });
    table.tell(Command::ShuffleSeats);
    assert!(!table.session.game.has_begun());
    // A new game keeps the characters chosen, so choosing them loses nothing.
    table.choose(5, 2);
    assert!(!table.session.game.has_begun());
    assert_ne!(table.session.game, table.session.game.start_over());
    assert!(Table::by_day(8).session.game.has_begun());
    assert!(!Table::by_day(8).session.game.start_over().has_begun());
}
