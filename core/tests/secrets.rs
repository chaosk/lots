//! Hidden information reaches nobody who shouldn't have it, in any form
//! (FR-007, FR-009 to FR-011, FR-029, FR-034, FR-043).

mod support;

use std::collections::{BTreeMap, BTreeSet};

use lots_core::command::{Command, Refusal, Says};
use lots_core::content::Side;
use lots_core::game::{Change, Marker, Phase};
use lots_core::part::Part;
use lots_core::session::{Access, Session};
use proptest::prelude::*;
use support::{TELLER, Table, step};
use uuid::Uuid;

/// What to do, and who or what with. The numbers wrap around.
type Move = (u8, u8, u8);

const PEOPLE: u128 = 6;

fn characters(table: &Table) -> Vec<String> {
    table
        .content
        .characters
        .iter()
        .map(|one| one.id.clone())
        .collect()
}

fn command(table: &Table, (what, a, b): Move) -> (Uuid, Command) {
    use Command::*;
    let game = &table.session.game;
    let seat = |n: u8| {
        game.seats
            .get(n as usize % game.seats.len().max(1))
            .map_or(Uuid::nil(), |seat| seat.id)
    };
    let person = |n: u8| Uuid::from_u128(100 + u128::from(n) % PEOPLE);
    let all = characters(table);
    let character = |n: u8| Some(all[n as usize % all.len()].clone());
    let side = |n: u8| {
        if n.is_multiple_of(2) {
            Side::Good
        } else {
            Side::Evil
        }
    };
    let nomination = game.open_vote().map_or(Uuid::nil(), |vote| vote.id);
    let says = || Says::Custom {
        text: format!("note {b}"),
    };
    let teller = |command| (TELLER, command);
    match what % 48 {
        0 => teller(AddEmptySeat),
        1 => teller(RemoveSeat { seat: seat(a) }),
        2 => teller(SwapSeats {
            seats: [seat(a), seat(b)],
        }),
        3 => teller(ChooseCharacters {
            characters: (0..b % 9).filter_map(character).collect(),
        }),
        4 | 5 => teller(Deal),
        6 | 7 => teller(SendCharacters),
        8 => teller(SetBluffs {
            characters: character(a).into_iter().collect(),
        }),
        9 | 10 => teller(SetCharacter {
            seat: seat(a),
            character: character(b),
        }),
        11 => teller(SetAlignment {
            seat: seat(a),
            alignment: Some(side(b)),
        }),
        12 | 13 => teller(MarkDeath { seat: seat(a) }),
        14 => teller(MarkReturn { seat: seat(a) }),
        15 => teller(Announce { seat: seat(a) }),
        16 => teller(AddMarker {
            seat: seat(a),
            says: says(),
        }),
        17 | 18 => teller(Advance),
        19 => teller(GoBack),
        20 => teller(TickStep {
            step: step("dusk", None),
            done: true,
        }),
        21 | 22 => teller(Nominate {
            nominator: seat(a),
            nominee: seat(b),
        }),
        23 | 24 => teller(StartPointer {
            nomination,
            per_seat_ms: 700,
            countdown: b.is_multiple_of(2),
        }),
        25 => teller(PausePointer { nomination }),
        26 => teller(ResumePointer { nomination }),
        27 => teller(CloseVote { nomination }),
        28 => teller(StartReveal { winner: side(a) }),
        29 => teller(RevealSeat { seat: seat(a) }),
        30 => teller(CancelReveal),
        31 => teller(StartAnotherGame),
        32 => teller(Invite { person: person(a) }),
        33 => teller(AnswerBoardRequest {
            person: person(a),
            agree: !b.is_multiple_of(3),
        }),
        34 => teller(WithdrawBoard { person: person(a) }),
        35 => teller(FreeSeat { seat: seat(a) }),
        36 => (person(a), AskForBoard),
        37 => (person(a), LeaveSeat),
        38 | 39 => (
            person(a),
            RaiseHand {
                raised: !b.is_multiple_of(3),
            },
        ),
        40 => (
            person(a),
            SetOwnCharacter {
                character: character(b),
            },
        ),
        41 => (
            person(a),
            Suspect {
                seat: seat(b),
                character: character(b),
                alignment: None,
            },
        ),
        42 => (
            person(a),
            AddNote {
                seat: seat(b),
                says: says(),
            },
        ),
        43 => (
            person(a),
            AnswerInvitation {
                accept: b.is_multiple_of(4),
            },
        ),
        _ => (person(a), Sit { seat: seat(b) }),
    }
}

/// Plays a game with six people around it, insisting on what only warns.
fn play(luck: u64, moves: Vec<Move>, mut check: impl FnMut(&Table, &Session, Uuid, &Command)) {
    let mut table = Table::with_luck(luck);
    for number in 0..7 {
        table.tell(Command::AddSeat {
            name: format!("P{number}"),
            to: None,
        });
    }
    for number in 0..PEOPLE {
        table.join(number, &format!("Guest {number}"));
    }
    table.choose(5, 2);
    for one in moves {
        table.now += 400;
        if let Some(session) = table.session.catch_up(table.now) {
            table.session = session;
        }
        let (who, command) = command(&table, one);
        let before = table.session.clone();
        match table.ask(who, &command, &[]) {
            Ok(session) => table.session = session,
            Err(Refusal::Warned(warnings)) => {
                assert_eq!(who, TELLER, "only storytellers are warned");
                table.session = table.ask(who, &command, &warnings).unwrap();
            }
            Err(Refusal::Rejected(_)) => {}
        }
        check(&table, &before, who, &command);
    }
}

/// People without the board.
fn outsiders(session: &Session) -> Vec<Uuid> {
    let people = session.people.iter().filter(|(id, person)| {
        person.part != Part::Storyteller && session.board_access.get(id) != Some(&Access::Granted)
    });
    people.map(|(id, _)| *id).collect()
}

/// The same session as far as `who` may know, with everything else different.
fn scrambled(table: &Table, who: Uuid, luck: u64) -> Session {
    let all = characters(table);
    let pick = |n: usize| all[(luck as usize).wrapping_add(n * 7) % all.len()].clone();
    let odd = |n: usize| (luck >> (n % 60)) & 1 == 1;
    let mut session = table.session.clone();
    let shown = session
        .game
        .reveal
        .as_ref()
        .map(|reveal| reveal.seats.clone())
        .unwrap_or_default();
    for (n, seat) in session.game.seats.iter_mut().enumerate() {
        if !shown.contains(&seat.id) {
            seat.alignment = odd(n).then_some(if odd(n + 9) { Side::Good } else { Side::Evil });
            if !seat.traveller {
                seat.character = odd(n + 1).then(|| pick(n));
            }
        }
        seat.dealt = odd(n + 2).then(|| pick(n + 1));
        seat.unannounced = odd(n + 3).then_some(if seat.dead {
            Change::Return
        } else {
            Change::Death
        });
        let says = Says::Custom { text: pick(n) };
        seat.markers = (0..n % 3)
            .map(|_| Marker {
                id: Uuid::from_u128(n as u128),
                says: says.clone(),
            })
            .collect();
    }
    let game = &mut session.game;
    game.chosen = (0..odd(1) as usize * 5).map(pick).collect();
    game.assigned = BTreeMap::from([(Uuid::from_u128(1), pick(1))]);
    game.bluffs = vec![pick(3)];
    game.ticks = vec![step("dusk", None)];
    game.way_back = None;
    if let Some(reveal) = game.reveal.as_mut().filter(|reveal| !reveal.winner_shown) {
        reveal.winner = if odd(5) { Side::Good } else { Side::Evil };
    }
    session.sent = odd(6);
    session.locked = odd(7);
    session.removed = BTreeSet::from([Uuid::from_u128(77)]);
    session.owner = Uuid::from_u128(1);
    for screen in session
        .screens
        .iter_mut()
        .filter(|screen| screen.person != who)
    {
        screen.character = Some(pick(2));
        screen.bluffs = vec![pick(4)];
        screen.suspicions = BTreeMap::new();
    }
    for other in outsiders(&table.session) {
        if other != who {
            session.invited.insert(other);
            session.board_access.insert(other, Access::Asked);
            session.seen_board.insert(other);
        }
    }
    session
}

fn bytes(table: &Table, session: &Session, who: Uuid) -> String {
    serde_json::to_string(&session.view(&table.content, who, &table.around)).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, cases: 150, ..ProptestConfig::default() })]

    #[test]
    fn sessions_that_differ_only_in_secrets_look_the_same(
        luck: u64,
        moves in proptest::collection::vec(any::<Move>(), 1..80),
    ) {
        play(luck, moves, |table, _, _, _| {
            for who in outsiders(&table.session) {
                let other = scrambled(table, who, luck);
                assert_eq!(bytes(table, &table.session, who), bytes(table, &other, who));
            }
        });
    }

    #[test]
    fn hidden_changes_send_nothing(luck: u64, moves in proptest::collection::vec(any::<Move>(), 1..80)) {
        play(luck, moves, |table, before, who, command| {
            let seat = |id: &Uuid| before.game.seat(*id);
            let hidden = match command {
                Command::Deal
                | Command::ChooseCharacters { .. }
                | Command::SetBluffs { .. }
                | Command::AddMarker { .. }
                | Command::TickStep { .. }
                | Command::SetAlignment { .. }
                | Command::AskForBoard
                | Command::AddNote { .. }
                | Command::Suspect { .. }
                | Command::SetOwnCharacter { .. } => true,
                Command::SetCharacter { seat: id, .. } => {
                    !seat(id).is_some_and(|seat| seat.traveller)
                        && !table.session.game.seat(*id).is_some_and(|seat| seat.traveller)
                }
                // By day a death is announced at once.
                Command::MarkDeath { .. } | Command::MarkReturn { .. } => {
                    matches!(before.game.phase, Phase::Night { .. })
                }
                _ => false,
            };
            if hidden {
                for other in outsiders(before).into_iter().filter(|other| *other != who) {
                    assert_eq!(bytes(table, before, other), bytes(table, &table.session, other), "{command:?}");
                }
            }
        });
    }

    #[test]
    fn everyone_has_one_place_and_somebody_runs_the_session(
        luck: u64,
        moves in proptest::collection::vec(any::<Move>(), 1..80),
    ) {
        play(luck, moves, |table, _, _, _| {
            let session = &table.session;
            assert_eq!(session.part_of(session.owner), Some(Part::Storyteller));
            let mut taken = BTreeSet::new();
            for (id, person) in &session.people {
                if let Part::Player { seat } = person.part {
                    assert!(taken.insert(seat), "two people in one seat");
                    assert!(session.game.seat(seat).is_some());
                    assert_eq!(session.screen(*id).map(|screen| screen.seat), Some(seat));
                }
                assert!(table.see(*id).is_some());
            }
            let saved = serde_json::to_string(session).unwrap();
            assert_eq!(&serde_json::from_str::<Session>(&saved).unwrap(), session);
        });
    }
}
