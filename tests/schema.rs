//! diesel's description of the tables matches the migrations.

mod support;

use diesel::QueryableByName;
use diesel::sql_types::Text;
use diesel_async::RunQueryDsl;
use lots_types::sessions::command::Command;
use lots_types::sessions::view::View;
use support::live::Live;
use support::{Browser, TestApp};
use uuid::Uuid;

#[derive(QueryableByName)]
struct Column {
    #[diesel(sql_type = Text)]
    described: String,
}

#[tokio::test(flavor = "multi_thread")]
async fn every_described_column_exists_with_its_type() {
    let app = support::TestApp::start().await;
    let rows: Vec<Column> = diesel::sql_query(
        "SELECT table_name || '.' || column_name || ' ' ||
                CASE udt_name WHEN 'int4' THEN 'Int4' WHEN '_uuid' THEN 'Array<Uuid>' ELSE initcap(udt_name) END ||
                CASE is_nullable WHEN 'YES' THEN '?' ELSE '' END AS described
           FROM information_schema.columns WHERE table_schema = current_schema()",
    )
    .load(&mut app.db().await)
    .await
    .unwrap();
    let real: Vec<&str> = rows.iter().map(|row| row.described.as_str()).collect();

    let mut table = "";
    let mut checked = 0;
    for line in include_str!("../src/schema.rs").lines().map(str::trim) {
        if let Some((name, _)) = line.split_once(" (").filter(|_| line.ends_with(") {")) {
            table = name;
        } else if let Some((column, kind)) = line.trim_end_matches(',').split_once(" -> ")
            && !line.starts_with("diesel::")
        {
            let (kind, optional) = match kind.strip_prefix("Nullable<") {
                Some(inner) => (inner.trim_end_matches('>'), "?"),
                None => (kind, ""),
            };
            let expected = format!("{table}.{column} {kind}{optional}");
            assert!(
                real.contains(&expected.as_str()),
                "{expected} is not in {real:?}"
            );
            checked += 1;
        }
    }
    assert!(checked > 40, "read only {checked} columns");
}

#[tokio::test(flavor = "multi_thread")]
async fn sessions_from_before_there_were_people_still_open() {
    use diesel_async::SimpleAsyncConnection;
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    board.play_to_day().await;
    let mut before = board.board.clone();
    // Games weren't counted yet.
    before.number = 1;
    board.leave().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut db = app.db().await;
    for step in [
        include_str!("../migrations/20270101090000_votes/down.sql"),
        include_str!("../migrations/20261231090000_character_types/down.sql"),
        include_str!("../migrations/20261227090000_night_messages/down.sql"),
        include_str!("../migrations/20261222090000_texts/down.sql"),
        include_str!("../migrations/20261221090000_sessions/down.sql"),
        include_str!("../migrations/20261220090000_people/down.sql"),
        include_str!("../migrations/20261220090000_people/up.sql"),
        include_str!("../migrations/20261221090000_sessions/up.sql"),
        include_str!("../migrations/20261222090000_texts/up.sql"),
        include_str!("../migrations/20261227090000_night_messages/up.sql"),
        include_str!("../migrations/20261231090000_character_types/up.sql"),
        include_str!("../migrations/20270101090000_votes/up.sql"),
    ] {
        db.batch_execute(step).await.unwrap();
    }
    let board = ada.open(&session).await;
    assert_eq!(board.board, before);
    assert!(board.board.managing.as_ref().unwrap().owner);
}

/// Before format 4, night messages were in the rest of the state.
#[tokio::test(flavor = "multi_thread")]
async fn night_messages_from_before_they_were_apart_still_open() {
    use diesel_async::SimpleAsyncConnection;
    use lots_types::sessions::messages::Block;
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    board.seat_players(8).await;
    let bo = app.signed_in("Bo").await;
    let mut bo = bo.open(&session).await;
    let seats = vec![bo.sit("P1").await];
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
    board.tell(Command::Advance).await;
    let blocks = vec![Block::Text {
        text: "Kept apart".into(),
    }];
    board.tell(Command::SendMessage { seats, blocks }).await;
    let before = board.board.clone();
    assert_eq!(before.messages.len(), 1);
    board.leave().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut db = app.db().await;
    for step in [
        include_str!("../migrations/20270101090000_votes/down.sql"),
        include_str!("../migrations/20261231090000_character_types/down.sql"),
        include_str!("../migrations/20261227090000_night_messages/down.sql"),
    ] {
        db.batch_execute(step).await.unwrap();
    }
    let found: Column =
        diesel::sql_query("SELECT format_version || ' ' || state AS described FROM sessions")
            .get_result(&mut db)
            .await
            .unwrap();
    assert!(found.described.starts_with("3 "), "{}", found.described);
    assert!(found.described.contains("Kept apart"));
    for step in [
        include_str!("../migrations/20261227090000_night_messages/up.sql"),
        include_str!("../migrations/20261231090000_character_types/up.sql"),
        include_str!("../migrations/20270101090000_votes/up.sql"),
    ] {
        db.batch_execute(step).await.unwrap();
    }
    let board = ada.open(&session).await;
    assert_eq!(board.board, before);
}

/// Before format version 2, rules packs called character types teams, and before
/// format 5, so did a session's pointing votes.
#[tokio::test(flavor = "multi_thread")]
async fn packs_and_sessions_from_before_character_types_still_open() {
    use diesel_async::SimpleAsyncConnection;
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let board = ada.open(&session).await;
    let before = board.board.clone();
    board.leave().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut db = app.db().await;
    let saved = "SELECT string_agg(format_version || ' ' || body, ' ') AS described
        FROM sessions JOIN content ON hash = pack_hash";
    for step in [
        include_str!("../migrations/20270101090000_votes/down.sql"),
        include_str!("../migrations/20261231090000_character_types/down.sql"),
    ] {
        db.batch_execute(step).await.unwrap();
    }
    let found: Column = diesel::sql_query(saved).get_result(&mut db).await.unwrap();
    assert!(found.described.starts_with("4 "), "{}", found.described);
    assert!(found.described.contains(r#""teams": ["#));
    assert!(!found.described.contains("characterType"));
    for step in [
        include_str!("../migrations/20261231090000_character_types/up.sql"),
        include_str!("../migrations/20270101090000_votes/up.sql"),
    ] {
        db.batch_execute(step).await.unwrap();
    }
    let found: Column = diesel::sql_query(saved).get_result(&mut db).await.unwrap();
    assert!(found.described.starts_with("6 "), "{}", found.described);
    assert!(
        !found.described.contains(r#""team""#),
        "{}",
        found.described
    );
    // As it was imported, so its text is the example's again.
    let example = include_str!("../content/example/lighthouse.pack.json");
    assert!(
        found.described.ends_with(example),
        "the pack's text changed"
    );
    let board = ada.open(&session).await;
    assert_eq!(board.board, before);
    let packs: serde_json::Value = ada.get("/api/packs").await.json().await.unwrap();
    let pack = &packs[0]["id"].as_str().unwrap();
    let details: serde_json::Value = ada
        .get(&format!("/api/packs/{pack}"))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(details["problems"], serde_json::json!([]));
}

/// An older LOTS can still be running while a deploy goes on, and write its own
/// format after the migrations. Nothing it wrote is lost.
#[tokio::test(flavor = "multi_thread")]
async fn what_an_older_lots_wrote_after_the_migrations_still_opens() {
    use diesel_async::SimpleAsyncConnection;
    use lots_types::sessions::messages::Block;
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    board.seat_players(8).await;
    let bo = app.signed_in("Bo").await;
    let mut bo = bo.open(&session).await;
    let seats = vec![bo.sit("P1").await];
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
    board.tell(Command::Advance).await;
    let blocks = vec![Block::Text {
        text: "Kept apart".into(),
    }];
    board.tell(Command::SendMessage { seats, blocks }).await;
    let before = board.board.clone();
    assert_eq!(before.messages.len(), 1);
    board.leave().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut db = app.db().await;
    db.batch_execute(
        "UPDATE sessions SET format_version = 3, night_messages = '[]',
            state = (state::jsonb || jsonb_build_object('messages', night_messages::jsonb))::text",
    )
    .await
    .unwrap();
    let mut board = ada.open(&session).await;
    assert_eq!(board.board, before);
    // Saved in the format of today, with the night messages beside the rest.
    board.tell(Command::AddEmptySeat).await;
    board.leave().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let found: Column = diesel::sql_query(
        "SELECT format_version || ' ' || night_messages AS described FROM sessions",
    )
    .get_result(&mut db)
    .await
    .unwrap();
    assert!(found.described.starts_with("6 ["), "{}", found.described);
    assert!(found.described.contains("Kept apart"));
    let board = ada.open(&session).await;
    assert_eq!(board.board.messages, before.messages);
}

/// A session with a nomination, and a hand raised for it.
struct Raised {
    session: String,
    ada: Browser,
    bo: Browser,
    board: Live,
    there: Live,
    /// Whose hand it is.
    one: Uuid,
}

async fn hand_raised(app: &TestApp) -> Raised {
    let (ada, bo) = (app.signed_in("Ada").await, app.signed_in("Bo").await);
    let session = ada.start_session().await;
    let mut board = ada.open(&session).await;
    board.play_to_day().await;
    let mut there = bo.open(&session).await;
    there.sit("P1").await;
    let [one, two] = [0, 1].map(|at| board.board.seats[at].id);
    let nominate = Command::Nominate {
        nominator: one,
        nominee: two,
    };
    board.tell(nominate).await;
    there.tell(raise(true)).await;
    board
        .sees(|view| matches!(view, View::Storyteller(board) if board.votes[0].voters == [one]))
        .await;
    Raised {
        session,
        ada,
        bo,
        board,
        there,
        one,
    }
}

fn raise(raised: bool) -> Command {
    Command::RaiseHand {
        raised,
        hands: None,
        sign: Default::default(),
    }
}

/// Without spaces, which Postgres adds where it writes JSON.
async fn described(db: &mut lots::store::Connection, query: &str) -> String {
    let found: Column = diesel::sql_query(query).get_result(db).await.unwrap();
    found.described.replace(' ', "")
}

/// Before format 6, votes were in the rest of the state.
#[tokio::test(flavor = "multi_thread")]
async fn votes_from_before_they_were_apart_still_open() {
    use diesel_async::SimpleAsyncConnection;
    let app = TestApp::start().await;
    let Raised {
        session,
        ada,
        board,
        there,
        one,
        ..
    } = hand_raised(&app).await;
    let before = board.board.votes.clone();
    board.leave().await;
    there.leave().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut db = app.db().await;
    let votes = "SELECT format_version || ' ' || votes AS described FROM sessions";
    let state = "SELECT format_version || ' ' || state AS described FROM sessions";
    let voted = format!(r#""voters":["{one}"]"#);
    assert!(described(&mut db, votes).await.contains(&voted));
    let down = include_str!("../migrations/20270101090000_votes/down.sql");
    db.batch_execute(down).await.unwrap();
    let found = described(&mut db, state).await;
    assert!(found.starts_with('5'), "{found}");
    assert!(found.contains(&voted), "{found}");
    let up = include_str!("../migrations/20270101090000_votes/up.sql");
    db.batch_execute(up).await.unwrap();
    let found = described(&mut db, votes).await;
    assert!(found.starts_with('6'), "{found}");
    assert!(found.contains(&voted), "{found}");
    let found = described(&mut db, state).await;
    assert!(found.contains(r#""nominations":[]"#), "{found}");
    let board = ada.open(&session).await;
    assert_eq!(board.board.votes, before);
}

/// A raised hand writes the votes alone. The rest of the session is written
/// when it changes, and when an older LOTS wrote the votes in it.
#[tokio::test(flavor = "multi_thread")]
async fn a_raised_hand_writes_only_the_votes() {
    use diesel_async::SimpleAsyncConnection;
    let app = TestApp::start().await;
    let Raised {
        session,
        ada,
        bo,
        mut board,
        mut there,
        one,
    } = hand_raised(&app).await;
    let mut db = app.db().await;
    // Still the same state, but anything that writes it again loses the mark.
    db.batch_execute("UPDATE sessions SET state = state || '\n'")
        .await
        .unwrap();
    let state = "SELECT format_version || ' ' || state AS described FROM sessions";
    let votes = "SELECT format_version || ' ' || votes AS described FROM sessions";
    there.tell(raise(false)).await;
    board
        .sees(|view| matches!(view, View::Storyteller(board) if board.votes[0].voters.is_empty()))
        .await;
    assert!(described(&mut db, state).await.ends_with('\n'));
    assert!(described(&mut db, votes).await.contains(r#""voters":[]"#));
    board.tell(Command::StartTimer { seconds: 60 }).await;
    assert!(!described(&mut db, state).await.ends_with('\n'));

    // An older LOTS writes the votes in the state, and leaves the column as it was.
    there.tell(raise(true)).await;
    board
        .sees(|view| matches!(view, View::Storyteller(board) if board.votes[0].voters == [one]))
        .await;
    board.leave().await;
    there.leave().await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let older = r#"UPDATE sessions SET format_version = 5,
        state = jsonb_set(state::jsonb, '{game}', (state::jsonb -> 'game') || votes::jsonb)::text,
        votes = '{"nominations":[],"hands":[]}'"#;
    db.batch_execute(older).await.unwrap();
    let mut board = ada.open(&session).await;
    assert_eq!(board.board.votes[0].voters, [one]);
    let mut there = bo.open(&session).await;
    there.tell(raise(false)).await;
    board
        .sees(|view| matches!(view, View::Storyteller(board) if board.votes[0].voters.is_empty()))
        .await;
    let found = described(&mut db, state).await;
    assert!(found.starts_with('6'), "{found}");
    assert!(found.contains(r#""nominations":[]"#), "{found}");
    assert!(described(&mut db, votes).await.contains(r#""voters":[]"#));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_newest_migrations_can_be_taken_back() {
    use diesel_async::SimpleAsyncConnection;
    let app = TestApp::start().await;
    let ada = app.signed_in("Ada").await;
    let session = ada.start_session().await;
    let mut db = app.db().await;
    let names = "SELECT string_agg(name, ' ' ORDER BY name) AS described FROM (
            SELECT conname::text AS name FROM pg_constraint
             WHERE connamespace = current_schema()::regnamespace
            UNION SELECT indexname::text FROM pg_indexes WHERE schemaname = current_schema()
            UNION SELECT tgname::text FROM pg_trigger WHERE NOT tgisinternal
               AND tgrelid IN (SELECT oid FROM pg_class WHERE relnamespace = current_schema()::regnamespace)
        ) AS all_names";
    let mut seen = Vec::new();
    let old_message = "INSERT INTO spectator_messages
        SELECT gen_random_uuid(), id, owner_id, 'From before', now() FROM sessions";
    let texts = include_str!("../migrations/20261222090000_texts/up.sql");
    for step in [
        "",
        include_str!("../migrations/20261222090000_texts/down.sql"),
        include_str!("../migrations/20261221090000_sessions/down.sql"),
        include_str!("../migrations/20261221090000_sessions/up.sql"),
        &format!("{old_message}; {texts}"),
    ] {
        db.batch_execute(step).await.unwrap();
        let found: Column = diesel::sql_query(names).get_result(&mut db).await.unwrap();
        seen.push(found.described);
    }
    assert!(seen[1].contains("spectator_messages_pkey"));
    assert!(!seen[0].contains("spectator_messages"), "{}", seen[0]);
    assert!(seen[2].contains("room_members_pkey") && seen[2].contains("session_ended"));
    assert!(!seen[0].contains("room"), "{}", seen[0]);
    assert_eq!(seen[1], seen[3]);
    assert_eq!(seen[0], seen[4]);
    // The same device is still signed in, the session still opens, and what
    // spectators wrote is still there.
    let mut board = ada.open(&session).await;
    assert_eq!(board.hears().await, (true, vec!["From before".into()]));
}
