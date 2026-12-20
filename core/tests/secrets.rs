//! Hidden information reaches nobody who shouldn't have it, in any form
//! (FR-007, FR-009 to FR-011, FR-029, FR-034, FR-043, and FR-007 to FR-010 of
//! specs/004-night-communication).

mod support;

use std::collections::{BTreeMap, BTreeSet};

use lots_core::command::{Command, Refusal, Says};
use lots_core::content::Side;
use lots_core::game::{Before, Change, Phase, Reminder};
use lots_core::messages::{Block, BoardCopy, Message};
use lots_core::part::Part;
use lots_core::session::{Access, Session};
use lots_core::talk::{NightChat, Request, Room, Wants};
use proptest::prelude::*;
use support::{TELLER, Table};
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
    // Mostly their own, sometimes someone else's.
    let delivery = || {
        let all = table.session.messages.iter();
        let all: Vec<_> = all.flat_map(|message| &message.deliveries).collect();
        let one = all.get(all.len().checked_sub(1 + b as usize % all.len().max(1))?)?;
        let who = if a.is_multiple_of(5) {
            person(a)
        } else {
            one.person
        };
        Some((who, one.id))
    };
    let talks = &table.session.talks;
    let anyone = |n: u8| if n % 7 == 6 { TELLER } else { person(n) };
    match what % 74 {
        0 => teller(AddEmptySeat),
        1 => teller(RemoveSeat { seat: seat(a) }),
        2 => teller(SwapSeats {
            seats: [seat(a), seat(b)],
        }),
        3 => teller(ChooseCharacters {
            characters: (0..b % 9).filter_map(character).collect(),
        }),
        4..=7 => teller(Deal),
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
        16 => teller(AddReminder {
            seat: seat(a),
            says: says(),
            cause: b.is_multiple_of(2),
            duplicates: false,
        }),
        17 | 18 => teller(Advance),
        19 | 20 => teller(GoBack),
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
                hands: None,
                sign: Default::default(),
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
                duplicates: true,
            },
        ),
        43 => (
            person(a),
            AnswerInvitation {
                accept: b.is_multiple_of(4),
            },
        ),
        44 | 45 => {
            let seats = game.seats.iter().filter(|one| {
                let sitter = table.session.sitter(one.id);
                sitter.is_some_and(|sitter| sitter.as_u128() % 2 == u128::from(a % 2))
            });
            let board = BoardCopy::of(&game.seats, &game.mutators);
            teller(SendMessage {
                seats: seats.map(|one| one.id).collect(),
                blocks: match b % 3 {
                    0 => vec![Block::Board { board }],
                    1 => vec![Block::Side { side: side(a) }],
                    _ => vec![
                        Block::Understood,
                        Block::Text {
                            text: "Pick".into(),
                        },
                    ],
                },
            })
        }
        46 | 47 => match delivery() {
            Some((who, message)) => (who, OpenMessage { message }),
            None => teller(Advance),
        },
        48 | 49 => match delivery() {
            Some((who, message)) => {
                let blocks = vec![Block::YesNo { yes: true }];
                (who, ReplyToMessage { message, blocks })
            }
            None => teller(Advance),
        },
        56..=59 => (person(a), AskForStoryteller),
        60 | 61 => teller(AskToChat { person: person(a) }),
        62..=65 => {
            let request = talks.requests.get(b as usize % talks.requests.len().max(1));
            let answer = AnswerRequest {
                request: request.map_or(Uuid::nil(), |one| one.id),
                yes: !a.is_multiple_of(4),
            };
            (anyone(a), answer)
        }
        66 => (anyone(a), LeaveNightChat),
        67 | 68 => (person(a), InviteToChat { person: person(b) }),
        69 => (
            person(a),
            GoTo {
                to: talks.locations.get(b as usize % 4).map(|one| one.id),
            },
        ),
        70 | 71 => (anyone(a), Follow { person: person(b) }),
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

fn command_is_about_talking(command: &Command) -> bool {
    use Command::*;
    matches!(
        command,
        AskForStoryteller
            | AskToChat { .. }
            | LeaveNightChat
            | InviteToChat { .. }
            | AnswerRequest { .. }
    )
}

/// Whether someone is in a night chat, or at either end of a request.
fn talks_with(session: &Session, who: Uuid) -> bool {
    let talks = &session.talks;
    let in_one = |one: &Request| {
        let to_them =
            matches!(one.wants, Wants::Company { to, .. } | Wants::Player { to } if to == who);
        one.from == who || to_them
    };
    talks.nights.iter().any(|chat| chat.has(who)) || talks.requests.iter().any(in_one)
}

/// People without the board.
fn outsiders(session: &Session) -> Vec<Uuid> {
    let people = session.people.iter().filter(|(id, person)| {
        person.part != Part::Storyteller && session.board_access.get(id) != Some(&Access::Granted)
    });
    people.map(|(id, _)| *id).collect()
}

/// Changes everything about messages that `who` didn't get.
fn others_messages(session: &mut Session, who: Uuid, more: bool) {
    for message in &mut session.messages {
        message.id = Uuid::from_u128(message.id.as_u128() ^ 1);
        message.sender = "Someone else".into();
        message.sender_id = Uuid::from_u128(1);
        message.at += 1;
        message.deliveries.retain(|one| one.person == who);
        for delivery in &mut message.deliveries {
            delivery.opened_at = delivery.opened_at.map(|at| at + 1);
            delivery.name = "Changed".into();
        }
    }
    session
        .messages
        .retain(|message| !message.deliveries.is_empty());
    let other = session.people.keys().find(|id| **id != who).copied();
    let copy = session.messages.last().cloned();
    if let (true, Some(person), Some(last)) = (more, other, copy) {
        let mut deliveries = last.deliveries.clone();
        deliveries[0].person = person;
        deliveries[0].id = Uuid::from_u128(88);
        session.messages.push(Message {
            id: Uuid::from_u128(89),
            deliveries,
            ..last
        });
    }
}

/// Changes every request and night chat that `who` has no part in.
fn others_talking(session: &mut Session, who: Uuid, more: bool) {
    let others = session.clone();
    let talks = &mut session.talks;
    talks.nights.retain(|chat| chat.has(who));
    let theirs = |one: &Request| {
        let to_them = match one.wants {
            Wants::Company { to, .. } | Wants::Player { to } => to == who,
            Wants::In { chat } => others.talks.places.get(&who) == Some(&chat),
            Wants::Storyteller => false,
        };
        one.from == who || to_them
    };
    talks.requests.retain(theirs);
    talks.following.retain(|one, _| *one == who);
    let player = others
        .people
        .iter()
        .find(|(id, person)| **id != who && matches!(person.part, Part::Player { .. }));
    if let (true, true, Some((player, _))) = (more, others.game.is_night(), player) {
        talks.nights.push(NightChat {
            id: Uuid::from_u128(90),
            player: *player,
            tellers: BTreeSet::from([TELLER]),
        });
        talks.requests.push(Request {
            id: Uuid::from_u128(91),
            from: *player,
            wants: Wants::Storyteller,
            until: 0,
            outcome: None,
        });
    }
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
        if shown.contains(&seat.id) {
            // They can say who someone really is, which everyone has seen.
            continue;
        }
        let says = Says::Custom { text: pick(n) };
        seat.reminders = (0..n % 3)
            .map(|_| Reminder {
                id: Uuid::from_u128(n as u128),
                says: says.clone(),
                turned: odd(n + 4),
                cause: odd(n + 5),
                placed: n as u64,
            })
            .collect();
    }
    let game = &mut session.game;
    game.chosen = (0..odd(1) as usize * 5).map(pick).collect();
    game.assigned = BTreeMap::from([(Uuid::from_u128(1), pick(1))]);
    game.bluffs = vec![pick(3)];
    game.way_back = None;
    if let Some(reveal) = game.reveal.as_mut().filter(|reveal| !reveal.winner_shown) {
        reveal.winner = if odd(5) { Side::Good } else { Side::Evil };
    }
    others_messages(&mut session, who, odd(7));
    others_talking(&mut session, who, odd(8));
    session.reached = odd(6).then(|| Uuid::from_u128(1)).into_iter().collect();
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
                // The voice server hears nothing about the circle either.
                let circle = |session: &Session| session.rooms()[&Room::Circle].clone();
                assert_eq!(circle(&table.session), circle(&other));
            }
        });
    }

    #[test]
    fn hidden_changes_send_nothing(luck: u64, moves in proptest::collection::vec(any::<Move>(), 1..80)) {
        play(luck, moves, |table, before, who, command| {
            let seat = |id: &Uuid| before.game.seat(*id);
            let hidden = match command {
                // The first time, everyone hears that the game can begin. During a
                // game, or after it, dealing starts the next one.
                Command::Deal => {
                    before.game.before == Before::Prepared && before.game.phase == Phase::Setup
                }
                Command::ChooseCharacters { .. }
                | Command::SetBluffs { .. }
                | Command::AddReminder { .. }
                | Command::SetAlignment { .. }
                | Command::AskForBoard
                | Command::AddNote { .. }
                | Command::Suspect { .. }
                | Command::SetOwnCharacter { .. }
                | Command::SendMessage { .. }
                | Command::OpenMessage { .. }
                | Command::ReplyToMessage { .. }
                | Command::AskForStoryteller
                | Command::AskToChat { .. }
                | Command::LeaveNightChat => true,
                // Two who invite each other are together at once.
                Command::InviteToChat { .. } => before.talks.places == table.session.talks.places,
                Command::AnswerRequest { .. } => before.game.is_night(),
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
            let gets = |id: &Uuid| match command {
                Command::SendMessage { seats, .. } => {
                    seats.iter().any(|seat| before.sitter(*seat) == Some(*id))
                }
                // Every player gets their own character, and nobody else hears of it.
                Command::Deal => matches!(before.part_of(*id), Some(Part::Player { .. })),
                _ if command_is_about_talking(command) => {
                    *id == who || talks_with(before, *id) || talks_with(&table.session, *id)
                }
                _ => *id == who,
            };
            if hidden {
                for other in outsiders(before).into_iter().filter(|other| !gets(other)) {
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

/// Tokens of a character with public reminders are for everyone, as they lie;
/// of the others, not even how many there are (007, User Story 4).
#[test]
fn only_public_tokens_reach_players_and_spectators() {
    let mut table = Table::by_day(5).traits();
    let ada = table.join_at(2, "P1");
    let wren = table.join(3, "Wren");
    let add = |table: &mut Table, seat: &str, says: Says, cause: bool| {
        let seat = table.id(seat);
        table.tell(Command::AddReminder {
            seat,
            says,
            cause,
            duplicates: true,
        });
    };
    add(&mut table, "P1", support::label("picker-a", "Ripe"), false);
    add(&mut table, "P1", support::label("lantern", "Lit"), false);
    add(&mut table, "P1", support::custom("Lit"), false);
    add(&mut table, "P2", support::label("lantern", "Lit"), false);
    // Why someone died is told when it is announced, and the token goes then.
    add(&mut table, "P3", support::label("lantern", "Lit"), true);
    let lit = table.seat("P2").reminders[0].id;
    table.tell(Command::TurnReminder {
        reminder: lit,
        turned: true,
    });
    for who in [ada, wren] {
        let public = table.public(who);
        let on = |seat: &str| -> Vec<Reminder> {
            let id = table.id(seat);
            let found = public.seats.iter().find(|one| one.id == id).unwrap();
            found.reminders.clone()
        };
        let p1 = on("P1");
        assert_eq!(p1.len(), 1);
        assert_eq!(p1[0].says, support::label("lantern", "Lit"));
        // Nothing about when it was placed, which would count the others.
        assert_eq!(p1[0].placed, 0);
        let p2 = on("P2");
        assert_eq!((p2.len(), p2[0].id, p2[0].turned), (1, lit, true));
        assert!(on("P3").is_empty() && on("P4").is_empty());
    }
    // Storytellers have every token, as before.
    assert_eq!(table.seat("P1").reminders.len(), 3);
}
