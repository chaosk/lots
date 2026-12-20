//! What storytellers hold: a character of their own, which some abilities give
//! them, and reminder tokens beside it. Players keep notes on them too.

mod support;

use lots_core::command::{Command, Rejection};
use lots_core::view::View;
use support::{TELLER, Table, custom, label};

fn hold(character: Option<&str>) -> Command {
    Command::SetCharacter {
        seat: TELLER,
        character: character.map(str::to_string),
    }
}

#[test]
fn a_storyteller_holds_a_character_that_only_storytellers_see() {
    let mut table = Table::dealt(5);
    let ada = table.join_at(1, "P1");
    let wren = table.join(2, "Wren");
    let (before, watching) = (table.see(ada), table.see(wren));

    table.tell(hold(Some("scarecrow")));
    table.tell(Command::AddReminder {
        seat: TELLER,
        says: label("scarecrow", "Straw"),
        cause: false,
        duplicates: false,
    });
    let held = &table.board().held[&TELLER];
    assert_eq!(held.character.as_deref(), Some("scarecrow"));
    assert_eq!(held.reminders.len(), 1);
    // Nobody else learns of it.
    assert_eq!(table.see(ada), before);
    assert_eq!(table.see(wren), watching);
    // It is in play, so it gives bluffs as a dealt one would.
    assert_eq!(table.board().bluffs_wanted, 2);

    let reminder = held.reminders[0].id;
    table.tell(Command::TurnReminder {
        reminder,
        turned: true,
    });
    assert!(table.board().held[&TELLER].reminders[0].turned);
    table.tell(Command::RemoveReminder { reminder });
    table.tell(hold(None));
    assert!(table.board().held.is_empty());
    assert_eq!(table.board().bluffs_wanted, 0);

    // Only seats and storytellers hold anything.
    assert_eq!(
        table.rejected(Command::SetCharacter {
            seat: wren,
            character: Some("scarecrow".into()),
        }),
        Rejection::NoSuchSeat
    );
    assert_eq!(
        table.rejected(hold(Some("nobody"))),
        Rejection::NoSuchCharacter
    );
}

#[test]
fn a_new_game_takes_back_what_storytellers_held() {
    let mut table = Table::by_day(5);
    table.tell(hold(Some("gale")));
    table.insist(Command::StartAnotherGame);
    assert!(table.board().held.is_empty());
}

#[test]
fn players_note_what_storytellers_hold_for_themselves() {
    let mut table = Table::dealt(5);
    let (ada, bo) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    let others = table.see(bo);
    table.tell_as(
        ada,
        Command::Suspect {
            seat: TELLER,
            character: Some("scarecrow".into()),
            alignment: None,
        },
    );
    table.tell_as(
        ada,
        Command::AddNote {
            seat: TELLER,
            says: custom("has it"),
            duplicates: true,
        },
    );
    let noted = &table.player(ada).own.suspicions[&TELLER];
    assert_eq!(noted.character.as_deref(), Some("scarecrow"));
    assert_eq!(noted.notes.len(), 1);
    assert_eq!(table.see(bo), others);
    let Some(View::Storyteller(board)) = table.see(TELLER) else {
        panic!("no board")
    };
    assert!(board.held.is_empty());

    // Notes go only on seats and storytellers.
    let wren = table.join(3, "Wren");
    assert_eq!(
        table.rejected_as(
            ada,
            Command::AddNote {
                seat: wren,
                says: custom("watching"),
                duplicates: true,
            }
        ),
        Rejection::NoSuchSeat
    );
}
