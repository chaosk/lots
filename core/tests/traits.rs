//! What traits come to in a game: in play, having an ability, and the character type a seat
//! counts as (007, FR-070, FR-110).

mod support;

use lots_core::command::{Command, Rejection};
use lots_core::content::{Time, Trait};
use support::{Table, custom, label};

fn add(table: &mut Table, seat: &str, says: lots_core::command::Says) {
    let seat = table.id(seat);
    table.tell(Command::AddReminder {
        seat,
        says,
        cause: false,
        duplicates: false,
    });
}

fn turn_last(table: &mut Table, seat: &str) {
    let found = table.seat(seat);
    let reminder = found.reminders.last().unwrap().id;
    table.tell(Command::TurnReminder {
        reminder,
        turned: true,
    });
}

#[test]
fn in_play_means_dealt_a_mutator_or_held() {
    let mut table = Table::by_day(5).traits();
    assert!(!table.session.game.in_play("echo"));
    table.set_character("P1", "echo");
    table.tell(Command::AddMutator {
        character: "rain".into(),
    });
    let game = &table.session.game;
    assert!(game.in_play("echo") && game.in_play("rain"));
    assert!(!game.in_play("hush"));
    let with = game.in_play_with(&table.content, |one| {
        matches!(one, Trait::FinalVotesBack { .. })
    });
    assert_eq!(
        with.map(|one| one.id.as_str()).collect::<Vec<_>>(),
        ["rain"]
    );
}

#[test]
fn times_follow_the_phase() {
    let table = Table::dealt(5);
    assert_eq!(table.session.game.time(), Time::Pregame);
    let table = Table::by_day(5);
    assert_eq!(table.session.game.time(), Time::Day);
    assert!(Time::Any.allows(Time::Night) && Time::Day.allows(Time::Day));
    assert!(!Time::Day.allows(Time::Night) && !Time::Never.allows(Time::Day));
}

#[test]
fn a_no_ability_token_takes_the_ability_away_while_face_up() {
    let mut table = Table::by_day(5).traits();
    let content = table.content.clone();
    assert!(table.seat("P1").has_ability(&content));
    // From any character, even one that isn't in play.
    add(&mut table, "P1", label("blight", "Weakened"));
    assert!(!table.seat("P1").has_ability(&content));
    turn_last(&mut table, "P1");
    assert!(table.seat("P1").has_ability(&content));
    // A token of the storyteller's own words with that text counts too.
    add(&mut table, "P2", custom("Weakened"));
    assert!(!table.seat("P2").has_ability(&content));
}

#[test]
fn without_a_list_nothing_takes_an_ability_away() {
    let mut table = Table::by_day(5);
    add(&mut table, "P1", custom("Weakened"));
    assert!(table.seat("P1").has_ability(&table.content));
}

#[test]
fn a_replace_type_token_changes_the_character_type_a_seat_counts_as() {
    let mut table = Table::by_day(5).traits();
    let content = table.content.clone();
    table.set_character("P1", "crow-a");
    assert_eq!(
        table.seat("P1").counted_type(&content).as_deref(),
        Some("crow")
    );
    add(&mut table, "P1", label("mask", "Wears the mask"));
    assert_eq!(
        table.seat("P1").counted_type(&content).as_deref(),
        Some("picker")
    );
    turn_last(&mut table, "P1");
    assert_eq!(
        table.seat("P1").counted_type(&content).as_deref(),
        Some("crow")
    );
}

#[test]
fn a_mutator_gives_every_dead_player_their_final_vote_back_at_its_time() {
    let mut table = Table::by_day(5).traits();
    let back = |character: &str| Command::GiveFinalVotesBack {
        character: character.into(),
    };
    assert_eq!(table.rejected(back("nobody")), Rejection::NoSuchCharacter);
    assert_eq!(table.rejected(back("echo")), Rejection::NoSuchTrait);
    assert_eq!(table.rejected(back("rain")), Rejection::NotInPlay);
    table.tell(Command::AddMutator {
        character: "rain".into(),
    });
    for name in ["P1", "P2"] {
        table.mark(name);
        let seat = table.id(name);
        table.tell(Command::SetFinalVote { seat, spent: true });
    }
    table.tell(back("rain"));
    for name in ["P1", "P2"] {
        let seat = table.seat(name);
        assert!(seat.dead && !seat.final_vote_spent, "{name}");
    }
    assert!(!table.seat("P3").dead);
    // Its time is the day.
    table.tell(Command::Advance);
    assert_eq!(table.rejected(back("rain")), Rejection::NotNow);
}
