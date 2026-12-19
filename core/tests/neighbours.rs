//! Whom a player can text: the players beside them (feature 006, FR-001, FR-002).

mod support;

use lots_core::command::Command;
use support::{TELLER, Table};
use uuid::Uuid;

fn beside(table: &Table, who: Uuid) -> Vec<Uuid> {
    let mut neighbours = table.session.neighbours(who);
    neighbours.sort();
    neighbours
}

fn sorted<const N: usize>(mut people: [Uuid; N]) -> Vec<Uuid> {
    people.sort();
    people.to_vec()
}

#[test]
fn players_are_beside_the_nearest_players_on_each_side() {
    let mut table = Table::seated(5);
    let people: Vec<_> = (1..=5)
        .map(|number| table.join_at(number, &format!("P{number}")))
        .collect();
    assert_eq!(beside(&table, people[2]), sorted([people[1], people[3]]));
    // The circle has no ends.
    assert_eq!(beside(&table, people[0]), sorted([people[4], people[1]]));
    assert_eq!(beside(&table, people[4]), sorted([people[3], people[0]]));
}

#[test]
fn empty_seats_are_skipped() {
    let mut table = Table::seated(6);
    let one = table.join_at(1, "P1");
    let three = table.join_at(3, "P3");
    let four = table.join_at(4, "P4");
    let six = table.join_at(6, "P6");
    assert_eq!(beside(&table, three), sorted([one, four]));
    assert_eq!(beside(&table, one), sorted([six, three]));
    table.tell_as(four, Command::LeaveSeat);
    assert_eq!(beside(&table, three), sorted([one, six]));
}

#[test]
fn dead_players_are_still_beside() {
    let mut table = Table::by_day(5);
    let people: Vec<_> = (1..=5)
        .map(|number| table.join_at(number, &format!("P{number}")))
        .collect();
    table.mark("P2");
    assert_eq!(beside(&table, people[2]), sorted([people[1], people[3]]));
}

#[test]
fn small_circles() {
    let mut table = Table::seated(5);
    let one = table.join_at(1, "P1");
    assert!(beside(&table, one).is_empty());
    let four = table.join_at(4, "P4");
    // Beside on both sides, and listed once.
    assert_eq!(beside(&table, one), [four]);
    assert_eq!(beside(&table, four), [one]);
}

#[test]
fn only_players_have_neighbours() {
    let mut table = Table::seated(3);
    table.join_at(1, "P1");
    table.join_at(2, "P2");
    let watcher = table.join(9, "Wren");
    assert!(beside(&table, TELLER).is_empty());
    assert!(beside(&table, watcher).is_empty());
}

#[test]
fn neighbours_follow_the_seats() {
    let mut table = Table::seated(5);
    let people: Vec<_> = (1..=5)
        .map(|number| table.join_at(number, &format!("P{number}")))
        .collect();
    table.tell(Command::SwapSeats {
        seats: [table.id("P2"), table.id("P5")],
    });
    // P2's place now has the fifth person, and the second sits between P4 and P1.
    assert_eq!(beside(&table, people[2]), sorted([people[4], people[3]]));
    assert_eq!(beside(&table, people[1]), sorted([people[3], people[0]]));
}

#[test]
fn players_know_which_fellows_are_beside() {
    let mut table = Table::seated(5);
    let people: Vec<_> = (1..=5)
        .map(|number| table.join_at(number, &format!("P{number}")))
        .collect();
    let fellows = table.player(people[2]).fellows;
    assert_eq!(fellows.len(), 4);
    let beside = fellows
        .iter()
        .filter(|one| one.beside)
        .map(|one| one.person);
    let beside: Vec<_> = beside.collect();
    assert_eq!(beside, [people[1], people[3]]);
}
