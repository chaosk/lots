//! What really arrives while only hidden things change (FR-007, FR-010,
//! SC-002).

mod support;

use lots_types::sessions::command::{Command, Says, StepKey, Warning};
use lots_types::sessions::content::Side;
use lots_types::sessions::view::View;
use support::TestApp;
use support::live::Live;

/// Everything a storyteller can change that others may not notice.
async fn change_hidden_things(board: &mut Live) {
    let [one, two] = [0, 1].map(|at| board.board.seats[at].id);
    for command in [
        Command::SetCharacter {
            seat: one,
            character: Some("cook".into()),
        },
        Command::SetAlignment {
            seat: one,
            alignment: Some(Side::Evil),
        },
        Command::AddMarker {
            seat: two,
            says: Says::Custom {
                text: "secret".into(),
            },
        },
        Command::MarkDeath { seat: two },
        Command::Unmark { seat: two },
    ] {
        board.tell(command).await;
    }
    let character = "cook".to_string();
    let bluffs = Command::SetBluffs {
        characters: vec![character.clone()],
    };
    board
        .insist(bluffs, vec![Warning::BluffInPlay { character }])
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn hidden_changes_reach_nobody_else() {
    let app = TestApp::start().await;
    let (ada, bo, cy) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
    );
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(8).await;
    let (mut player, mut spectator) = (bo.open(&code).await, cy.open(&code).await);
    player.sit("P1").await;
    assert!(spectator.next().await.is_ok());

    let characters = [
        "lampkeeper",
        "cook",
        "mapmaker",
        "bellringer",
        "ferrier",
        "netmender",
        "saboteur",
        "fogsinger",
    ];
    board
        .tell(Command::ChooseCharacters {
            characters: characters.map(str::to_string).to_vec(),
        })
        .await;
    board.tell(Command::Deal).await;
    assert!(player.hears_nothing().await && spectator.hears_nothing().await);

    board.tell(Command::SendCharacters).await;
    player
        .sees(|view| matches!(view, View::Player(view) if view.own.character.is_some()))
        .await;
    assert!(spectator.hears_nothing().await);

    board.tell(Command::Advance).await;
    for one in [&mut player, &mut spectator] {
        assert!(one.next().await.is_ok());
    }
    change_hidden_things(&mut board).await;
    let step = StepKey {
        id: board.board.night[0].step.id.clone(),
        seat: board.board.night[0].step.seat,
    };
    board.tell(Command::TickStep { step, done: true }).await;
    assert!(player.hears_nothing().await && spectator.hears_nothing().await);

    // Nothing anyone heard names a character but the player's own, and no
    // length gives away more than a step of 256.
    let own = player.player().own.character.clone().unwrap();
    for text in player.heard.iter().chain(&spectator.heard) {
        assert_eq!(text.len() % 256, 0);
        for character in characters.iter().filter(|one| **one != own) {
            assert!(!text.contains(character), "{character} in {text}");
        }
        assert!(!text.contains("secret") && !text.contains("unannounced"));
    }
    assert!(spectator.heard.iter().all(|text| !text.contains(&own)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_private_note_reaches_only_its_writers_devices() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(3).await;
    let (mut phone, mut laptop) = (bo.open(&code).await, bo.open(&code).await);
    let seat = phone.sit("P1").await;
    let said = || Says::Custom {
        text: "lies a lot".into(),
    };
    laptop.next().await.unwrap();
    while !board.hears_nothing().await {}
    phone.tell(Command::AddNote { seat, says: said() }).await;
    laptop.next().await.unwrap();
    assert_eq!(laptop.player().own.suspicions[&seat].notes[0].says, said());
    assert!(board.hears_nothing().await);
    assert!(board.heard.iter().all(|text| !text.contains("lies a lot")));
}
