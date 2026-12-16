//! Travellers, exiles, mutators and corrections (User Story 7).

mod support;

use lots_core::command::{Command, Rejection, Warning};
use lots_core::content::Side;
use lots_core::game::{VoteKind, VoteState};
use support::Table;
use uuid::Uuid;

fn give(seat: Uuid, character: Option<&str>) -> Command {
    Command::SetCharacter {
        seat,
        character: character.map(str::to_string),
    }
}

#[test]
fn a_traveller_character_makes_a_seat_a_travellers() {
    // Before the deal, when no other character can be given.
    let mut table = Table::seated(5);
    table.tell(Command::AddEmptySeat);
    let early = table.id("Seat 1");
    assert_eq!(table.board().players, 6);
    table.tell(give(early, Some("pedlar")));
    let seat = table.seat("Seat 1");
    assert!(seat.traveller);
    assert_eq!(
        (seat.character.as_deref(), seat.dealt, seat.alignment),
        (Some("pedlar"), None, None)
    );
    assert_eq!(table.board().players, 5, "travellers don't count");
    table.choose(4, 1);
    table.tell(Command::Deal);
    assert_eq!(table.seat("Seat 1").character.as_deref(), Some("pedlar"));

    // And during the game, without touching anyone else.
    table.tell(Command::Advance);
    let before = table.board().seats;
    table.tell(Command::AddSeat {
        name: "Late".into(),
        to: Some(2),
    });
    let late = table.id("Late");
    table.tell(give(late, Some("pedlar")));
    for side in [Some(Side::Good), Some(Side::Evil)] {
        table.tell(Command::SetAlignment {
            seat: late,
            alignment: side,
        });
        assert_eq!(table.seat("Late").alignment, side);
    }
    let mut after = table.board().seats;
    assert!(after.remove(2).traveller);
    assert_eq!(after, before);
    assert_eq!(table.board().players, 5);
}

#[test]
fn a_player_can_become_a_traveller_and_come_back() {
    let mut table = Table::by_day(5);
    let dealt = table.seat("P1").dealt;
    let one = table.id("P1");
    table.mark("P1");
    table.tell(give(one, Some("pedlar")));
    let seat = table.seat("P1");
    // Their old side would give their old character away.
    assert_eq!((seat.traveller, seat.alignment), (true, None));
    assert_eq!((seat.dead, &seat.dealt), (true, &dealt));

    table.tell(give(one, Some("crow-b")));
    let seat = table.seat("P1");
    assert_eq!((seat.traveller, seat.alignment), (false, Some(Side::Evil)));
    assert_eq!((seat.dead, &seat.dealt), (true, &dealt));

    // Without a character, it is an ordinary seat again.
    table.tell(give(one, Some("pedlar")));
    table.tell(give(one, None));
    let seat = table.seat("P1");
    assert_eq!(
        (seat.traveller, seat.character, seat.alignment),
        (false, None, None)
    );
}

#[test]
fn a_mistaken_traveller_goes_back_to_waiting_for_the_deal() {
    let mut table = Table::seated(5);
    table.choose(4, 1);
    table.tell(Command::AddMutator {
        character: "harvest".into(),
    });
    let one = table.id("P1");
    table.tell(Command::AssignCharacter {
        seat: one,
        character: Some("crow-a".into()),
    });
    let before = table.seat("P1");
    table.tell(give(one, Some("pedlar")));
    assert!(table.board().assigned.is_empty());
    assert_eq!(
        table.rejected(give(one, Some("crow-a"))),
        Rejection::NotDealt
    );
    table.tell(give(one, None));
    assert_eq!(table.seat("P1"), before);
    table.tell(Command::Deal);
    assert!(table.seat("P1").character.is_some());

    // Dealing again forgets what a traveller was dealt before.
    table.tell(give(one, Some("pedlar")));
    table.choose(3, 1);
    table.tell(Command::Deal);
    let seat = table.seat("P1");
    assert_eq!(
        (seat.character.as_deref(), seat.dealt),
        (Some("pedlar"), None)
    );
}

#[test]
fn nobody_changes_kind_during_a_vote() {
    let mut table = Table::by_day(5);
    let guest = table.add_traveller("Guest");
    let one = table.id("P1");
    table.nominate("P2", "P1");
    assert_eq!(
        table.rejected(give(one, Some("pedlar"))),
        Rejection::VoteOpen
    );
    assert_eq!(table.rejected(give(guest, None)), Rejection::VoteOpen);
    // Other corrections can still be made.
    table.tell(give(one, Some("picker-e")));
    table.tell(give(guest, Some("pedlar")));
}

#[test]
fn mutators_and_unknown_characters_fit_no_seat() {
    let mut table = Table::dealt(5);
    let one = table.id("P1");
    assert_eq!(
        table.rejected(give(one, Some("harvest"))),
        Rejection::WrongKindOfCharacter
    );
    assert_eq!(
        table.rejected(give(one, Some("nobody"))),
        Rejection::NoSuchCharacter
    );
}

#[test]
fn nominating_a_traveller_is_an_exile_vote() {
    let mut table = Table::by_day(8);
    table.add_traveller("Guest");
    table.mark("P8");
    let seat = table.id("P8");
    table.tell(Command::SetFinalVote { seat, spent: true });
    table.vote("P1", "P2", 5);

    // P1 has nominated already and P8 is dead and out of votes. Neither matters.
    let (one, guest) = (table.id("P1"), table.id("Guest"));
    table.tell(Command::Nominate {
        nominator: one,
        nominee: guest,
    });
    let vote = table.board().votes[1].clone();
    // Half of all nine, living or dead.
    assert_eq!((vote.kind, vote.required), (VoteKind::Exile, 5));
    for name in ["P1", "P2", "P3", "P8"] {
        table.voted(vote.id, name);
    }
    assert!(!table.board().votes[1].passes());
    table.voted(vote.id, "Guest");
    table.tell(Command::CloseVote {
        nomination: vote.id,
    });
    let board = table.board();
    assert_eq!(board.votes[1].state, VoteState::Closed);
    assert!(board.votes[1].passes());

    // Nor does it count when someone else is nominated later.
    table.tell(Command::Nominate {
        nominator: guest,
        nominee: one,
    });
    let last = table.board().votes[2].clone();
    assert_eq!(last.kind, VoteKind::Execution);
}

#[test]
fn an_exile_vote_spends_no_final_votes() {
    let mut table = Table::by_day(8);
    table.add_traveller("Guest");
    table.mark("P8");
    let vote = table.nominate("P8", "Guest");
    table.voted(vote, "P8");
    table.tell(Command::CloseVote { nomination: vote });
    assert!(!table.seat("P8").final_vote_spent);
}

#[test]
fn a_traveller_who_leaves_stays_in_the_history() {
    let mut table = Table::by_day(8);
    table.add_traveller("Guest");
    let guest = table.id("Guest");
    table.vote("P1", "Guest", 3);
    table.vote("Guest", "P2", 5);
    table.tell(Command::RemoveSeat { seat: guest });
    let board = table.board();
    assert_eq!(board.seats.len(), 8);
    assert_eq!(board.votes[0].nominee, guest);
    assert_eq!(board.gone[&guest], "Guest");
    // Nine were there for the exile, and eight count from now on.
    assert_eq!(board.votes[0].required, 5);
    table.nominate("P3", "P4");
    assert_eq!(table.board().votes[2].required, 4);
}

#[test]
fn mutators_belong_to_nobody() {
    let mut table = Table::by_day(5);
    for character in ["gale", "drought"] {
        table.tell(Command::AddMutator {
            character: character.into(),
        });
    }
    // Adding one twice changes nothing.
    table.tell(Command::AddMutator {
        character: "gale".into(),
    });
    let board = table.board();
    assert_eq!(board.mutators, ["gale", "drought"]);
    assert_eq!((board.players, board.seats.len()), (5, 5));
    table.tell(Command::RemoveMutator {
        character: "gale".into(),
    });
    assert_eq!(table.board().mutators, ["drought"]);
    assert_eq!(
        table.rejected(Command::AddMutator {
            character: "picker-a".into()
        }),
        Rejection::WrongKindOfCharacter
    );
}

#[test]
fn character_alignment_and_life_change_separately() {
    let mut table = Table::by_day(5);
    let before = table.seat("P1");
    let new = if before.character.as_deref() == Some("picker-e") {
        "picker-f"
    } else {
        "picker-e"
    };
    table.set_character("P1", new);
    let seat = table.seat("P1");
    assert_eq!(seat.character.as_deref(), Some(new));
    assert_eq!(
        (&seat.dealt, seat.alignment, seat.dead),
        (&before.dealt, before.alignment, false)
    );
    table.tell(Command::SetAlignment {
        seat: seat.id,
        alignment: Some(Side::Evil),
    });
    table.mark("P1");
    let seat = table.seat("P1");
    assert_eq!(
        (seat.character.as_deref(), seat.alignment, seat.dead),
        (Some(new), Some(Side::Evil), true)
    );
    assert_eq!(seat.dealt, before.dealt);
}

#[test]
fn a_spent_vote_warning_names_the_player() {
    let mut table = Table::by_day(8);
    table.mark("P8");
    let seat = table.id("P8");
    table.tell(Command::SetFinalVote { seat, spent: true });
    let nomination = table.nominate("P1", "P2");
    let warned = table.insist(Command::SetVoter {
        nomination,
        seat,
        voted: true,
    });
    assert_eq!(warned, [Warning::FinalVoteSpent { seat }]);
}
