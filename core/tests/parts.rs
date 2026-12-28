//! Who may do what (FR-003, FR-004, FR-031 to FR-033, FR-038, FR-043 to FR-046).

mod support;

use lots_core::command::{Command, Refusal, Rejection, Says, Warning};
use lots_core::content::Side;
use lots_core::messages::Block;
use lots_core::part::Part;
use lots_core::session::Access;
use lots_core::view::View;
use support::{TELLER, Table};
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
        | SendCharacters
        | Deal
        | SetBluffs { .. }
        | SetCharacter { .. }
        | SetAlignment { .. }
        | SetFinalVote { .. }
        | MarkDeath { .. }
        | MarkReturn { .. }
        | Unmark { .. }
        | Announce { .. }
        | AddReminder { .. }
        | TurnReminder { .. }
        | RewriteReminder { .. }
        | RemoveReminder { .. }
        | Advance
        | GoBack
        | Nominate { .. }
        | SetNeeded { .. }
        | SetSecret { .. }
        | StartPointing { .. }
        | GiveFinalVotesBack { .. }
        | FreezePointing
        | EndPointing
        | CloseVote { .. }
        | Mark { .. }
        | RemoveMark
        | StartPointer { .. }
        | PausePointer { .. }
        | ResumePointer { .. }
        | ResetPointer { .. }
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
        | FreeSeat { .. }
        | RemovePerson { .. }
        | LetBackIn { .. }
        | Invite { .. }
        | TakeBackInvitation { .. }
        | StepDown
        | AnswerBoardRequest { .. }
        | WithdrawBoard { .. }
        | StartAnotherGame
        | SendMessage { .. }
        | AskToChat { .. }
        | JoinNightChat { .. }
        | CallBack => storyteller,
        LeaveSeat
        | SetOwnCharacter { .. }
        | SetOwnAlignment { .. }
        | SetOwnBluffs { .. }
        | Suspect { .. }
        | AddNote { .. }
        | TurnNote { .. }
        | RewriteNote { .. }
        | RemoveNote { .. }
        | OpenMessage { .. }
        | ReplyToMessage { .. }
        | AskToJoin { .. }
        | AskForStoryteller
        | Point { .. } => player,
        Sit { .. } | AskForBoard | StopAskingForBoard => spectator,
        AnswerInvitation { .. } | BecomeStoryteller => (false, true, true),
        GoTo { .. } => (true, true, true),
        InviteToChat { .. }
        | AnswerRequest { .. }
        | WithdrawRequest { .. }
        | LeaveNightChat
        | RaiseHand { .. } => (true, true, false),
        Follow { .. } | StopFollowing => (true, false, true),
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
        SendCharacters,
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
        AddReminder {
            seat: id,
            says: says(),
            cause: false,
            duplicates: false,
        },
        TurnReminder {
            reminder: id,
            turned: true,
        },
        RewriteReminder {
            reminder: id,
            text: "Hm".into(),
        },
        RemoveReminder { reminder: id },
        Advance,
        GoBack,
        Nominate {
            nominator: id,
            nominee: id,
        },
        SetNeeded {
            nomination: id,
            votes: Some(3),
        },
        StartPointing {
            character: "picker-a".into(),
        },
        FreezePointing,
        EndPointing,
        GiveFinalVotesBack {
            character: "picker-a".into(),
        },
        Point { at: Some(id) },
        SetSecret {
            nomination: id,
            secret: true,
        },
        CloseVote { nomination: id },
        Mark { nomination: id },
        RemoveMark,
        StartPointer {
            nomination: id,
            per_seat_ms: 700,
            countdown: true,
        },
        PausePointer { nomination: id },
        ResumePointer { nomination: id },
        ResetPointer { nomination: id },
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
        BecomeStoryteller,
        Sit { seat: id },
        AskForBoard,
        StopAskingForBoard,
        LeaveSeat,
        RaiseHand {
            raised: true,
            hands: None,
            sign: Default::default(),
        },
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
            duplicates: true,
        },
        TurnNote {
            note: id,
            turned: true,
        },
        RewriteNote {
            note: id,
            text: "Hm".into(),
        },
        RemoveNote { note: id },
        SendMessage {
            seats: vec![id],
            blocks: vec![Block::Understood],
        },
        OpenMessage { message: id },
        ReplyToMessage {
            message: id,
            blocks: vec![Block::Understood],
        },
        GoTo { to: Some(id) },
        InviteToChat { person: id },
        AskToJoin { chat: id },
        AskForStoryteller,
        AskToChat { person: id },
        AnswerRequest {
            request: id,
            yes: true,
        },
        WithdrawRequest { request: id },
        LeaveNightChat,
        JoinNightChat { chat: id },
        CallBack,
        Follow { person: id },
        StopFollowing,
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
    let seat = table.id("P1");
    table.tell(Command::RemovePerson { person: player });
    assert!(table.see(player).is_none());
    assert_eq!(table.session.sitter(seat), None);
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
    ours.talking = theirs.talking.clone();
    assert_eq!(*theirs, ours);
}

#[test]
fn the_last_storyteller_steps_down_and_then_anyone_can_be_one() {
    let mut table = Table::seated(5);
    let wren = table.join(1, "Wren");
    let finch = table.join(2, "Finch");
    let p1 = table.join_at(3, "P1");
    let seat = table.id("P1");
    // While there is one, nobody takes it on uninvited.
    assert_eq!(
        table.rejected_as(wren, Command::BecomeStoryteller),
        Rejection::HasAStoryteller
    );
    table.tell(Command::StepDown);
    assert_eq!(table.session.part_of(TELLER), Some(Part::Spectator));
    for person in [TELLER, wren, finch, p1] {
        assert_ne!(table.session.part_of(person), Some(Part::Storyteller));
    }
    // It still belongs to them, and goes with them.
    assert_eq!(table.session.owner, TELLER);
    assert!(table.session.without(TELLER, 0).is_none());
    assert!(table.session.without(wren, 0).is_some());

    // A player leaves their seat for it, and then nobody else can.
    table.tell_as(p1, Command::BecomeStoryteller);
    assert_eq!(table.session.part_of(p1), Some(Part::Storyteller));
    assert_eq!(table.session.owner, p1);
    assert_eq!(table.session.sitter(seat), None);
    assert!(matches!(table.see(p1), Some(View::Storyteller(_))));
    assert_eq!(
        table.rejected_as(finch, Command::BecomeStoryteller),
        Rejection::HasAStoryteller
    );
    table.tell_as(p1, Command::StepDown);
    table.tell_as(TELLER, Command::BecomeStoryteller);
    assert_eq!(table.session.owner, TELLER);
}

#[test]
fn a_storyteller_who_is_only_disconnected_doesnt_count() {
    let mut table = Table::seated(5);
    let wren = table.join(1, "Wren");
    table.around.away.insert(TELLER, table.now);
    table.tell_as(wren, Command::BecomeStoryteller);
    assert_eq!(table.session.part_of(wren), Some(Part::Storyteller));
    // Back again, there are two.
    table.around.away.remove(&TELLER);
    assert_eq!(table.session.part_of(TELLER), Some(Part::Storyteller));
    let finch = table.join(2, "Finch");
    assert_eq!(
        table.rejected_as(finch, Command::BecomeStoryteller),
        Rejection::HasAStoryteller
    );
}

#[test]
fn a_session_always_has_an_owner() {
    let mut table = Table::seated(5);
    let wren = table.join(1, "Wren");
    let finch = table.join(2, "Finch");
    assert!(table.session.without(TELLER, 0).is_none());
    for person in [finch, wren] {
        table.now += 10;
        table.tell(Command::Invite { person });
        table.tell_as(person, Command::AnswerInvitation { accept: true });
    }
    table.tell(Command::StepDown);
    assert_eq!(table.session.part_of(TELLER), Some(Part::Spectator));
    // They keep seeing the board, but no longer run the game.
    let Some(View::Storyteller(board)) = table.see(TELLER) else {
        panic!("the board is kept");
    };
    assert!(board.managing.is_none());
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
    // There is a board to see only while a game is under way.
    assert_eq!(
        table.rejected_as(wren, Command::AskForBoard),
        Rejection::NoGameUnderWay
    );
    table.tell(Command::Advance);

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
    ours.talking = theirs.talking.clone();
    assert_eq!(*theirs, ours);
    assert_eq!(table.see(finch), quiet);
    assert_eq!(
        table.rejected_as(wren, Command::Advance),
        Rejection::NotAllowed
    );

    table.tell(Command::WithdrawBoard { person: wren });
    assert!(matches!(table.see(wren), Some(View::Spectator(_))));

    // Whoever still asks stops when the game ends.
    table.tell_as(finch, Command::AskForBoard);
    assert!(table.spectator(finch).asking);
    assert_eq!(
        table.insist(Command::StartAnotherGame),
        [Warning::ClearsGame]
    );
    assert!(!table.spectator(finch).asking);
    table.tell_as(wren, Command::Sit { seat: free });
}

/// Whether someone who saw the board may play is for the people at the table.
#[test]
fn whoever_saw_the_board_may_still_sit_down() {
    let mut table = Table::dealt(5);
    let wren = table.join(1, "Wren");
    let free = table.id("P1");
    table.tell(Command::Advance);
    table.tell_as(wren, Command::AskForBoard);
    table.tell(Command::AnswerBoardRequest {
        person: wren,
        agree: true,
    });
    table.tell_as(wren, Command::Sit { seat: free });
    // Sitting down ends the look at the board.
    assert!(matches!(table.see(wren), Some(View::Player(_))));
}

#[test]
fn players_have_everyone_else_who_plays_as_fellows() {
    let mut table = Table::seated(5);
    let (one, two) = (table.join_at(1, "P1"), table.join_at(2, "P2"));
    let five = table.join_at(5, "P5");
    let fellows = |table: &Table, who| -> Vec<Uuid> {
        let fellows = table.session.fellows(who).into_iter();
        fellows.map(|one| one.person).collect()
    };
    // Empty seats have nobody to write to.
    assert_eq!(fellows(&table, one), [two, five]);
    assert_eq!(fellows(&table, two), [one, five]);
    assert!(fellows(&table, TELLER).is_empty());
    table.tell(Command::SwapSeats {
        seats: [table.id("P2"), table.id("P5")],
    });
    assert_eq!(fellows(&table, one), [five, two]);
    table.tell_as(two, Command::LeaveSeat);
    assert_eq!(fellows(&table, one), [five]);
    assert!(fellows(&table, two).is_empty());
}
