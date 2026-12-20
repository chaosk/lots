//! Votes with a pointer (User Story 3, FR-013 to FR-019, FR-027).

mod support;

use lots_core::command::{Command, Rejection};
use lots_core::content::DeadVotes;
use lots_core::game::{Run, VoteState};
use support::{TELLER, Table};
use uuid::Uuid;

const PACE: u32 = 700;

struct Vote {
    table: Table,
    id: Uuid,
    /// The people in P1, P2 and so on.
    people: Vec<Uuid>,
}

impl Vote {
    /// Five or more players, with P2 nominated by P1.
    fn new(players: usize) -> Self {
        let mut table = Table::by_day(players);
        let people =
            (1..=players).map(|number| table.join_at(number as u128, &format!("P{number}")));
        let people = people.collect();
        let id = table.nominate("P1", "P2");
        Self { table, id, people }
    }

    fn started(players: usize) -> Self {
        let mut vote = Self::new(players);
        vote.start();
        vote
    }

    fn start(&mut self) {
        let nomination = self.id;
        self.table.tell(Command::StartPointer {
            nomination,
            per_seat_ms: PACE,
            countdown: true,
        });
    }

    fn raise(&mut self, player: usize, raised: bool) -> Result<(), Rejection> {
        let who = self.people[player - 1];
        match self.table.ask(
            who,
            &Command::RaiseHand {
                raised,
                hands: None,
                sign: Default::default(),
            },
            &[],
        ) {
            Ok(session) => self.table.session = session,
            Err(lots_core::command::Refusal::Rejected(rejection)) => return Err(rejection),
            Err(other) => panic!("{other:?}"),
        }
        Ok(())
    }

    /// Lets time pass, as the server does: waking whenever something is due.
    fn wait(&mut self, ms: i64) {
        let until = self.table.now + ms;
        while let Some(due) = self.table.session.due().filter(|due| *due <= until) {
            self.table.now = due;
            self.table.session = self.table.session.catch_up(due).unwrap();
        }
        self.table.now = until;
    }

    fn voters(&self) -> Vec<String> {
        let board = self.table.board();
        let names = board.votes[0].voters.iter().map(|id| {
            let seat = board.seats.iter().find(|seat| seat.id == *id);
            seat.unwrap().name.clone()
        });
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }

    fn state(&self) -> VoteState {
        self.table.board().votes[0].state
    }
}

#[test]
fn the_pointer_starts_after_the_nominee_and_ends_there() {
    let vote = Vote::started(5);
    let order = vote.table.board().votes[0].pointer.clone().unwrap().order;
    let names: Vec<_> = order
        .iter()
        .map(|id| vote.table.session.game.seat(*id).unwrap().name.clone())
        .collect();
    assert_eq!(names, ["P3", "P4", "P5", "P1", "P2"]);
    // Everyone gets the same.
    let seen = vote.table.public(vote.people[0]).votes;
    assert_eq!(seen, vote.table.board().votes);
}

#[test]
fn hands_go_up_from_the_nomination_and_count_once_it_starts() {
    let mut vote = Vote::new(5);
    vote.raise(3, true).unwrap();
    vote.raise(4, true).unwrap();
    vote.raise(4, false).unwrap();
    // A vote, not asking to speak.
    assert!(vote.table.board().hands.is_empty());
    assert_eq!(vote.voters(), ["P3"]);
    vote.start();
    assert_eq!(vote.voters(), ["P3"]);
    vote.wait(3_000 + 700);
    // P3's hand is passed and counted.
    assert_eq!(vote.table.board().votes[0].counted(), (1, 0));
    // Starting again begins from nothing.
    vote.start();
    assert!(vote.voters().is_empty());
}

#[test]
fn hands_can_change_until_the_pointer_leaves() {
    let mut vote = Vote::started(5);
    // During the countdown.
    vote.raise(3, true).unwrap();
    vote.raise(5, true).unwrap();
    vote.wait(3_000 + 699);
    vote.raise(3, false).unwrap();
    vote.raise(3, true).unwrap();
    vote.wait(1);
    assert_eq!(vote.raise(3, false), Err(Rejection::ChoiceLocked));
    assert_eq!(vote.table.board().votes[0].counted(), (1, 1));
    vote.raise(5, false).unwrap();
    vote.raise(2, true).unwrap();
    vote.wait(4 * 700 - 1);
    assert_eq!(vote.state(), VoteState::Open);
    vote.wait(1);
    // Nothing else happens until the storyteller says so.
    assert_eq!(vote.table.session.due(), None);
    vote.wait(60_000);
    assert_eq!(vote.state(), VoteState::Open);
    assert_eq!(vote.table.session.hold(vote.table.now), None);
    assert_eq!(vote.table.session.reopen(), None);
    assert_eq!(vote.raise(2, false), Err(Rejection::ChoiceLocked));
    let nomination = vote.id;
    for command in [
        Command::PausePointer { nomination },
        Command::ResumePointer { nomination },
    ] {
        assert_eq!(vote.table.rejected(command), Rejection::PointerDone);
    }
    vote.table.tell(Command::CloseVote { nomination });
    assert_eq!(vote.state(), VoteState::Closed);
    assert_eq!(vote.voters(), ["P2", "P3"]);
}

#[test]
fn a_hand_that_comes_late_is_told_so_even_before_the_server_wakes() {
    let mut vote = Vote::started(5);
    vote.table.now += 3_700;
    assert_eq!(vote.raise(3, true), Err(Rejection::ChoiceLocked));
    vote.table.now += 60_000;
    assert_eq!(vote.raise(2, true), Err(Rejection::ChoiceLocked));
}

#[test]
fn the_countdown_can_be_left_out_and_the_pace_has_limits() {
    let mut vote = Vote::new(5);
    let nomination = vote.id;
    let start = |per_seat_ms| Command::StartPointer {
        nomination,
        per_seat_ms,
        countdown: false,
    };
    for pace in [499, 3_001] {
        assert_eq!(vote.table.rejected(start(pace)), Rejection::BadPace);
    }
    vote.table.tell(start(500));
    assert_eq!(vote.table.session.due(), Some(vote.table.now + 500));
    let pointer = vote.table.board().votes[0].pointer.clone().unwrap();
    assert_eq!(pointer.place(vote.table.now), Some(0));
    assert_eq!(pointer.place(vote.table.now + 1_200), Some(2));
    vote.wait(2_499);
    let over = |vote: &Vote| vote.table.board().votes[0].is_over();
    assert!(!over(&vote));
    vote.wait(1);
    assert!(over(&vote));
}

#[test]
fn a_paused_vote_waits_and_goes_on_from_there() {
    let mut vote = Vote::started(5);
    let nomination = vote.id;
    vote.wait(4_000);
    assert_eq!(
        vote.table.rejected(Command::ResumePointer { nomination }),
        Rejection::PointerRuns
    );
    vote.table.tell(Command::PausePointer { nomination });
    assert_eq!(vote.table.session.due(), None);
    vote.wait(60_000);
    // Those the pointer hasn't left can still think.
    vote.raise(4, true).unwrap();
    assert_eq!(vote.raise(3, true), Err(Rejection::ChoiceLocked));
    vote.table.tell(Command::ResumePointer { nomination });
    assert_eq!(vote.table.session.due(), Some(vote.table.now + 400));
    vote.wait(400);
    assert_eq!(vote.raise(4, false), Err(Rejection::ChoiceLocked));
}

#[test]
fn starting_again_clears_every_choice() {
    let mut vote = Vote::started(5);
    vote.raise(3, true).unwrap();
    vote.wait(4_000);
    vote.start();
    assert!(vote.voters().is_empty());
    vote.raise(3, true).unwrap();
    let nomination = vote.id;
    vote.table.tell(Command::CloseVote { nomination });
    assert_eq!(vote.table.session.due(), None);
    assert!(vote.voters().is_empty(), "nobody was asked");
}

#[test]
fn each_vote_counts_as_the_pointer_passes() {
    let mut vote = Vote::started(5);
    for player in [3, 5, 2] {
        vote.raise(player, true).unwrap();
    }
    let seen = vote.table.board().votes[0].clone();
    let counts = ["P3", "P4", "P5", "P1", "P2"].map(|name| seen.count_at(vote.table.id(name)));
    assert_eq!(counts, [Some(1), None, Some(2), None, Some(3)]);
}

#[test]
fn a_storyteller_asks_to_speak_but_never_votes() {
    let mut vote = Vote::new(5);
    let nomination = vote.id;
    assert_eq!(
        vote.table.rejected(Command::RaiseHand {
            raised: true,
            hands: None,
            sign: Default::default(),
        }),
        Rejection::NotAllowed
    );
    vote.table.tell(Command::CloseVote { nomination });
    vote.table.tell(Command::RaiseHand {
        raised: true,
        hands: None,
        sign: Default::default(),
    });
    assert_eq!(vote.table.board().hands, [TELLER]);
    assert_eq!(vote.table.public(vote.people[0]).hands, [TELLER]);
    vote.table.tell(Command::RaiseHand {
        raised: false,
        hands: None,
        sign: Default::default(),
    });
    assert!(vote.table.board().hands.is_empty());
}

#[test]
fn a_hand_outside_a_vote_only_asks_for_attention() {
    let mut vote = Vote::new(5);
    let hands = |vote: &Vote, player: usize| {
        let names = |id: Uuid| vote.table.session.game.seat(id).unwrap().name.clone();
        let hands = vote.table.public(vote.people[player - 1]).hands;
        hands.into_iter().map(names).collect::<Vec<_>>()
    };
    // Once someone is nominated, a hand is a vote, also before it starts.
    vote.raise(3, true).unwrap();
    vote.raise(4, true).unwrap();
    vote.raise(3, false).unwrap();
    assert!(hands(&vote, 1).is_empty(), "a hand is a vote");
    assert_eq!(vote.voters(), ["P4"]);
    vote.start();
    vote.raise(4, true).unwrap();
    assert!(hands(&vote, 1).is_empty());
    let nomination = vote.id;
    vote.table.tell(Command::CloseVote { nomination });

    // At night only the storyteller and that player see it.
    vote.raise(1, true).unwrap();
    vote.table.tell(Command::Advance);
    assert!(hands(&vote, 1).is_empty());
    vote.raise(5, true).unwrap();
    assert!(hands(&vote, 1).is_empty());
    assert_eq!(hands(&vote, 5), ["P5"]);
    assert_eq!(vote.table.board().hands, [vote.table.id("P5")]);
    let who = vote.people[4];
    vote.table.tell_as(who, Command::LeaveSeat);
    assert!(vote.table.board().hands.is_empty());
}

#[test]
fn final_votes_count_once_and_not_for_exiles() {
    let mut vote = Vote::new(8);
    let nomination = vote.id;
    for name in ["P3", "P4"] {
        vote.table.mark(name);
    }
    let spent = vote.table.id("P4");
    vote.table.tell(Command::SetFinalVote {
        seat: spent,
        spent: true,
    });
    vote.start();
    vote.raise(3, true).unwrap();
    assert_eq!(vote.raise(4, true), Err(Rejection::NoVoteLeft));
    vote.raise(4, false).unwrap();
    vote.wait(60_000);
    vote.table.tell(Command::CloseVote { nomination });
    assert_eq!(vote.voters(), ["P3"]);
    assert!(vote.table.seat("P3").final_vote_spent);

    vote.table.add_traveller("Tess");
    let nomination = vote.table.nominate("P1", "Tess");
    vote.table.tell(Command::StartPointer {
        nomination,
        per_seat_ms: PACE,
        countdown: true,
    });
    vote.raise(4, true).unwrap();
}

#[test]
fn the_pack_says_whether_the_dead_vote() {
    let mut vote = Vote::new(8);
    vote.table.mark("P3");
    vote.table.content.votes.dead = DeadVotes::Never;
    assert_eq!(vote.raise(3, true), Err(Rejection::DeadDontVote));
    vote.raise(4, true).unwrap();
    vote.table.content.votes.dead = DeadVotes::Always;
    for _ in 0..2 {
        vote.start();
        vote.raise(3, true).unwrap();
        vote.wait(60_000);
        let nomination = vote.id;
        vote.table.tell(Command::CloseVote { nomination });
        let votes = vote.table.board().votes;
        assert!(votes.last().unwrap().voters.contains(&vote.table.id("P3")));
        vote.id = vote.table.nominate("P1", "P2");
    }

    // Exiles are everyone's, whatever the pack says about executions.
    vote.table.content.votes.dead = DeadVotes::Never;
    let nomination = vote.id;
    vote.table.tell(Command::CloseVote { nomination });
    vote.table.add_traveller("Tess");
    vote.id = vote.table.nominate("P1", "Tess");
    vote.start();
    vote.raise(3, true).unwrap();
}

#[test]
fn taking_a_final_vote_lowers_a_hand_that_has_not_counted_yet() {
    let mut vote = Vote::new(8);
    for name in ["P3", "P5"] {
        vote.table.mark(name);
    }
    vote.start();
    vote.raise(3, true).unwrap();
    vote.raise(5, true).unwrap();
    vote.wait(3_700);
    for name in ["P3", "P5"] {
        let seat = vote.table.id(name);
        vote.table.tell(Command::SetFinalVote { seat, spent: true });
    }
    assert_eq!(vote.voters(), ["P3"], "the counted hand stays");
    assert_eq!(vote.raise(5, true), Err(Rejection::NoVoteLeft));
}

#[test]
fn a_hand_goes_down_when_its_player_leaves_unless_it_is_locked() {
    let mut vote = Vote::started(8);
    vote.raise(3, true).unwrap();
    vote.raise(5, true).unwrap();
    vote.raise(6, true).unwrap();
    vote.wait(3_700);
    let seat = vote.table.id("P5");
    for player in [3, 5] {
        let who = vote.people[player - 1];
        vote.table.tell_as(who, Command::LeaveSeat);
    }
    // The seats they left have their numbers again.
    assert_eq!(vote.voters(), ["P6", "Seat 3"]);
    // Whoever sits down next can still choose.
    let wren = vote.table.join(50, "P5");
    vote.table.tell_as(wren, Command::Sit { seat });
    vote.table.tell_as(
        wren,
        Command::RaiseHand {
            raised: true,
            hands: None,
            sign: Default::default(),
        },
    );
    assert_eq!(vote.voters(), ["P5", "P6", "Seat 3"]);
}

#[test]
fn after_a_restart_a_vote_waits_at_the_first_open_choice() {
    let mut vote = Vote::started(5);
    let paused_at = |session: &lots_core::session::Session| {
        let pointer = session.game.nominations[0].pointer.clone().unwrap();
        (pointer.locked, pointer.run)
    };
    let session = vote.table.session.reopen().unwrap();
    assert_eq!(paused_at(&session), (0, Run::Paused { after_ms: 0 }));
    vote.raise(3, true).unwrap();
    vote.wait(4_500);
    let session = vote.table.session.reopen().unwrap();
    assert_eq!(paused_at(&session), (2, Run::Paused { after_ms: 4_400 }));
    assert_eq!(session.game.nominations[0].voters.len(), 1);
    assert_eq!(session.reopen(), None);
}

#[test]
fn without_storytellers_a_vote_holds_where_it_was() {
    let mut vote = Vote::started(5);
    assert_eq!(Vote::new(5).table.session.hold(0), None);
    vote.raise(3, true).unwrap();
    // The server may notice late, but nothing is lost.
    vote.table.now += 4_000;
    let held = vote.table.session.hold(vote.table.now).unwrap();
    let saved = serde_json::to_string(&held).unwrap();
    vote.table.session = serde_json::from_str(&saved).unwrap();
    let pointer = vote.table.board().votes[0].pointer.clone().unwrap();
    assert_eq!(
        (pointer.locked, pointer.run),
        (1, Run::Paused { after_ms: 4_000 })
    );
    assert_eq!(vote.voters(), ["P3"]);
    assert_eq!(vote.table.session.hold(vote.table.now + 9), None);
    // A storyteller has no hand to raise.
    let raise = Command::RaiseHand {
        raised: true,
        hands: None,
        sign: Default::default(),
    };
    assert_eq!(vote.table.rejected_as(TELLER, raise), Rejection::NotAllowed);
}

#[test]
fn a_raised_hand_shows_its_sign_only_while_it_is_up_and_seen() {
    use lots_core::command::Sign;
    let mut vote = Vote::new(5);
    let nomination = vote.id;
    let sign = |vote: &mut Vote, player: usize, raised: bool, sign: Sign| {
        let who = vote.people[player - 1];
        let command = Command::RaiseHand {
            raised,
            hands: None,
            sign,
        };
        vote.table.tell_as(who, command);
    };
    // In a vote, a hand is only a vote.
    sign(&mut vote, 3, true, Sign::Rock);
    assert!(vote.table.board().signs.is_empty());
    sign(&mut vote, 3, false, Sign::Hand);
    vote.table.tell(Command::CloseVote { nomination });

    // By day everyone sees it, and lowering the hand takes it away.
    let p3 = vote.table.id("P3");
    sign(&mut vote, 3, true, Sign::Rock);
    assert_eq!(
        vote.table.public(vote.people[0]).signs.get(&p3),
        Some(&Sign::Rock)
    );
    sign(&mut vote, 3, true, Sign::Scissors);
    assert_eq!(vote.table.board().signs.get(&p3), Some(&Sign::Scissors));
    sign(&mut vote, 3, false, Sign::Scissors);
    assert!(vote.table.public(vote.people[0]).signs.is_empty());
    assert!(vote.table.board().signs.is_empty());
    // A plain hand has no sign.
    sign(&mut vote, 3, true, Sign::Hand);
    assert!(vote.table.board().signs.is_empty());
    sign(&mut vote, 3, false, Sign::Hand);

    // A storyteller's hand shows one too.
    vote.table.tell(Command::RaiseHand {
        raised: true,
        hands: None,
        sign: Sign::Paper,
    });
    let public = vote.table.public(vote.people[0]);
    assert_eq!(public.signs.get(&TELLER), Some(&Sign::Paper));

    // At night only the storyteller and that player see it.
    vote.table.tell(Command::Advance);
    sign(&mut vote, 5, true, Sign::Paper);
    let p5 = vote.table.id("P5");
    assert!(vote.table.public(vote.people[0]).signs.is_empty());
    assert_eq!(
        vote.table.public(vote.people[4]).signs.get(&p5),
        Some(&Sign::Paper)
    );
    assert_eq!(vote.table.board().signs.get(&p5), Some(&Sign::Paper));
    // Hands that go down with the night or day take their signs with them.
    vote.table.tell(Command::Advance);
    assert!(vote.table.board().hands.is_empty());
    assert!(vote.table.board().signs.is_empty());
}
