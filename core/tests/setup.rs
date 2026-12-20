//! Seating players and dealing characters (User Story 2).

mod support;

use std::collections::BTreeSet;

use lots_core::command::{Command, Refusal, Rejection, Warning};
use lots_core::content::Side;
use lots_core::game::{Before, Phase};
use support::{TELLER, Table, custom};
use uuid::Uuid;

fn add(name: &str) -> Command {
    Command::AddSeat {
        name: name.into(),
        to: None,
    }
}

#[test]
fn seats_are_added_renamed_and_removed() {
    let mut table = Table::seated(3);
    table.tell(Command::AddSeat {
        name: "  Żaneta ".into(),
        to: Some(1),
    });
    assert_eq!(table.names(), ["P1", "Żaneta", "P2", "P3"]);
    let seat = table.id("P2");
    table.tell(Command::RenameSeat {
        seat,
        name: "Bo".into(),
    });
    let seat = table.id("P1");
    table.tell(Command::RemoveSeat { seat });
    assert_eq!(table.names(), ["Żaneta", "Bo", "P3"]);
    for name in ["", "   ", "a\u{7}", &"x".repeat(41)] {
        assert_eq!(table.rejected(add(name)), Rejection::BadName);
    }
}

#[test]
fn a_number_belongs_to_a_place() {
    let mut table = Table::seated(1);
    for _ in 0..3 {
        table.tell(Command::AddEmptySeat);
    }
    assert_eq!(table.names(), ["P1", "Seat 2", "Seat 3", "Seat 4"]);
    let seat = table.id("Seat 3");
    table.tell(Command::RemoveSeat { seat });
    // The others close the gap.
    assert_eq!(table.names(), ["P1", "Seat 2", "Seat 3"]);
    table.tell(Command::AddEmptySeat);
    assert_eq!(table.names(), ["P1", "Seat 2", "Seat 3", "Seat 4"]);
    // What is in a seat moves, and the numbers stay.
    let (first, last) = (table.id("P1"), table.id("Seat 4"));
    table.tell(Command::MoveSeat { seat: first, to: 2 });
    assert_eq!(table.names(), ["Seat 1", "Seat 2", "P1", "Seat 4"]);
    table.tell(Command::SwapSeats {
        seats: [first, last],
    });
    assert_eq!(table.names(), ["Seat 1", "Seat 2", "Seat 3", "P1"]);
    assert_eq!(table.id("Seat 3"), last);
    // Someone took the second seat, and then it goes.
    let mut table = Table::seated(0);
    for _ in 0..4 {
        table.tell(Command::AddEmptySeat);
    }
    let seat = table.id("Seat 2");
    table.tell(Command::RenameSeat {
        seat,
        name: "Ada".into(),
    });
    table.tell(Command::RemoveSeat { seat });
    assert_eq!(table.names(), ["Seat 1", "Seat 2", "Seat 3"]);
    let mut table = Table::seated(3);
    table.tell(Command::AddEmptySeat);
    let seat = table.id("P1");
    table.tell(Command::RemoveSeat { seat });
    assert_eq!(table.names(), ["P2", "P3", "Seat 3"]);
    let mut full = Table::seated(20);
    assert_eq!(full.rejected(Command::AddEmptySeat), Rejection::CircleFull);
}

#[test]
fn twenty_seats_is_the_most() {
    let mut table = Table::seated(20);
    assert_eq!(table.rejected(add("One more")), Rejection::CircleFull);
}

#[test]
fn seats_move_and_swap() {
    let mut table = Table::seated(5);
    let (one, four) = (table.id("P1"), table.id("P4"));
    table.tell(Command::SwapSeats { seats: [one, four] });
    assert_eq!(table.names(), ["P4", "P2", "P3", "P1", "P5"]);
    table.tell(Command::MoveSeat { seat: four, to: 2 });
    assert_eq!(table.names(), ["P2", "P3", "P4", "P1", "P5"]);
    // Past the end means the end.
    table.tell(Command::MoveSeat { seat: four, to: 99 });
    assert_eq!(table.names(), ["P2", "P3", "P1", "P5", "P4"]);
}

#[test]
fn everything_attached_moves_with_a_seat() {
    let mut table = Table::by_day(8);
    let seat = table.id("P3");
    table.tell(Command::AddReminder {
        seat,
        says: custom("Suspicious"),
        cause: false,
        duplicates: false,
    });
    table.tell(Command::MarkDeath { seat });
    table.tell(Command::SetFinalVote { seat, spent: true });
    table.tell(Command::SetAlignment {
        seat,
        alignment: Some(Side::Evil),
    });
    let before = sorted(&table);
    let other = table.id("P7");
    table.tell(Command::SwapSeats {
        seats: [seat, other],
    });
    assert_eq!(sorted(&table), before);
    table.tell(Command::MoveSeat { seat, to: 0 });
    assert_eq!(sorted(&table), before);
    table.insist(Command::ShuffleSeats);
    assert_eq!(sorted(&table), before);
}

fn sorted(table: &Table) -> Vec<String> {
    let mut seats: Vec<_> = table
        .board()
        .seats
        .iter()
        .map(|seat| format!("{seat:?}"))
        .collect();
    seats.sort();
    seats
}

#[test]
fn shuffling_asks_only_after_setup() {
    let mut orders = BTreeSet::new();
    for luck in 0..20 {
        let mut table = Table::with_luck(luck);
        for name in ["A", "B", "C"] {
            table.tell(add(name));
        }
        table.tell(Command::ShuffleSeats);
        orders.insert(table.names());
    }
    assert!(orders.len() > 3, "{orders:?}");
    let mut table = Table::by_day(5);
    assert_eq!(table.insist(Command::ShuffleSeats), [Warning::ShufflesGame]);
}

#[test]
fn shuffling_leaves_numbered_seats_where_they_are() {
    let mut orders = BTreeSet::new();
    for luck in 0..20 {
        let mut table = Table::with_luck(luck);
        for name in ["A", "", "B", "C", "", "D"] {
            table.tell(if name.is_empty() {
                Command::AddEmptySeat
            } else {
                add(name)
            });
        }
        table.tell(Command::ShuffleSeats);
        let names = table.names();
        assert_eq!((&*names[1], &*names[4]), ("Seat 2", "Seat 5"));
        orders.insert(names);
    }
    assert!(orders.len() > 3, "{orders:?}");
}

#[test]
fn clearing_seats_needs_confirmation() {
    let mut table = Table::dealt(6);
    assert_eq!(table.insist(Command::ClearSeats), [Warning::ClearsSeats]);
    assert!(table.board().seats.is_empty());
}

#[test]
fn the_pack_hints_at_numbers_for_this_many_players() {
    let table = Table::seated(8);
    let board = table.board();
    assert_eq!(board.players, 8);
    assert_eq!(board.size.as_deref(), Some("Large orchard"));
    assert_eq!(board.usual.unwrap()["crow"], 2);
    let board = Table::seated(12).board();
    assert_eq!(
        (board.size, board.usual, board.bluffs_wanted),
        (None, None, 0)
    );
}

#[test]
fn any_mix_of_characters_can_be_dealt() {
    let mut table = Table::seated(5);
    table.choose(2, 3);
    table.tell(Command::Deal);
    assert!(
        table
            .board()
            .seats
            .iter()
            .all(|seat| seat.character.is_some())
    );
}

#[test]
fn dealing_needs_as_many_characters_as_players() {
    let mut table = Table::seated(8);
    table.add_traveller("Guest");
    table.choose(5, 2);
    let rejection = table.rejected(Command::Deal);
    assert_eq!(
        rejection,
        Rejection::CharactersDontMatch {
            characters: 7,
            seats: 8
        }
    );
    assert_eq!(
        rejection.to_string(),
        "7 characters for 8 players. Choose 1 more to assign them."
    );
    table.choose(7, 2);
    let rejection = table.rejected(Command::Deal);
    assert_eq!(
        rejection.to_string(),
        "9 characters for 8 players. Take away 1 to assign them."
    );
}

#[test]
fn everyone_is_dealt_one_chosen_character() {
    let mut first_characters = BTreeSet::new();
    for luck in 0..30 {
        let mut table = Table::with_luck(luck);
        for number in 1..=8 {
            table.tell(add(&format!("P{number}")));
        }
        table.add_traveller("Guest");
        table.choose(6, 2);
        table.tell(Command::Deal);
        let board = table.board();
        let mut dealt: Vec<_> = board.seats[..8]
            .iter()
            .map(|seat| seat.character.clone().unwrap())
            .collect();
        first_characters.insert(dealt[0].clone());
        dealt.sort();
        let mut chosen = board.chosen.clone();
        chosen.sort();
        assert_eq!(dealt, chosen);
        for seat in &board.seats[..8] {
            assert_eq!(seat.dealt, seat.character);
            assert_eq!(
                seat.alignment,
                table.content.side_of(seat.character.as_ref().unwrap())
            );
        }
        assert_eq!(board.seats[8].character.as_deref(), Some("pedlar"));
    }
    assert!(
        first_characters.len() >= 6,
        "not random: {first_characters:?}"
    );
}

#[test]
fn dealing_again_replaces_the_deal() {
    let mut table = Table::dealt(8);
    let before = table.board();
    table.tell(Command::Deal);
    let after = table.board();
    assert_ne!(before.seats, after.seats);
    assert!(after.seats.iter().all(|seat| seat.dealt == seat.character));
    // Once the game is under way, dealing again starts the next one.
    table.tell(Command::Advance);
    assert_eq!(table.insist(Command::Deal), [Warning::NewGame]);
    assert_eq!(table.board().phase, Phase::Setup);
    assert!(
        table
            .board()
            .seats
            .iter()
            .all(|seat| seat.character.is_some())
    );
}

#[test]
fn characters_are_random_unless_a_mutator_says_otherwise() {
    let mut table = Table::seated(5);
    table.choose(4, 1);
    let seat = table.id("P2");
    let assign = |seat, character: &str| Command::AssignCharacter {
        seat,
        character: Some(character.into()),
    };
    assert_eq!(
        table.rejected(assign(seat, "crow-a")),
        Rejection::RandomOnly
    );
    // Nor can a character be slipped in before the deal.
    assert_eq!(
        table.rejected(Command::SetCharacter {
            seat,
            character: Some("crow-a".into())
        }),
        Rejection::NotDealt
    );
    table.tell(Command::AddMutator {
        character: "drought".into(),
    });
    assert!(!table.board().may_assign);
    assert_eq!(
        table.rejected(assign(seat, "crow-a")),
        Rejection::RandomOnly
    );
    table.tell(Command::AddMutator {
        character: "harvest".into(),
    });
    assert!(table.board().may_assign);
    table.tell(assign(seat, "crow-a"));
    assert_eq!(table.rejected(assign(seat, "crow-b")), Rejection::NotChosen);
}

#[test]
fn assigned_seats_keep_their_characters_and_the_rest_are_random() {
    let mut others = BTreeSet::new();
    let mut table = Table::seated(6);
    table.choose(5, 1);
    table.tell(Command::AddMutator {
        character: "harvest".into(),
    });
    let (two, five) = (table.id("P2"), table.id("P5"));
    table.tell(Command::AssignCharacter {
        seat: two,
        character: Some("crow-a".into()),
    });
    table.tell(Command::AssignCharacter {
        seat: five,
        character: Some("picker-c".into()),
    });
    for _ in 0..10 {
        table.tell(Command::Deal);
        assert_eq!(table.seat("P2").character.as_deref(), Some("crow-a"));
        assert_eq!(table.seat("P5").character.as_deref(), Some("picker-c"));
        others.insert(table.seat("P1").character);
    }
    assert!(others.len() > 1);
    // Giving the only one to someone else takes it from the first.
    table.tell(Command::AssignCharacter {
        seat: five,
        character: Some("crow-a".into()),
    });
    assert_eq!(table.board().assigned.len(), 1);
    // Picks stay, whatever is chosen.
    table.choose(6, 0);
    assert_eq!(table.board().assigned.len(), 1);
    table.tell(Command::AssignCharacter {
        seat: two,
        character: Some("picker-a".into()),
    });
    table.tell(Command::RemoveMutator {
        character: "harvest".into(),
    });
    assert!(table.board().assigned.is_empty());
}

fn characters(characters: &[&str]) -> Command {
    Command::ChooseCharacters {
        characters: characters
            .iter()
            .map(|character| character.to_string())
            .collect(),
    }
}

#[test]
fn a_character_is_chosen_once_unless_something_allows_more() {
    let mut table = Table::seated(5);
    let twice = characters(&["picker-a", "picker-a"]);
    assert_eq!(table.rejected(twice.clone()), Rejection::OnlyOnce);
    // A mutator in play, for the sides it names.
    table.tell(Command::AddMutator {
        character: "swarm".into(),
    });
    table.tell(twice.clone());
    table.tell(characters(&["crow-a", "crow-a", "crow-a"]));
    table.tell(Command::RemoveMutator {
        character: "swarm".into(),
    });
    assert_eq!(table.rejected(twice), Rejection::OnlyOnce);
    // Or a character that is chosen with them. This one is only for good characters.
    table.tell(characters(&["picker-a", "picker-a", "orchardist"]));
    assert_eq!(
        table.rejected(characters(&["crow-a", "crow-a", "orchardist"])),
        Rejection::OnlyOnce
    );
}

#[test]
fn repeats_that_lost_their_reason_are_asked_about_at_the_deal() {
    let mut table = Table::seated(5);
    table.tell(characters(&[
        "picker-a",
        "picker-a",
        "picker-a",
        "orchardist",
        "crow-a",
    ]));
    // What was chosen stays, and can only become less.
    table.tell(characters(&[
        "picker-a", "picker-a", "picker-a", "crow-a", "crow-b",
    ]));
    assert_eq!(
        table.rejected(characters(&[
            "picker-a", "picker-a", "picker-a", "picker-a"
        ])),
        Rejection::OnlyOnce
    );
    let character = "picker-a".to_string();
    assert_eq!(
        table.insist(Command::Deal),
        [Warning::DuplicateCharacter { character }]
    );
    table.tell(characters(&[
        "picker-a",
        "picker-a",
        "bee",
        "bee",
        "orchardist",
    ]));
    table.tell(Command::Deal);
}

#[test]
fn only_characters_that_players_can_be_dealt_are_chosen() {
    let mut table = Table::seated(5);
    assert_eq!(
        table.rejected(characters(&["nobody"])),
        Rejection::NoSuchCharacter
    );
    for character in ["pedlar", "harvest"] {
        assert_eq!(
            table.rejected(characters(&[character])),
            Rejection::WrongKindOfCharacter,
            "{character}"
        );
    }
}

#[test]
fn some_characters_are_never_dealt_and_some_fit_several_players() {
    let mut table = Table::seated(5);
    let characters = |characters: &[&str]| Command::ChooseCharacters {
        characters: characters.iter().map(|r| r.to_string()).collect(),
    };
    assert_eq!(
        table.rejected(characters(&["picker-a", "scarecrow"])),
        Rejection::NeverDealt
    );
    // Without a word about repeating it.
    table.tell(characters(&["bee", "bee", "bee", "picker-a", "crow-a"]));
    table.tell(Command::Deal);
    // The storyteller gives it to someone by hand, once the game has started.
    let seat = table.id("P2");
    table.tell(Command::Advance);
    table.tell(Command::SetCharacter {
        seat,
        character: Some("scarecrow".into()),
    });
    assert_eq!(table.seat("P2").character.as_deref(), Some("scarecrow"));
}

#[test]
fn bluffs_follow_the_games_size() {
    let bluffs = |characters: &[&str]| Command::SetBluffs {
        characters: characters.iter().map(|r| r.to_string()).collect(),
    };
    let mut table = Table::dealt(8);
    assert_eq!(table.board().bluffs_wanted, 2);
    // The first six pickers are in play.
    table.tell(bluffs(&["picker-g", "picker-h"]));
    assert_eq!(table.board().bluffs, ["picker-g", "picker-h"]);
    assert_eq!(
        table.rejected(bluffs(&["picker-g", "picker-h", "picker-i"])),
        Rejection::TooManyBluffs { most: 2 }
    );
    let warned = table.insist(bluffs(&["picker-a", "picker-g"]));
    assert_eq!(
        warned,
        [Warning::BluffInPlay {
            character: "picker-a".into()
        }]
    );
    let warned = table.insist(bluffs(&["crow-c"]));
    assert_eq!(
        warned,
        [Warning::BluffInPlay {
            character: "crow-c".into()
        }]
    );
    let mut small = Table::dealt(5);
    assert_eq!(small.board().bluffs_wanted, 0);
    assert_eq!(
        small.rejected(bluffs(&["picker-g"])),
        Rejection::TooManyBluffs { most: 0 }
    );
    // A mutator can give them anyway, as many as the largest size has.
    small.tell(Command::AddMutator {
        character: "gale".into(),
    });
    assert_eq!(small.board().bluffs_wanted, 2);
    small.tell(bluffs(&["picker-g", "picker-h"]));
    assert_eq!(small.board().bluffs, ["picker-g", "picker-h"]);
    // Without it, there is no place for them, and they go.
    small.tell(Command::RemoveMutator {
        character: "gale".into(),
    });
    assert!(small.board().bluffs.is_empty());

    // So can a character someone has, which only the storytellers know of.
    let mut small = Table::dealt(5);
    let ada = small.join_at(1, "P1");
    small.set_character("P2", "scarecrow");
    assert_eq!(small.board().bluffs_wanted, 2);
    assert_eq!(small.public(ada).bluffs_wanted, 0);
    small.tell(bluffs(&["picker-g", "picker-h"]));
}

#[test]
fn characters_change_after_assigning_and_players_keep_what_they_were_shown() {
    let mut table = Table::dealt(5);
    let before = table.seat("P1");
    let give = |character: Option<&str>| Command::SetCharacter {
        seat: before.id,
        character: character.map(str::to_string),
    };
    // Before the first night too.
    table.tell(give(Some("picker-j")));
    let after = table.seat("P1");
    assert_eq!(after.character.as_deref(), Some("picker-j"));
    assert_eq!(after.dealt, before.dealt);
    table.tell(Command::Advance);
    table.tell(give(Some("picker-a")));
    assert_eq!(table.seat("P1").dealt, before.dealt);
}

#[test]
fn a_game_starts_only_once_everyone_has_a_character() {
    let mut table = Table::seated(5);
    assert_eq!(table.board().before, Before::Day);
    // Between games it can be night and day again, which starts nothing.
    for before in [Before::Night, Before::Day, Before::Night] {
        table.tell(Command::Advance);
        let board = table.board();
        assert_eq!((board.phase, board.before), (Phase::Setup, before));
    }
    assert!(!table.session.game.has_begun());
    table.choose(4, 1);
    assert_eq!(table.board().before, Before::Night);
    table.tell(Command::Deal);
    assert_eq!(table.board().before, Before::Prepared);
    // Someone who comes now has none yet.
    table.tell(Command::AddEmptySeat);
    assert_eq!(
        table.rejected(Command::Advance),
        Rejection::SeatsWithoutCharacters { seats: 1 }
    );
    let late = table.board().seats[5].id;
    table.tell(Command::RemoveSeat { seat: late });
    table.tell(Command::Advance);
    assert_eq!(table.board().phase, Phase::Night { number: 1 });
}

#[test]
fn the_first_character_of_someone_who_joins_late_counts_as_dealt() {
    let mut table = Table::by_day(5);
    table.tell(Command::AddSeat {
        name: "P6".into(),
        to: None,
    });
    table.set_character("P6", "picker-j");
    table.set_character("P6", "crow-b");
    let seat = table.seat("P6");
    assert_eq!(
        (seat.dealt.as_deref(), seat.character.as_deref()),
        (Some("picker-j"), Some("crow-b"))
    );
}

#[test]
fn only_people_in_the_game_can_do_or_see_anything() {
    let mut table = Table::dealt(5);
    let stranger = Uuid::from_u128(2);
    assert!(table.see(stranger).is_none());
    assert_eq!(
        table.ask(stranger, &Command::Deal, &[]),
        Err(Refusal::Rejected(Rejection::NotAllowed))
    );
    assert!(table.ask(TELLER, &Command::Deal, &[]).is_ok());
}

#[test]
fn a_new_character_brings_its_usual_side() {
    let mut table = Table::by_day(8);
    let seat = table.id("P3");
    let evil = Some(Side::Evil);
    table.set_character("P3", "crow-a");
    let usual = table.seat("P3").alignment;
    assert!(usual.is_some());
    let other = if usual == evil {
        Side::Good
    } else {
        Side::Evil
    };
    table.tell(Command::SetAlignment {
        seat,
        alignment: Some(other),
    });
    assert_eq!(table.seat("P3").alignment, Some(other));
    table.set_character("P3", "crow-a");
    assert_eq!(table.seat("P3").alignment, usual);
}

#[test]
fn with_chosen_assignments_characters_set_by_hand_stay_and_the_rest_are_random() {
    let mut table = Table::seated(5);
    table.tell(Command::AddMutator {
        character: "harvest".into(),
    });
    table.choose(4, 1);
    table.set_character("P1", "crow-a");
    table.tell(Command::Deal);
    assert_eq!(table.seat("P1").character.as_deref(), Some("crow-a"));
    let others = ["P2", "P3", "P4", "P5"].map(|name| table.seat(name).character.unwrap());
    assert!(others.iter().all(|one| one.starts_with("picker-")));
    // Changed after assigning, it stays when assigning again, and the rest change.
    table.set_character("P2", "picker-j");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..12 {
        table.tell(Command::Deal);
        assert_eq!(table.seat("P1").character.as_deref(), Some("crow-a"));
        assert_eq!(table.seat("P2").character.as_deref(), Some("picker-j"));
        seen.insert(table.seat("P3").character.unwrap());
    }
    assert!(seen.len() > 1);
    // Taken off by hand, it is random again.
    let seat = table.id("P2");
    table.tell(Command::SetCharacter {
        seat,
        character: None,
    });
    assert!(!table.board().assigned.contains_key(&seat));
}
