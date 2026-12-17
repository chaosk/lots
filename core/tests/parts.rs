//! Who may do what (FR-003, FR-004, FR-031 to FR-033, FR-038, FR-043 to FR-046).

mod support;

use lots_core::command::{Command, Refusal, Rejection, Says, Warning};
use lots_core::content::Side;
use lots_core::part::Part;
use lots_core::session::Access;
use lots_core::view::View;
use support::{TELLER, Table, step};
use uuid::Uuid;

const NOBODY: Uuid = Uuid::from_u128(999);

/// Who the specification lets do this. There is no catch-all on purpose, so a
/// new command doesn't compile until someone decides.
fn allowed(command: &Command) -> (bool, bool, bool) {
    use Command::*;
    let (storyteller, player, spectator) = (
        (true, false, false),
        (false, true, false),
        (false, false, true),
    );
    match command {
        AddSeat { .. }
        | AddEmptySeat
        | RemoveSeat { .. }
        | RenameSeat { .. }
        | MoveSeat { .. }
        | SwapSeats { .. }
        | ShuffleSeats
        | ClearSeats
        | ChooseCharacters { .. }
        | AddMutator { .. }
        | RemoveMutator { .. }
        | AssignCharacter { .. }
        | Deal
        | SetBluffs { .. }
        | SetCharacter { .. }
        | SetAlignment { .. }
        | SetFinalVote { .. }
        | MarkDeath { .. }
        | MarkReturn { .. }
        | Unmark { .. }
        | Announce { .. }
        | AddMarker { .. }
        | MoveMarker { .. }
        | RemoveMarker { .. }
        | Advance
        | GoBack
        | TickStep { .. }
        | Nominate { .. }
        | SetVoter { .. }
        | CloseVote { .. }
        | CancelVote { .. }
        | StartPointer { .. }
        | PausePointer { .. }
        | ResumePointer { .. }
        | StartTimer { .. }
        | PauseTimer
        | ResumeTimer
        | ExtendTimer { .. }
        | StopTimer
        | StartReveal { .. }
        | RevealSeat { .. }
        | RevealWinner
        | CancelReveal
        | FinishReveal
        | SendCharacters
        | FreeSeat { .. }
        | RemovePerson { .. }
        | LetBackIn { .. }
        | Invite { .. }
        | TakeBackInvitation { .. }
        | StepDown
        | AnswerBoardRequest { .. }
        | WithdrawBoard { .. }
        | StartAnotherGame => storyteller,
        LeaveSeat
        | RaiseHand { .. }
        | SetOwnCharacter { .. }
        | SetOwnAlignment { .. }
        | SetOwnBluffs { .. }
        | Suspect { .. }
        | AddNote { .. }
        | RemoveNote { .. } => player,
        Sit { .. } | AskForBoard | StopAskingForBoard => spectator,
        AnswerInvitation { .. } => (false, true, true),
    }
}

fn every_command(id: Uuid) -> Vec<Command> {
    use Command::*;
    let some = || Some("picker-a".to_string());
    let says = || Says::Custom { text: "Hm".into() };
    vec![
        AddSeat {
            name: "Ada".into(),
            to: None,
        },
        AddEmptySeat,
        RemoveSeat { seat: id },
        RenameSeat {
            seat: id,
            name: "Ada".into(),
        },
        MoveSeat { seat: id, to: 0 },
        SwapSeats { seats: [id, id] },
        ShuffleSeats,
        ClearSeats,
        ChooseCharacters {
            characters: Vec::new(),
        },
        AddMutator {
            character: "drought".into(),
        },
        RemoveMutator {
            character: "drought".into(),
        },
        AssignCharacter {
            seat: id,
            character: some(),
        },
        Deal,
        SetBluffs {
            characters: Vec::new(),
        },
        SetCharacter {
            seat: id,
            character: some(),
        },
        SetAlignment {
            seat: id,
            alignment: Some(Side::Evil),
        },
        SetFinalVote {
            seat: id,
            spent: true,
        },
        MarkDeath { seat: id },
        MarkReturn { seat: id },
        Unmark { seat: id },
        Announce { seat: id },
        AddMarker {
            seat: id,
            says: says(),
        },
        MoveMarker {
            marker: id,
            seat: id,
        },
        RemoveMarker { marker: id },
        Advance,
        GoBack,
        TickStep {
            step: step("dusk", None),
            done: true,
        },
        Nominate {
            nominator: id,
            nominee: id,
        },
        SetVoter {
            nomination: id,
            seat: id,
            voted: true,
        },
        CloseVote { nomination: id },
        CancelVote { nomination: id },
        StartPointer {
            nomination: id,
            per_seat_ms: 700,
            countdown: true,
        },
        PausePointer { nomination: id },
        ResumePointer { nomination: id },
        StartTimer { seconds: 60 },
        PauseTimer,
        ResumeTimer,
        ExtendTimer { seconds: 60 },
        StopTimer,
        StartReveal { winner: Side::Good },
        RevealSeat { seat: id },
        RevealWinner,
        CancelReveal,
        FinishReveal,
        SendCharacters,
        FreeSeat { seat: id },
        RemovePerson { person: id },
        LetBackIn { person: id },
        Invite { person: id },
        TakeBackInvitation { person: id },
        StepDown,
        AnswerBoardRequest {
            person: id,
            agree: true,
        },
        WithdrawBoard { person: id },
        StartAnotherGame,
        AnswerInvitation { accept: true },
        Sit { seat: id },
        AskForBoard,
        StopAskingForBoard,
        LeaveSeat,
        RaiseHand { raised: true },
        SetOwnCharacter { character: some() },
        SetOwnAlignment {
            alignment: Some(Side::Good),
        },
        SetOwnBluffs {
            characters: Vec::new(),
        },
        Suspect {
            seat: id,
            character: some(),
            alignment: None,
        },
        AddNote {
            seat: id,
            says: says(),
        },
        RemoveNote { note: id },
    ]
}

#[test]
fn everyone_can_do_what_their_part_allows_and_nothing_else() {
    let mut table = Table::by_day(8);
    let player = table.join_at(1, "P1");
    let spectator = table.join(2, "Wren");
    let before = table.session.clone();
    let seat = table.id("P1");
    let refused = Err(Refusal::Rejected(Rejection::NotAllowed));
    for command in every_command(seat) {
        let allowed = allowed(&command);
        let people = [
            (TELLER, allowed.0),
            (player, allowed.1),
            (spectator, allowed.2),
            (NOBODY, false),
        ];
        for (who, may) in people {
            let answer = table.ask(who, &command, &[]);
            assert_eq!(answer != refused, may, "{who} {command:?}: {answer:?}");
            assert_eq!(table.session, before);
        }
    }
}

#[test]
fn newcomers_watch() {
    let mut table = Table::seated(5);
    let wren = table.join(1, "Wren");
    assert_eq!(table.session.part_of(wren), Some(Part::Spectator));
    // Those already here can come back, and nothing about them changes.
    assert_eq!(table.session.enter(wren, 5), Some(table.session.clone()));
}

#[test]
fn someone_removed_stays_out_until_let_back_in() {
    let mut table = Table::seated(5);
    let player = table.join_at(1, "P1");
    table.tell(Command::RemovePerson { person: player });
    assert!(table.see(player).is_none());
    assert_eq!(table.session.sitter(table.id("P1")), None);
    assert!(table.session.enter(player, 0).is_none());
    let managing = table.board().managing.unwrap();
    assert_eq!(
        managing.removed.get(&player).map(String::as_str),
        Some("P1")
    );
    assert_eq!(
        table.rejected(Command::RemovePerson { person: player }),
        Rejection::NotHere
    );
    table.tell(Command::LetBackIn { person: player });
    assert_eq!(table.join(1, "P1"), player);
    assert_eq!(table.session.part_of(player), Some(Part::Spectator));
    assert_eq!(
        table.rejected(Command::RemovePerson { person: TELLER }),
        Rejection::NotYou
    );
}

#[test]
fn an_invitation_counts_only_once_it_is_accepted() {
    let mut table = Table::seated(5);
    let player = table.join_at(1, "P1");
    let answer = |accept| Command::AnswerInvitation { accept };
    assert_eq!(
        table.rejected_as(player, answer(true)),
        Rejection::NotInvited
    );
    table.tell(Command::Invite { person: player });
    assert!(table.player(player).invited);
    table.tell_as(player, answer(false));
    assert!(!table.player(player).invited);
    assert_eq!(
        table.rejected_as(player, answer(true)),
        Rejection::NotInvited
    );
    table.tell(Command::Invite { person: player });
    table.tell(Command::TakeBackInvitation { person: player });
    assert_eq!(
        table.rejected_as(player, answer(true)),
        Rejection::NotInvited
    );
    table.tell(Command::Invite { person: player });
    table.tell_as(player, answer(true));
    assert_eq!(table.session.part_of(player), Some(Part::Storyteller));
    assert_eq!(table.session.sitter(table.id("P1")), None);
    assert_eq!(
        table.rejected(Command::Invite { person: player }),
        Rejection::AlreadyStoryteller
    );
    // Both have the same board, and either can change it.
    table.tell_as(player, Command::AddEmptySeat);
    let Some(View::Storyteller(mut theirs)) = table.see(player) else {
        panic!()
    };
    let mut ours = table.board();
    let owners = [&mut theirs, &mut Box::new(ours.clone())]
        .map(|board| board.managing.take().unwrap().owner);
    assert_eq!(owners, [false, true]);
    ours.managing = None;
    assert_eq!(*theirs, ours);
}

#[test]
fn a_session_always_has_a_storyteller_and_an_owner() {
    let mut table = Table::seated(5);
    let wren = table.join(1, "Wren");
    let finch = table.join(2, "Finch");
    assert_eq!(
        table.rejected(Command::StepDown),
        Rejection::LastStoryteller
    );
    assert!(table.session.without(TELLER, 0).is_none());
    for person in [finch, wren] {
        table.now += 10;
        table.tell(Command::Invite { person });
        table.tell_as(person, Command::AnswerInvitation { accept: true });
    }
    table.tell(Command::StepDown);
    assert_eq!(table.session.part_of(TELLER), Some(Part::Spectator));
    assert!(matches!(table.see(TELLER), Some(View::Spectator(_))));
    // It passes to whoever has been one for longest.
    assert_eq!(table.session.owner, finch);
    let session = table.session.without(finch, 0).unwrap();
    assert_eq!((session.owner, session.part_of(finch)), (wren, None));
}

#[test]
fn a_spectator_sees_the_board_only_when_let_in() {
    let mut table = Table::dealt(8);
    let wren = table.join(1, "Wren");
    let finch = table.join(2, "Finch");
    let free = table.id("P1");
    let agree = |agree| Command::AnswerBoardRequest {
        person: wren,
        agree,
    };
    assert_eq!(table.rejected(agree(true)), Rejection::NotAsked);

    let quiet = table.see(finch);
    table.tell_as(wren, Command::AskForBoard);
    assert!(table.spectator(wren).asking);
    assert_eq!(table.see(finch), quiet, "only storytellers learn of it");
    let asked = table.board().managing.unwrap().people;
    assert!(
        asked
            .iter()
            .any(|one| one.id == wren && one.board == Some(Access::Asked))
    );
    table.tell(agree(false));
    assert!(!table.spectator(wren).asking);

    table.tell_as(wren, Command::AskForBoard);
    table.tell_as(wren, Command::StopAskingForBoard);
    assert_eq!(table.rejected(agree(true)), Rejection::NotAsked);

    table.tell_as(wren, Command::AskForBoard);
    table.tell(agree(true));
    let Some(View::Storyteller(theirs)) = table.see(wren) else {
        panic!("no board")
    };
    assert!(theirs.managing.is_none());
    let mut ours = table.board();
    ours.managing = None;
    assert_eq!(*theirs, ours);
    assert_eq!(table.see(finch), quiet);
    assert_eq!(
        table.rejected_as(wren, Command::Advance),
        Rejection::NotAllowed
    );
    assert_eq!(
        table.rejected_as(wren, Command::Sit { seat: free }),
        Rejection::HasSeenTheBoard
    );

    table.tell(Command::WithdrawBoard { person: wren });
    assert!(table.spectator(wren).has_seen_the_board);
    // Asking again, or leaving, makes nobody forget.
    table.tell_as(wren, Command::AskForBoard);
    assert_eq!(
        table.rejected_as(wren, Command::Sit { seat: free }),
        Rejection::HasSeenTheBoard
    );
    table.tell(Command::RemovePerson { person: wren });
    table.tell(Command::LetBackIn { person: wren });
    table.join(1, "Wren");
    assert_eq!(
        table.rejected_as(wren, Command::Sit { seat: free }),
        Rejection::HasSeenTheBoard
    );

    assert_eq!(
        table.insist(Command::StartAnotherGame),
        [Warning::ClearsGame]
    );
    table.tell_as(wren, Command::Sit { seat: free });
}

#[test]
fn players_are_beside_those_in_the_next_seats() {
    let mut table = Table::seated(5);
    let (one, two) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    let (three, five) = (table.join_at(3, "P3"), table.join_at(5, "P5"));
    let beside = |table: &Table, who| -> Vec<Uuid> {
        let beside = table.session.beside(who).into_iter();
        beside.map(|one| one.person).collect()
    };
    assert_eq!(beside(&table, one), [five, two]);
    // An empty seat isn't passed over.
    assert_eq!(beside(&table, three), [two]);
    assert_eq!(beside(&table, five), [one]);
    assert!(beside(&table, TELLER).is_empty());
    table.tell(Command::SwapSeats {
        seats: [table.id("P2"), table.id("P4")],
    });
    assert_eq!(beside(&table, one), [five]);
}

#[test]
fn two_players_are_beside_each_other_once() {
    let mut table = Table::seated(2);
    let (one, two) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    assert_eq!(table.session.beside(one).len(), 1);
    assert_eq!(table.session.beside(two)[0].person, one);
}
