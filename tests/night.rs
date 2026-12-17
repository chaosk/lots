//! Night messages over real connections: who hears of them, what stays after a
//! restart, and who can look back (FR-001, FR-006, FR-014 to FR-016 of
//! specs/004-night-communication).

mod support;

use lots_types::sessions::Told;
use lots_types::sessions::command::{Command, Warning};
use lots_types::sessions::content::Side;
use lots_types::sessions::messages::{Block, BoardCopy, Message, Received};
use lots_types::sessions::view::View;
use support::TestApp;
use support::live::{Live, asking};
use uuid::Uuid;

fn text(text: &str) -> Vec<Block> {
    vec![Block::Text { text: text.into() }]
}

fn send(seats: &[Uuid], blocks: Vec<Block>) -> Command {
    let seats = seats.to_vec();
    Command::SendMessage { seats, blocks }
}

/// Does what only warns, and gives the warnings.
async fn insist(board: &mut Live, command: Command) -> Vec<Warning> {
    match board.ask(&asking(command.clone())).await {
        Told::Accepted { .. } => Vec::new(),
        Told::Warning { warnings, .. } => {
            board.insist(command, warnings.clone()).await;
            warnings
        }
        other => panic!("{command:?} led to {other:?}"),
    }
}

/// The first night, which needs a character for everyone.
async fn begin(board: &mut Live) {
    let characters = ["lampkeeper", "cook", "mapmaker", "bellringer", "saboteur"];
    let characters = characters.map(str::to_string).to_vec();
    insist(board, Command::ChooseCharacters { characters }).await;
    insist(board, Command::Deal).await;
    insist(board, Command::Advance).await;
}

fn messages(view: &View) -> &[Received] {
    match view {
        View::Player(view) => &view.messages,
        _ => &[],
    }
}

async fn quiet(live: &mut Live) {
    while !live.hears_nothing().await {}
}

#[tokio::test(flavor = "multi_thread")]
async fn only_whom_it_is_for_hears_of_a_message() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(5).await;
    let (bo, cy, dee) = (
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
        app.signed_in("Dee").await,
    );
    let (mut bo, mut cy, mut dee) = (
        bo.open(&code).await,
        cy.open(&code).await,
        dee.open(&code).await,
    );
    let (one, two) = (bo.sit("P1").await, cy.sit("P2").await);
    board.rejected(send(&[one], text("Too early"))).await;
    begin(&mut board).await;
    for them in [&mut bo, &mut cy, &mut dee] {
        quiet(them).await;
    }
    let heard = (cy.heard.len(), dee.heard.len());

    board.tell(send(&[one], text("You are safe"))).await;
    bo.sees(|view| !messages(view).is_empty()).await;
    let message = bo.player().messages[0].clone();
    assert_eq!(message.blocks, text("You are safe"));
    assert!(!message.opened);
    // It doesn't say who sent it, or to whom else.
    let told = serde_json::to_string(&message).unwrap();
    assert!(!told.contains("Ada") && !told.contains("sender") && !told.contains("seat"));
    let reply = |message| Command::ReplyToMessage {
        message,
        blocks: vec![Block::Players { seats: vec![two] }],
    };
    bo.tell(reply(message.id)).await;
    board
        .sees(|view| match view {
            View::Storyteller(board) => {
                let delivery = &board.messages[0].deliveries[0];
                delivery.opened_at.is_some() && delivery.replies.len() == 1
            }
            _ => false,
        })
        .await;

    // Neither its sending, its opening nor its answer reached anyone else.
    assert!(cy.hears_nothing().await);
    assert!(dee.hears_nothing().await);
    assert_eq!((cy.heard.len(), dee.heard.len()), heard);
    // An ID that someone learned elsewhere is like one that doesn't exist.
    let theirs = cy.rejected(reply(message.id)).await;
    let nobodys = cy.rejected(reply(Uuid::from_u128(5))).await;
    assert_eq!(theirs, nobodys);

    // Two people who get the same can't tell.
    board.tell(send(&[one, two], text("Pick someone"))).await;
    for them in [&mut bo, &mut cy] {
        let newest = |view: &View| messages(view).last().map(|one| one.blocks.clone());
        them.sees(|view| newest(view) == Some(text("Pick someone")))
            .await;
        assert!(!them.heard.last().unwrap().contains("deliveries"));
    }
    let ids = [&bo, &cy].map(|them| them.player().messages.last().unwrap().id);
    assert_ne!(ids[0], ids[1]);
    assert!(dee.hears_nothing().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn earlier_nights_are_for_those_who_see_the_board() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(5).await;
    let (bo, cy, dee) = (
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
        app.signed_in("Dee").await,
    );
    let (mut player, watching) = (bo.open(&code).await, cy.open(&code).await);
    let one = player.sit("P1").await;
    begin(&mut board).await;
    board.tell(send(&[one], text("First"))).await;
    // It is gone for whoever hasn't read it, which the storyteller hears.
    let warnings = insist(&mut board, Command::Advance).await;
    assert_eq!(warnings, [Warning::UnopenedMessages { seats: vec![one] }]);
    insist(&mut board, Command::Advance).await;
    // A whole board fits too.
    let copy = BoardCopy::of(&board.board.seats, &[]);
    let copy = vec![Block::Board { board: copy }];
    board.tell(send(&[one], copy.clone())).await;
    let here = |view: &View| messages(view).last().map(|one| one.blocks.clone());
    player.sees(|view| here(view).as_ref() == Some(&copy)).await;
    assert_eq!(player.player().messages.len(), 1);
    assert_eq!(
        (board.board.messages.len(), board.board.earlier_messages),
        (1, 1)
    );

    let path = format!("{}/messages", ada.session(&code).await);
    let answer = ada.get(&path).await;
    assert_eq!(answer.status(), 200);
    assert_eq!(answer.headers()["cache-control"], "no-store");
    let earlier: Vec<Message> = answer.json().await.unwrap();
    assert_eq!(earlier.len(), 1);
    assert_eq!((earlier[0].night, &earlier[0].blocks), (1, &text("First")));
    for (who, them) in [("player", &bo), ("spectator", &cy), ("stranger", &dee)] {
        assert_eq!(them.get(&path).await.status(), 404, "{who}");
    }
    drop(watching);

    // Another game starts without them.
    insist(&mut board, Command::StartReveal { winner: Side::Good }).await;
    insist(&mut board, Command::RevealWinner).await;
    insist(&mut board, Command::FinishReveal).await;
    insist(&mut board, Command::StartAnotherGame).await;
    let earlier: Vec<Message> = ada.get(&path).await.json().await.unwrap();
    assert!(earlier.is_empty() && board.board.messages.is_empty());
}
