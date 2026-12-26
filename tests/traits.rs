//! What each kind of viewer receives when traits are in play (007, FR-005).

mod support;

use lots_types::sessions::command::{Command, Says};
use lots_types::sessions::view::View;
use support::TestApp;
use support::live::PACK;

/// User Story 1: a hand in a secret vote reaches the storyteller and the voter,
/// and sends nobody else anything at all.
#[tokio::test(flavor = "multi_thread")]
async fn a_secret_hand_reaches_only_storytellers_and_its_voter() {
    let app = TestApp::start().await;
    let (ada, bo, cy, dee) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
        app.signed_in("Dee").await,
    );
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.play_to_day().await;
    let (mut voter, mut other, mut spectator) = (
        bo.open(&code).await,
        cy.open(&code).await,
        dee.open(&code).await,
    );
    let mine = voter.sit("P1").await;
    other.sit("P2").await;
    let (nominator, nominee) = (board.seat("P3").id, board.seat("P4").id);
    board.tell(Command::Nominate { nominator, nominee }).await;
    let nomination = board.board.votes.last().unwrap().id;
    board
        .tell(Command::SetSecret {
            nomination,
            secret: true,
        })
        .await;
    board
        .tell(Command::StartPointer {
            nomination,
            per_seat_ms: 3_000,
            countdown: false,
        })
        .await;
    board.tell(Command::PausePointer { nomination }).await;
    for one in [&mut voter, &mut other, &mut spectator] {
        while !one.hears_nothing().await {}
    }
    assert!(other.public().votes[0].secret);

    voter
        .tell(Command::RaiseHand {
            raised: true,
            hands: None,
            sign: Default::default(),
        })
        .await;
    assert_eq!(voter.public().votes[0].voters, [mine]);
    assert!(other.hears_nothing().await && spectator.hears_nothing().await);
    assert!(other.public().votes[0].voters.is_empty());
    board
        .sees(|view| match view {
            lots_types::sessions::view::View::Storyteller(board) => {
                board.votes.last().is_some_and(|vote| vote.voters == [mine])
            }
            _ => false,
        })
        .await;
    let id = mine.to_string();
    for text in other.heard.iter().chain(&spectator.heard) {
        assert_eq!(text.len() % 256, 0);
        assert!(!text.contains(&format!("\"voters\":[\"{id}\"")), "{text}");
    }
}

/// User Story 9 (FR-082): the storyteller's token of a character with extra hands
/// changes nothing that its player receives, whether or not their own notes have one.
#[tokio::test(flavor = "multi_thread")]
async fn a_storytellers_token_of_extra_hands_sends_its_player_nothing() {
    let mut pack: serde_json::Value = serde_json::from_str(PACK).unwrap();
    let characters = pack["characters"].as_array_mut().unwrap();
    let cook = characters
        .iter_mut()
        .find(|one| one["id"] == "cook")
        .unwrap();
    cook["special"] = serde_json::json!([{ "type": "vote", "name": "extra-hands", "value": 2 }]);
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let code = ada.start_session_with(&pack.to_string()).await;
    let mut board = ada.open(&code).await;
    board.play_to_day().await;
    let mut player = bo.open(&code).await;
    let seat = player.sit("P1").await;
    board.tell(Command::MarkDeath { seat }).await;
    let token = || Says::Character {
        character: "cook".into(),
        label: "Well fed".into(),
    };
    for noted in [false, true] {
        if noted {
            player
                .tell(Command::AddNote {
                    seat,
                    says: token(),
                    duplicates: true,
                })
                .await;
        }
        while !player.hears_nothing().await {}
        let before = player.player().clone();
        board
            .tell(Command::AddReminder {
                seat,
                says: token(),
                cause: false,
                duplicates: false,
            })
            .await;
        assert!(player.hears_nothing().await, "noted: {noted}");
        assert_eq!(*player.player(), before);
    }
}

/// User Story 3 (FR-033): a pointing vote for one character type reaches those taking part and
/// storytellers. Nobody else receives anything while it starts, arrows change, and
/// it ends.
#[tokio::test(flavor = "multi_thread")]
async fn a_pointing_vote_sends_those_not_taking_part_nothing() {
    let mut pack: serde_json::Value = serde_json::from_str(PACK).unwrap();
    let characters = pack["characters"].as_array_mut().unwrap();
    let saboteur = characters
        .iter_mut()
        .find(|one| one["id"] == "saboteur")
        .unwrap();
    saboteur["special"] =
        serde_json::json!([{ "type": "ability", "name": "pointing", "global": "wrecker" }]);
    let app = TestApp::start().await;
    let (ada, bo, cy, dee) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
        app.signed_in("Dee").await,
    );
    let code = ada.start_session_with(&pack.to_string()).await;
    let mut board = ada.open(&code).await;
    board.play_to_day().await;
    let (mut wrecker, mut other, mut spectator) = (
        bo.open(&code).await,
        cy.open(&code).await,
        dee.open(&code).await,
    );
    let mine = wrecker.sit("P1").await;
    let theirs = other.sit("P2").await;
    for (seat, character) in [(mine, "saboteur"), (theirs, "cook")] {
        let character = Some(character.to_string());
        board.tell(Command::SetCharacter { seat, character }).await;
    }
    for one in [&mut wrecker, &mut other, &mut spectator] {
        while !one.hears_nothing().await {}
    }

    board
        .tell(Command::StartPointing {
            character: "saboteur".into(),
        })
        .await;
    wrecker
        .sees(|view| matches!(view, View::Player(view) if view.public.pointing.is_some()))
        .await;
    assert!(other.hears_nothing().await && spectator.hears_nothing().await);

    wrecker.tell(Command::Point { at: Some(theirs) }).await;
    wrecker
        .sees(|view| match view {
            View::Player(view) => view
                .public
                .pointing
                .as_ref()
                .is_some_and(|one| one.arrows.get(&mine) == Some(&theirs)),
            _ => false,
        })
        .await;
    assert!(other.hears_nothing().await && spectator.hears_nothing().await);

    board.tell(Command::EndPointing).await;
    assert!(other.hears_nothing().await && spectator.hears_nothing().await);
    for text in other.heard.iter().chain(&spectator.heard) {
        assert!(!text.contains("pointing"), "{text}");
    }
}

/// User Story 4 (FR-040): a token of a character whose tokens are public reaches
/// everyone, and adding any other sends players and spectators nothing.
#[tokio::test(flavor = "multi_thread")]
async fn only_a_public_token_reaches_players() {
    let mut pack: serde_json::Value = serde_json::from_str(PACK).unwrap();
    let characters = pack["characters"].as_array_mut().unwrap();
    let ferrier = characters
        .iter_mut()
        .find(|one| one["id"] == "ferrier")
        .unwrap();
    ferrier["special"] = serde_json::json!([{ "type": "reminder", "name": "public" }]);
    let app = TestApp::start().await;
    let (ada, bo, cy) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
    );
    let code = ada.start_session_with(&pack.to_string()).await;
    let mut board = ada.open(&code).await;
    board.play_to_day().await;
    let (mut player, mut spectator) = (bo.open(&code).await, cy.open(&code).await);
    player.sit("P1").await;
    let seat = board.seat("P2").id;
    for one in [&mut player, &mut spectator] {
        while !one.hears_nothing().await {}
    }
    let add = |character: &str, label: &str| Command::AddReminder {
        seat,
        says: Says::Character {
            character: character.into(),
            label: label.into(),
        },
        cause: false,
        duplicates: false,
    };
    board.tell(add("lampkeeper", "Watched")).await;
    assert!(player.hears_nothing().await && spectator.hears_nothing().await);

    board.tell(add("ferrier", "In the boat")).await;
    for one in [&mut player, &mut spectator] {
        let shown = |view: &View| {
            let public = match view {
                View::Player(view) => &view.public,
                View::Spectator(view) => &view.public,
                _ => return false,
            };
            let found = public.seats.iter().find(|one| one.id == seat);
            let reminders = found.map(|one| one.reminders.clone()).unwrap_or_default();
            reminders.len() == 1
                && matches!(&reminders[0].says, Says::Character { label, .. } if label == "In the boat")
        };
        one.sees(shown).await;
        for text in &one.heard {
            assert!(!text.contains("Watched"), "{text}");
        }
    }
}
