//! What people write, and who receives it (User Story 8, FR-036, FR-037, FR-052
//! to FR-057), and how storytellers like their votes (FR-017).

mod support;

use jiff::SignedDuration;
use lots_types::ErrorCode;
use lots_types::sessions::command::{Command, Warning};
use lots_types::sessions::view::View;
use lots_types::sessions::{NewMessage, ONLY_BESIDE, Preferences, Said, Talk, Told, VoteSettings};
use serde_json::json;
use support::live::Live;
use support::{TestApp, error, refused};
use uuid::Uuid;

/// Writes where spectators and storytellers talk.
async fn say(live: &mut Live, text: &str) -> Told {
    say_to(live, Talk::Spectators, text).await
}

async fn say_to(live: &mut Live, to: Talk, text: &str) -> Told {
    say_again(live, Uuid::now_v7(), to, text).await
}

async fn say_again(live: &mut Live, id: Uuid, to: Talk, text: &str) -> Told {
    let text = text.into();
    let said = Said::Chat(NewMessage { id, to, text });
    live.send_text(&serde_json::to_string(&said).unwrap()).await;
    loop {
        match live.next().await.unwrap() {
            Told::View { .. } | Told::Changes { .. } | Told::Chat { .. } | Told::Passed { .. } => {}
            answer => return answer,
        }
    }
}

fn texts(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| one.to_string()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn spectators_and_storytellers_talk_and_players_hear_nothing() {
    let app = TestApp::start().await;
    let (ada, bo, cy, dee) = (
        app.signed_in("Ada").await,
        app.signed_in("Bo").await,
        app.signed_in("Cy").await,
        app.signed_in("Dee").await,
    );
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(2).await;
    let mut player = bo.open(&code).await;
    let mut spectator = cy.open(&code).await;
    player.sit("P1").await;
    while !player.hears_nothing().await {}
    let silent = player.heard.len();

    assert!(matches!(
        say(&mut spectator, " Who is it? ").await,
        Told::Accepted { .. }
    ));
    assert_eq!(board.hears().await, (false, texts(&["Who is it?"])));
    assert!(matches!(
        say(&mut board, "Not telling").await,
        Told::Accepted { .. }
    ));
    assert_eq!(spectator.hears().await.1, ["Who is it?"]);
    assert_eq!(spectator.hears().await.1, ["Not telling"]);
    let answer = say(&mut player, "Hello?").await;
    assert!(matches!(answer, Told::Rejected { .. }));
    assert!(spectator.hears_nothing().await);
    assert!(player.hears_nothing().await);
    assert_eq!(player.heard.len(), silent + 1, "only the refusal");

    // Whoever comes later reads the last five minutes, storytellers everything.
    app.advance(SignedDuration::from_mins(4));
    say(&mut spectator, "Still here").await;
    app.advance(SignedDuration::from_mins(2));
    let mut late = dee.open(&code).await;
    assert_eq!(late.hears().await, (true, texts(&["Still here"])));
    let mut tablet = ada.open(&code).await;
    assert_eq!(
        tablet.hears().await.1,
        ["Who is it?", "Not telling", "Still here"]
    );
    // Leaving a seat opens it, and sitting down closes it.
    player.tell(Command::LeaveSeat).await;
    while player.hears().await.1 != ["Still here"] {}
    late.sit("P2").await;
    say(&mut spectator, "Good luck").await;
    assert!(late.heard.iter().all(|text| !text.contains("Good luck")));
    while !late.hears_nothing().await {}
    assert!(late.heard.iter().all(|text| !text.contains("Good luck")));
}

/// Everything that was said to someone, as they see it.
fn all_said(live: &Live) -> Vec<(Talk, String, String)> {
    let told = live.heard.iter();
    let told = told.map(|text| serde_json::from_str(text).unwrap());
    let mut all = Vec::new();
    for told in told {
        if let Told::Chat { afresh, messages } = told {
            if afresh {
                all.clear();
            }
            let messages = messages.into_iter();
            all.extend(messages.map(|one| (one.talk, one.name, one.text)));
        }
    }
    all
}

fn passed(live: &Live) -> Vec<(Uuid, Uuid, u32)> {
    let told = live.heard.iter();
    let told = told.filter_map(|text| match serde_json::from_str(text).unwrap() {
        Told::Passed { from, to, length } => Some((from, to, length)),
        _ => None,
    });
    told.collect()
}

fn mentions(live: &Live, text: &str) -> bool {
    live.heard.iter().any(|heard| heard.contains(text))
}

#[tokio::test(flavor = "multi_thread")]
async fn players_write_to_everyone_to_storytellers_and_to_each_other() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(5).await;
    let (bo, bo_id) = app.member("Bo", "bo@example.com").await;
    let (cy, cy_id) = app.member("Cy", "cy@example.com").await;
    let (dee, dee_id) = app.member("Dee", "dee@example.com").await;
    let (mut bo, mut cy, mut dee) = (
        bo.open(&code).await,
        cy.open(&code).await,
        dee.open(&code).await,
    );
    let (one, two) = (bo.sit("P1").await, cy.sit("P2").await);
    dee.sit("P4").await;
    let (eli, eli_id) = app.member("Eli", "eli@example.com").await;
    let mut spectator = eli.open(&code).await;
    // Everyone who plays, wherever they sit.
    for (live, others) in [(&mut bo, [cy_id, dee_id]), (&mut dee, [bo_id, cy_id])] {
        live.sees(|view| matches!(view, View::Player(view) if view.fellows.len() == 2))
            .await;
        let fellows = live.player().fellows.iter().map(|one| one.person);
        assert_eq!(fellows.collect::<Vec<_>>(), others);
    }

    let accepted = |told| assert!(matches!(told, Told::Accepted { .. }), "{told:?}");
    let refused = |told| assert!(matches!(told, Told::Rejected { .. }), "{told:?}");
    let with = |person| Talk::Player { person };
    let ada_id = bo.public().storytellers[0].id;
    let teller = Talk::Teller { person: ada_id };
    accepted(say_to(&mut bo, Talk::Everyone, "Hello all").await);
    accepted(say_to(&mut bo, with(cy_id), "Just us two").await);
    accepted(say_to(&mut bo, teller, "A question").await);
    accepted(say_to(&mut board, with(bo_id), "An answer").await);
    refused(say_to(&mut bo, with(eli_id), "Psst").await);
    refused(say_to(&mut bo, with(bo_id), "Psst").await);
    refused(say_to(&mut spectator, Talk::Everyone, "Psst").await);
    refused(say_to(&mut spectator, teller, "Psst").await);
    refused(say_to(&mut spectator, with(bo_id), "Psst").await);
    refused(say_to(&mut board, teller, "Psst").await);
    let between = Talk::Between {
        one: bo_id.min(cy_id),
        other: bo_id.max(cy_id),
    };
    for live in [&mut board, &mut bo, &mut dee] {
        refused(say_to(live, between, "Psst").await);
    }
    for live in [&mut board, &mut bo, &mut cy, &mut dee, &mut spectator] {
        while !live.hears_nothing().await {}
        assert!(!mentions(live, "Psst"));
    }

    let line = |talk, name: &str, text: &str| (talk, name.to_string(), text.to_string());
    let all = line(Talk::Everyone, "Bo", "Hello all");
    let now = |all: &(Talk, String, String)| vec![all.clone()];
    assert_eq!(all_said(&dee), now(&all));
    assert_eq!(all_said(&spectator), now(&all));
    let direct = [all.clone(), line(with(bo_id), "Bo", "Just us two")];
    assert_eq!(all_said(&cy), direct);
    let own = [
        all.clone(),
        line(with(cy_id), "Bo", "Just us two"),
        line(teller, "Bo", "A question"),
        line(teller, "Ada", "An answer"),
    ];
    assert_eq!(all_said(&bo), own);
    let asked = [
        all.clone(),
        line(between, "Bo", "Just us two"),
        line(with(bo_id), "Bo", "A question"),
        line(with(bo_id), "Ada", "An answer"),
    ];
    assert_eq!(all_said(&board), asked);
    // Everyone sees that the two passed something, and nothing about the rest.
    for live in [&board, &bo, &cy, &dee, &spectator] {
        assert_eq!(passed(live), [(one, two, 11)]);
    }

    // It is the same for whoever comes back, and whoever comes after someone
    // else in a seat gets none of it.
    let app_bo = all_said(&bo);
    for (one, hoped) in [(&ada, asked.to_vec()), (&eli, now(&all))] {
        let mut again = one.open(&code).await;
        while !again.hears_nothing().await {}
        assert_eq!(all_said(&again), hoped);
    }
    assert_eq!(app_bo.len(), 4);
    cy.tell(Command::LeaveSeat).await;
    while !cy.hears_nothing().await {}
    assert_eq!(all_said(&cy), now(&all));
    // The seat still has the name of whoever left it.
    spectator.sit("Cy").await;
    while !spectator.hears_nothing().await {}
    assert_eq!(all_said(&spectator), now(&all));
    assert!(!mentions(&spectator, "Just us two"));
    refused(say_to(&mut bo, with(cy_id), "Are you there?").await);

    // After five minutes only storytellers still have theirs.
    app.advance(SignedDuration::from_mins(6));
    let mut again = ada.open(&code).await;
    while !again.hears_nothing().await {}
    assert_eq!(all_said(&again), asked);
    // The nearest players are beside, past empty seats.
    accepted(say_to(&mut dee, with(bo_id), "Over here").await);
    while !bo.hears_nothing().await {}
    assert!(mentions(&bo, "Over here"));
    let mut again = eli.open(&code).await;
    while !again.hears_nothing().await {}
    assert!(all_said(&again).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn players_write_only_to_those_beside_them() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(5).await;
    let mut people = Vec::new();
    for (number, name) in ["Bo", "Cy", "Dee", "Eve", "Fay"].into_iter().enumerate() {
        let (member, id) = app
            .member(name, &format!("{}@example.com", name.to_lowercase()))
            .await;
        let mut live = member.open(&code).await;
        live.sit(&format!("P{}", number + 1)).await;
        people.push((live, id));
    }
    let ids: Vec<Uuid> = people.iter().map(|(_, id)| *id).collect();
    let [(bo, _), (cy, _), (dee, _), (eve, _), (fay, _)] = &mut people[..] else {
        unreachable!()
    };
    let beside = |live: &Live| -> Vec<Uuid> {
        let fellows = live.player().fellows.iter();
        fellows
            .filter(|one| one.beside)
            .map(|one| one.person)
            .collect()
    };
    dee.sees(|view| matches!(view, View::Player(view) if view.fellows.len() == 4))
        .await;
    assert_eq!(beside(dee), [ids[1], ids[3]]);
    bo.sees(|view| matches!(view, View::Player(view) if view.fellows.len() == 4))
        .await;
    // The circle has no ends.
    assert_eq!(beside(bo), [ids[1], ids[4]]);

    let with = |person| Talk::Player { person };
    let accepted = |told| assert!(matches!(told, Told::Accepted { .. }), "{told:?}");
    assert!(matches!(
        say_to(dee, with(ids[3]), "Next door").await,
        Told::Accepted { .. }
    ));
    let told = say_to(dee, with(ids[0]), "Far away").await;
    let Told::Rejected { reason, .. } = told else {
        panic!("{told:?}")
    };
    assert_eq!(reason, ONLY_BESIDE);
    for live in [
        &mut board, &mut *bo, &mut *cy, &mut *dee, &mut *eve, &mut *fay,
    ] {
        while !live.hears_nothing().await {}
        assert!(!mentions(live, "Far away"));
    }
    let (three, four) = (board.seat("Dee").id, board.seat("Eve").id);
    for live in [&board, &*bo, &*cy, &*eve, &*fay] {
        assert_eq!(passed(live), [(three, four, 9)]);
    }
    assert!(mentions(eve, "Next door"));
    assert!(!mentions(cy, "Next door"));

    // Neighbours follow the seats.
    let (one, four) = (board.seat("Bo").id, board.seat("Eve").id);
    board.tell(Command::SwapSeats { seats: [one, four] }).await;
    dee.sees(|view| {
        let View::Player(view) = view else {
            return false;
        };
        let beside = view.fellows.iter().filter(|one| one.beside);
        beside.map(|one| one.person).collect::<Vec<_>>() == [ids[1], ids[0]]
    })
    .await;
    let told = say_to(dee, with(ids[3]), "Still there?").await;
    assert!(matches!(told, Told::Rejected { .. }), "{told:?}");
    accepted(say_to(dee, with(ids[0]), "Hello neighbour").await);
    while !bo.hears_nothing().await {}
    assert!(mentions(bo, "Hello neighbour"));
    // Storytellers and everyone are not limited.
    let teller = Talk::Teller {
        person: bo.public().storytellers[0].id,
    };
    accepted(say_to(bo, teller, "A question").await);
    accepted(say_to(fay, Talk::Everyone, "Hello all").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_storyteller_talks_with_each_person_alone() {
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.seat_players(5).await;
    let (bo, bo_id) = app.member("Bo", "bo@example.com").await;
    let mut bo = bo.open(&code).await;
    bo.sit("P1").await;
    let (oak, oak_id) = app.member("Oak", "oak@example.com").await;
    let mut oak = oak.open(&code).await;
    board.tell(Command::Invite { person: oak_id }).await;
    oak.sees(|view| matches!(view, View::Spectator(view) if view.invited))
        .await;
    oak.tell(Command::AnswerInvitation { accept: true }).await;
    bo.sees(|view| matches!(view, View::Player(view) if view.public.storytellers.len() == 2))
        .await;
    let ada_id = bo.public().storytellers.iter().find(|one| one.id != oak_id);
    let ada_id = ada_id.expect("Ada still tells").id;

    let accepted = |told| assert!(matches!(told, Told::Accepted { .. }), "{told:?}");
    let refused = |told| assert!(matches!(told, Told::Rejected { .. }), "{told:?}");
    accepted(say_to(&mut bo, Talk::Teller { person: ada_id }, "For Ada").await);
    accepted(say_to(&mut bo, Talk::Teller { person: oak_id }, "For Oak").await);
    accepted(say_to(&mut board, Talk::Teller { person: oak_id }, "Between us").await);
    refused(say_to(&mut oak, Talk::Teller { person: oak_id }, "Myself").await);
    for live in [&mut board, &mut bo, &mut oak] {
        while !live.hears_nothing().await {}
    }

    let line = |talk, name: &str, text: &str| (talk, name.to_string(), text.to_string());
    let ada_heard = [
        line(Talk::Player { person: bo_id }, "Bo", "For Ada"),
        line(Talk::Teller { person: oak_id }, "Ada", "Between us"),
    ];
    assert_eq!(all_said(&board), ada_heard);
    let oak_heard = [
        line(Talk::Player { person: bo_id }, "Bo", "For Oak"),
        line(Talk::Teller { person: ada_id }, "Ada", "Between us"),
    ];
    assert_eq!(all_said(&oak), oak_heard);
    let bo_heard = [
        line(Talk::Teller { person: ada_id }, "Bo", "For Ada"),
        line(Talk::Teller { person: oak_id }, "Bo", "For Oak"),
    ];
    assert_eq!(all_said(&bo), bo_heard);
    // Whoever comes back has the same.
    let mut again = ada.open(&code).await;
    while !again.hears_nothing().await {}
    assert_eq!(all_said(&again), ada_heard);
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_are_limited_and_end_with_the_game() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let code = ada.start_session().await;
    let mut board = ada.open(&code).await;
    board.play_to_day().await;
    let mut there = bo.open(&code).await;
    for bad in ["", "   ", "a\u{7}b", &"x".repeat(501)] {
        assert!(matches!(say(&mut there, bad).await, Told::Rejected { .. }));
    }
    // One sent twice counts once.
    let id = Uuid::now_v7();
    for _ in 0..2 {
        let answer = say_again(&mut there, id, Talk::Spectators, &"\u{e9}".repeat(500)).await;
        assert!(matches!(answer, Told::Accepted { .. }));
    }
    assert_eq!(board.hears().await.1.len(), 1);
    for _ in 0..7 {
        assert!(matches!(say(&mut there, "Hm").await, Told::Accepted { .. }));
    }
    let answer = say(&mut there, "Hm").await;
    assert!(matches!(answer, Told::Rejected { reason, .. } if reason.contains("Wait")));
    app.advance(SignedDuration::from_secs(16));
    assert!(matches!(say(&mut there, "Hm").await, Told::Accepted { .. }));

    board
        .insist(Command::StartAnotherGame, vec![Warning::ClearsGame])
        .await;
    there
        .sees(|view| matches!(view, View::Spectator(view) if view.public.number == 2))
        .await;
    while there.hears().await != (true, Vec::new()) {}
    let mut again = ada.open(&code).await;
    assert!(again.hears_nothing().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn vote_settings_stay_with_the_account() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let path = "/api/me/vote-settings";
    let show = async |one: &support::Browser| -> VoteSettings {
        one.get(path).await.json().await.unwrap()
    };
    assert_eq!(show(&ada).await, VoteSettings::default());
    let slower = VoteSettings {
        per_seat_ms: 1_500,
        countdown: false,
    };
    assert_eq!(ada.patch(path, &slower).await.status(), 200);
    assert_eq!(show(&ada).await, slower);
    assert_eq!(show(&bo).await, VoteSettings::default());
    for bad in [json!({ "perSeatMs": 100, "countdown": true }), json!({})] {
        refused(
            422,
            ErrorCode::InvalidRequest,
            error(ada.patch(path, &bad).await).await,
        );
    }
    assert_eq!(show(&ada).await, slower);
}

#[tokio::test(flavor = "multi_thread")]
async fn preferences_stay_with_the_account() {
    let app = TestApp::start().await;
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let path = "/api/me/preferences";
    let show = async |one: &support::Browser| -> Option<Preferences> {
        one.get(path).await.json().await.unwrap()
    };
    assert_eq!(show(&ada).await, None);
    let chosen = Preferences {
        night_numbers: true,
        duplicate_reminders: true,
        show_bluffs: true,
        hotkeys: false,
        key_hints: false,
        keys: [("hand".to_string(), Some("H".to_string()))].into(),
    };
    assert_eq!(ada.patch(path, &chosen).await.status(), 200);
    assert_eq!(show(&ada).await, Some(chosen.clone()));
    assert_eq!(show(&bo).await, None);
    let long = "K".repeat(Preferences::LONGEST_NAME + 1);
    let many: serde_json::Map<_, _> = (0..=Preferences::MOST_KEYS)
        .map(|n| (format!("k{n}"), json!("K")))
        .collect();
    for bad in [
        json!({ "keys": { "hand": long } }),
        json!({ "keys": many }),
        json!("no"),
    ] {
        refused(
            422,
            ErrorCode::InvalidRequest,
            error(ada.patch(path, &bad).await).await,
        );
    }
    assert_eq!(show(&ada).await, Some(chosen));
}
