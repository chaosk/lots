//! Messages between storytellers and players at night, and who sees them
//! (FR-001 to FR-010 and FR-014 to FR-020 of specs/004-night-communication).

mod support;

use lots_core::command::{Command, Refusal, Rejection, Warning};
use lots_core::content::Side;
use lots_core::messages::{Block, BoardCopy, CopiedSeat, Look, Received};
use lots_core::session::Session;
use lots_core::view::View;
use support::{TELLER, Table, custom, label};
use uuid::Uuid;

fn text(text: &str) -> Block {
    Block::Text { text: text.into() }
}

/// The first night, with Ada, Bo and Cy in P1 to P3 and a spectator.
struct Night {
    table: Table,
    ada: Uuid,
    bo: Uuid,
    cy: Uuid,
    spectator: Uuid,
}

fn night() -> Night {
    let mut table = Table::dealt(7);
    let [ada, bo, cy] = [(1, "P1"), (2, "P2"), (3, "P3")].map(|(n, seat)| table.join_at(n, seat));
    let spectator = table.join(4, "Wes");
    table.tell(Command::Advance);
    Night {
        table,
        ada,
        bo,
        cy,
        spectator,
    }
}

impl Night {
    fn to(&self, seats: &[&str], blocks: Vec<Block>) -> Command {
        Command::SendMessage {
            seats: seats.iter().map(|seat| self.table.id(seat)).collect(),
            blocks,
        }
    }

    #[track_caller]
    fn send(&mut self, seats: &[&str], blocks: Vec<Block>) {
        let command = self.to(seats, blocks);
        self.table.tell(command);
    }

    fn has(&self, who: Uuid) -> Vec<Received> {
        self.table.player(who).messages
    }

    #[track_caller]
    fn open(&mut self, who: Uuid) -> Uuid {
        let message = self.has(who).last().expect("a message").id;
        self.table.tell_as(who, Command::OpenMessage { message });
        message
    }

    fn others(&self, who: &[Uuid]) -> Vec<Option<View>> {
        let all = [self.ada, self.bo, self.cy, self.spectator];
        let others = all.iter().filter(|one| !who.contains(one));
        others.map(|one| self.table.see(*one)).collect()
    }
}

fn reply(message: Uuid, blocks: Vec<Block>) -> Command {
    Command::ReplyToMessage { message, blocks }
}

#[test]
fn a_message_reaches_its_player_and_nobody_else() {
    let mut night = night();
    let before = night.others(&[night.ada]);
    let (game, screens) = (
        night.table.session.game.clone(),
        night.table.session.screens.clone(),
    );
    let blocks = vec![
        text("You learn"),
        Block::Characters {
            characters: vec!["crow-a".into()],
        },
        Block::Side { side: Side::Evil },
        Block::YesNo { yes: true },
        Block::Number { number: 2 },
        Block::Understood,
        Block::Direction { clockwise: false },
        Block::Players {
            seats: vec![night.table.id("P2")],
        },
    ];
    night.send(&["P1"], blocks.clone());
    let got = night.has(night.ada);
    assert_eq!(got.len(), 1);
    assert_eq!((&got[0].blocks, got[0].opened), (&blocks, false));
    assert_eq!(night.others(&[night.ada]), before);

    // It only tells. Nothing else changes, for anyone.
    let message = night.open(night.ada);
    night.table.tell_as(
        night.ada,
        reply(message, vec![Block::Understood, text("Thanks")]),
    );
    assert!(night.has(night.ada)[0].opened);
    assert_eq!(night.others(&[night.ada]), before);
    assert_eq!(night.table.session.game, game);
    assert_eq!(night.table.session.screens, screens);
}

#[test]
fn replies_can_be_anything_and_change() {
    let mut night = night();
    night.send(&["P1"], vec![text("Pick a player")]);
    let message = night.open(night.ada);
    let replies = [
        vec![Block::YesNo { yes: false }],
        vec![
            Block::Players {
                seats: vec![night.table.id("P2"), night.table.id("P7")],
            },
            Block::Characters {
                characters: vec!["picker-b".into()],
            },
        ],
    ];
    for blocks in &replies {
        night.table.now += 1_000;
        night
            .table
            .tell_as(night.ada, reply(message, blocks.clone()));
    }
    assert_eq!(night.has(night.ada)[0].replies, replies);
    let sent = &night.table.board().messages[0].deliveries[0];
    let seen: Vec<_> = sent.replies.iter().map(|one| one.blocks.clone()).collect();
    assert_eq!(seen, replies);
    assert!(sent.replies[0].at < sent.replies[1].at);
    assert_eq!(sent.opened_at, Some(1_000_000));
    // Only what a reply can be.
    for block in [
        Block::Number { number: 1 },
        Block::Side { side: Side::Good },
        Block::Direction { clockwise: true },
        Block::Phrase {
            text: "You are".into(),
            look: Look::default(),
        },
        Block::Board {
            board: BoardCopy::default(),
        },
    ] {
        let refused = night
            .table
            .rejected_as(night.ada, reply(message, vec![block]));
        assert_eq!(refused, Rejection::BadMessage);
    }
}

#[test]
fn a_message_to_several_looks_as_if_it_were_to_one() {
    let mut night = night();
    let other = night.others(&[night.ada, night.bo]);
    night.send(&["P1", "P2", "P1"], vec![text("Psst")]);
    let (to_ada, to_bo) = (night.has(night.ada), night.has(night.bo));
    assert_eq!((to_ada.len(), to_bo.len()), (1, 1));
    assert_ne!(to_ada[0].id, to_bo[0].id);
    let mut alone = self::night();
    alone.send(&["P1"], vec![text("Psst")]);
    let nameless = |received: &Received| Received {
        id: Uuid::nil(),
        ..received.clone()
    };
    assert_eq!(nameless(&to_ada[0]), nameless(&alone.has(alone.ada)[0]));
    assert_eq!(night.others(&[night.ada, night.bo]), other);

    // Neither learns of the other's reply, or can use the other's message.
    let before = night.has(night.bo);
    let message = night.open(night.ada);
    night
        .table
        .tell_as(night.ada, reply(message, vec![Block::Understood]));
    assert_eq!(night.has(night.bo), before);
    for who in [night.bo, night.cy] {
        let refused = night
            .table
            .rejected_as(who, reply(message, vec![Block::Understood]));
        assert_eq!(refused, Rejection::NoSuchMessage);
        let refused = night
            .table
            .rejected_as(who, Command::OpenMessage { message });
        assert_eq!(refused, Rejection::NoSuchMessage);
    }
    let board = night.table.board();
    let names: Vec<_> = board.messages[0]
        .deliveries
        .iter()
        .map(|one| (one.name.as_str(), one.replies.len()))
        .collect();
    assert_eq!(names, [("P1", 1), ("P2", 0)]);
    assert!(
        !board.messages[0]
            .deliveries
            .iter()
            .any(|one| one.id == board.messages[0].id)
    );
}

#[test]
fn messages_go_only_at_night_and_only_to_people() {
    let mut table = Table::dealt(7);
    let ada = table.join_at(1, "P1");
    let (one, four) = (table.id("P1"), table.id("P4"));
    let send = |seats: Vec<Uuid>| Command::SendMessage {
        seats,
        blocks: vec![text("Psst")],
    };
    assert_eq!(table.rejected(send(vec![one])), Rejection::OnlyAtNight);
    table.tell(Command::Advance);
    assert_eq!(table.rejected(send(vec![])), Rejection::NobodyThere);
    // Not to some of them either.
    assert_eq!(
        table.rejected(send(vec![one, four])),
        Rejection::NobodyThere
    );
    assert!(table.player(ada).messages.is_empty());
    table.mark("P1");
    table.tell(send(vec![one]));
    assert_eq!(table.player(ada).messages.len(), 1);
    let warnings = table.insist(Command::Advance);
    assert_eq!(warnings, [Warning::UnopenedMessages { seats: vec![one] }]);
    assert_eq!(table.rejected(send(vec![one])), Rejection::OnlyAtNight);
}

#[test]
fn messages_have_limits() {
    let mut night = night();
    let long = "x".repeat(501);
    let someone = Uuid::from_u128(77);
    let bad = [
        vec![],
        vec![Block::Understood; 31],
        vec![Block::Phrase {
            text: "Hello".into(),
            look: Look {
                color: Some("red; x".into()),
                picture: None,
            },
        }],
        vec![text("")],
        vec![text("  ")],
        vec![text(&long)],
        vec![text("a\u{7}b")],
        vec![Block::Number { number: 100 }],
        vec![Block::Players { seats: vec![] }],
        vec![Block::Players {
            seats: vec![someone],
        }],
        vec![Block::Characters { characters: vec![] }],
        vec![Block::Characters {
            characters: vec!["nobody".into()],
        }],
        vec![
            Block::Board {
                board: BoardCopy::default()
            };
            2
        ],
    ];
    for blocks in bad {
        let command = night.to(&["P1"], blocks.clone());
        assert_eq!(
            night.table.rejected(command),
            Rejection::BadMessage,
            "{blocks:?}"
        );
    }
    night.send(&["P1"], vec![text(&"\u{e9}".repeat(500))]);
    let message = night.open(night.ada);
    for _ in 0..20 {
        night
            .table
            .tell_as(night.ada, reply(message, vec![Block::Understood]));
    }
    let refused = night
        .table
        .rejected_as(night.ada, reply(message, vec![Block::Understood]));
    assert_eq!(refused, Rejection::TooManyMessages);
}

#[test]
fn messages_end_with_the_night_and_come_back_with_it() {
    let mut night = night();
    night.send(&["P1"], vec![text("Psst")]);
    night.send(&["P2"], vec![text("Hello")]);
    let message = night.open(night.ada);
    let seats = vec![night.table.id("P2")];
    let warnings = night.table.insist(Command::Advance);
    assert_eq!(warnings, [Warning::UnopenedMessages { seats }]);
    assert!(night.has(night.ada).is_empty() && night.has(night.bo).is_empty());
    let refused = night
        .table
        .rejected_as(night.ada, reply(message, vec![Block::Understood]));
    assert_eq!(refused, Rejection::NoSuchMessage);
    // Storytellers still have them.
    assert_eq!(night.table.board().messages.len(), 2);

    night.table.tell(Command::GoBack);
    assert_eq!(night.has(night.ada).len(), 1);
    night.open(night.bo);
    night.table.tell(Command::Advance);
    night.table.tell(Command::Advance);
    assert!(night.has(night.ada).is_empty());

    // The board has the newest night with any, and the rest on request.
    let board = night.table.board();
    assert_eq!((board.messages.len(), board.earlier_messages), (2, 0));
    night.send(&["P3"], vec![text("Second night")]);
    let board = night.table.board();
    assert_eq!((board.messages.len(), board.earlier_messages), (1, 2));
    assert_eq!(board.messages[0].night, 2);
    let earlier = night.table.session.earlier_messages(TELLER).unwrap();
    assert!(earlier.iter().all(|one| one.night == 1) && earlier.len() == 2);
    for who in [night.ada, night.spectator] {
        assert_eq!(night.table.session.earlier_messages(who), None);
    }
}

#[test]
fn messages_stay_with_the_person() {
    let mut night = night();
    night.send(&["P1"], vec![text("Psst")]);
    let seat = night.table.id("P1");
    night.table.tell_as(night.ada, Command::LeaveSeat);
    night.table.tell_as(night.spectator, Command::Sit { seat });
    assert!(night.has(night.spectator).is_empty());
    // Nobody is left who could open it.
    night.table.tell(Command::Advance);
    night.table.tell(Command::GoBack);
    // Coming back to the seat brings them back.
    night.table.tell_as(night.spectator, Command::LeaveSeat);
    let seat = night.table.board().seats[0].id;
    night.table.tell_as(night.ada, Command::Sit { seat });
    assert_eq!(night.has(night.ada).len(), 1);
}

#[test]
fn another_game_has_none_of_them() {
    let mut night = night();
    night.send(&["P1"], vec![text("Psst")]);
    night.table.insist(Command::StartAnotherGame);
    let board = night.table.board();
    assert_eq!((board.messages.len(), board.earlier_messages), (0, 0));
    assert!(night.has(night.ada).is_empty());
}

#[test]
fn spectators_with_the_board_read_messages_but_never_open_them() {
    let mut night = night();
    night.send(&["P1"], vec![text("Psst")]);
    let wes = night.spectator;
    night.table.tell_as(wes, Command::AskForBoard);
    let agree = Command::AnswerBoardRequest {
        person: wes,
        agree: true,
    };
    night.table.tell(agree);
    let Some(View::Storyteller(board)) = night.table.see(wes) else {
        panic!("no board");
    };
    assert_eq!(board.messages.len(), 1);
    assert_eq!(board.messages[0].deliveries[0].opened_at, None);
    assert!(night.table.session.earlier_messages(wes).is_some());
    let command = night.to(&["P1"], vec![text("Boo")]);
    assert_eq!(night.table.rejected_as(wes, command), Rejection::NotAllowed);
}

#[test]
fn nothing_is_left_of_someone_whose_account_is_gone() {
    let mut night = night();
    night.send(&["P1"], vec![text("Only Ada")]);
    night.send(&["P1", "P2"], vec![text("Both")]);
    night.table.session = night.table.session.without(night.ada, 1).unwrap();
    let messages = night.table.board().messages;
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].deliveries.len(), 1);
    assert_eq!(messages[0].deliveries[0].person, night.bo);
}

#[test]
fn sessions_saved_before_there_were_messages_still_open() {
    let night = night();
    let mut saved = serde_json::to_value(&night.table.session).unwrap();
    saved.as_object_mut().unwrap().remove("messages");
    let session: Session = serde_json::from_value(saved).unwrap();
    assert_eq!(session, night.table.session);
}

/// A copy with one thing taken away is the same as one of a board that never had it.
#[test]
fn a_copy_of_the_board_stays_as_it_was_sent() {
    let mut night = night();
    let seat = night.table.id("P2");
    let reminder = |says| Command::AddReminder {
        seat,
        says,
        cause: false,
        duplicates: false,
    };
    night.table.tell(reminder(custom("A secret")));
    night.table.tell(reminder(label("crow-a", "Pecked")));
    let seats = &night.table.board().seats;
    let mut board = BoardCopy::of(seats, &[]);
    assert_eq!(board.seats.len(), 7);
    assert_eq!(board.seats[1].reminders.len(), 2);
    board.seats[1].reminders.remove(0);
    board.seats[1].character = None;
    board.seats[1].alignment = None;
    let plain = CopiedSeat {
        name: "P2".into(),
        reminders: vec![label("crow-a", "Pecked")],
        ..CopiedSeat::default()
    };
    assert_eq!(board.seats[1], plain);
    let blocks = vec![Block::Board { board }];
    night.send(&["P1"], blocks.clone());
    night.table.mark("P2");
    night.table.set_character("P3", "crow-c");
    assert_eq!(night.has(night.ada)[0].blocks, blocks);
    let sent = serde_json::to_string(&night.has(night.ada)).unwrap();
    assert!(!sent.contains("secret") && !sent.contains(&seat.to_string()));

    // It has to be a board that could be.
    let seat = |change: &dyn Fn(&mut CopiedSeat)| {
        let mut seat = plain.clone();
        change(&mut seat);
        vec![seat]
    };
    for seats in [
        vec![],
        vec![plain.clone(); 21],
        seat(&|seat| seat.name = "x".repeat(41)),
        seat(&|seat| seat.character = Some("nobody".into())),
        seat(&|seat| seat.reminders = vec![custom(""); 1]),
        seat(&|seat| seat.reminders = vec![custom("Hm"); 31]),
    ] {
        let board = BoardCopy {
            seats,
            mutators: Vec::new(),
        };
        let command = night.to(&["P1"], vec![Block::Board { board }]);
        assert_eq!(night.table.rejected(command), Rejection::BadMessage);
    }
}

#[test]
fn unopened_messages_are_one_warning_among_others() {
    let mut night = night();
    night.send(&["P1", "P3"], vec![text("Psst")]);
    let seats = vec![night.table.id("P1"), night.table.id("P3")];
    let warning = Warning::UnopenedMessages { seats };
    match night.table.ask(TELLER, &Command::Advance, &[]) {
        Err(Refusal::Warned(warnings)) => assert_eq!(warnings, std::slice::from_ref(&warning)),
        other => panic!("no warning: {other:?}"),
    }
    // One that was opened in the meantime isn't a reason to ask again.
    night.open(night.ada);
    assert!(
        night
            .table
            .ask(TELLER, &Command::Advance, &[warning])
            .is_ok()
    );
}
