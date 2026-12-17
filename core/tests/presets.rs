//! Messages that a rules pack or a character has ready (FR-011 to FR-013 of
//! specs/004-night-communication).

mod support;

use lots_core::content::{Content, Pack, Problem, Side};
use lots_core::messages::Blank;
use serde_json::{Value, json};
use support::Table;
use uuid::Uuid;

fn pack(messages: &Value, of_character: &Value) -> Result<Pack, Vec<Problem>> {
    let pack = json!({
        "format": "lots-rules-pack", "formatVersion": 1, "name": "Orchard",
        "teams": [
            { "id": "picker", "name": "Pickers", "color": "#2f6fb3", "kind": "player", "side": "good" },
            { "id": "crow", "name": "Crows", "color": "#b3402f", "kind": "player", "side": "evil" }
        ],
        "characters": [
            { "id": "picker-a", "name": "Picker a", "team": "picker", "ability": "", "messages": of_character },
            { "id": "crow-a", "name": "Crow a", "team": "crow", "ability": "" }
        ],
        "messages": messages
    });
    Pack::read(&pack.to_string())
}

fn problems(messages: &Value) -> Vec<String> {
    let problems = pack(messages, &json!([])).expect_err("a pack with problems");
    problems.into_iter().map(|problem| problem.path).collect()
}

/// Fills in the blocks of one preset, at the table of `core/tests/support`.
fn filled(table: &Table, blocks: &Value, to: &[Uuid]) -> Vec<Blank> {
    let pack = pack(
        &json!([{ "id": "one", "name": "One", "blocks": blocks }]),
        &json!([]),
    );
    let content = pack.unwrap().contents();
    let content = Content {
        messages: content.messages,
        ..table.content.clone()
    };
    let board = table.board();
    content.messages[0].fill(&content, &board.seats, &board.bluffs, to)
}

#[test]
fn packs_and_characters_can_have_presets() {
    let messages = json!([
        { "id": "jobs", "name": "Spare jobs", "blocks": [{ "text": "Nobody has these" }, { "characters": "bluffs" }] },
        { "id": "pick", "name": "Pick one", "blocks": [{ "text": "Pick a player" }] }
    ]);
    let own = json!([{ "id": "seen", "name": "Seen", "blocks": [{ "yesNo": null }] }]);
    let pack = pack(&messages, &own).unwrap();
    assert!(pack.unsupported().is_empty());
    let content = Content::read(&pack, r#"["picker-a", "crow-a"]"#).unwrap();
    let names: Vec<_> = content
        .messages
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(names, ["Spare jobs", "Pick one"]);
    let own = content.characters[0].messages.iter();
    let own: Vec<_> = own.map(|one| one.name.as_str()).collect();
    assert_eq!(own, ["Seen"]);
    // Packs without any are as good as before.
    assert!(support::content().messages.is_empty());
}

#[test]
fn every_mistake_in_a_preset_is_named() {
    let one = |blocks: Value| json!([{ "id": "one", "name": "One", "blocks": blocks }]);
    for (messages, path) in [
        (one(json!([])), "messages[0].blocks"),
        (one(json!([{ "shout": "Hey" }])), "messages[0].blocks[0]"),
        (
            one(json!([{ "text": "a", "number": 1 }])),
            "messages[0].blocks[0]",
        ),
        (
            one(json!([{ "text": "x".repeat(501) }])),
            "messages[0].blocks[0].text",
        ),
        (
            one(json!([{ "side": "neutral" }])),
            "messages[0].blocks[0].side",
        ),
        (
            one(json!([{ "number": 100 }])),
            "messages[0].blocks[0].number",
        ),
        (
            one(json!([{ "acknowledgement": false }])),
            "messages[0].blocks[0].acknowledgement",
        ),
        (
            one(json!([{ "players": "everyone" }])),
            "messages[0].blocks[0].players",
        ),
        (
            one(json!([{ "players": { "team": "bees" } }])),
            "messages[0].blocks[0].players",
        ),
        (
            one(json!([{ "characters": ["crow-a", "nobody"] }])),
            "messages[0].blocks[0].characters",
        ),
        (
            one(json!([{ "characters": "all" }])),
            "messages[0].blocks[0].characters",
        ),
        (
            json!([{ "name": "No ID", "blocks": [{ "text": "a" }] }]),
            "messages[0].id",
        ),
        (
            json!([{ "id": "a", "blocks": [{ "text": "a" }] }]),
            "messages[0].name",
        ),
        (
            json!([
                { "id": "a", "name": "A", "blocks": [{ "text": "a" }] },
                { "id": "a", "name": "B", "blocks": [{ "text": "b" }] }
            ]),
            "messages[1].id",
        ),
        (json!({}), "messages"),
    ] {
        assert_eq!(problems(&messages), [path], "{messages}");
    }
    let wrong = pack(
        &json!([]),
        &json!([{ "id": "a", "name": "A", "blocks": [{ "side": 1 }] }]),
    );
    assert_eq!(
        wrong.unwrap_err()[0].path,
        "characters[0].messages[0].blocks[0].side"
    );
}

#[test]
fn fixed_values_and_gaps_stay_as_they_are() {
    let table = Table::dealt(7);
    let blocks = json!([
        { "text": "You are" }, { "text": null }, { "side": "evil" }, { "side": null },
        { "yesNo": "no" }, { "yesNo": null }, { "acknowledgement": true }, { "number": 3 },
        { "number": null }, { "characters": ["crow-a", "picker-a"] }, { "characters": null },
        { "players": null }
    ]);
    let filled = filled(&table, &blocks, &[]);
    assert_eq!(
        filled,
        [
            Blank::Text("You are".into()),
            Blank::Text(String::new()),
            Blank::Side(Some(Side::Evil)),
            Blank::Side(None),
            Blank::YesNo(Some(false)),
            Blank::YesNo(None),
            Blank::Understood,
            Blank::Number(Some(3)),
            Blank::Number(None),
            Blank::Characters(vec!["crow-a".into(), "picker-a".into()]),
            Blank::Characters(Vec::new()),
            Blank::Players(Vec::new()),
        ]
    );
    // Only the gaps can't be sent.
    let ready: Vec<bool> = filled
        .iter()
        .map(|blank| blank.finish().is_some())
        .collect();
    let gaps = [1, 3, 5, 8, 10, 11];
    for (at, ready) in ready.into_iter().enumerate() {
        assert_eq!(ready, !gaps.contains(&at), "{at}");
    }
}

#[test]
fn the_board_fills_in_the_rest() {
    let mut table = Table::dealt(7);
    let bluffs = vec!["picker-f".to_string(), "picker-g".to_string()];
    table.tell(lots_core::command::Command::SetBluffs {
        characters: bluffs.clone(),
    });
    let seats = table.board().seats;
    let crows: Vec<Uuid> = seats
        .iter()
        .filter(|seat| seat.alignment == Some(Side::Evil))
        .map(|seat| seat.id)
        .collect();
    assert_eq!(crows.len(), 2);
    let blocks = json!([
        { "characters": "bluffs" }, { "characters": "recipient" }, { "side": "recipient" },
        { "players": "evil" }, { "players": { "team": "crow" } }
    ]);
    let one = filled(&table, &blocks, &crows[..1]);
    let own = seats.iter().find(|seat| seat.id == crows[0]).unwrap();
    assert_eq!(one[0], Blank::Characters(bluffs.clone()));
    assert_eq!(
        one[1],
        Blank::Characters(vec![own.character.clone().unwrap()])
    );
    assert_eq!(one[2], Blank::Side(Some(Side::Evil)));
    // Nobody needs to be told of themselves.
    assert_eq!(one[3], Blank::Players(vec![crows[1]]));
    assert_eq!(one[4], Blank::Players(vec![crows[1]]));

    // Several have no character in common, but may all see all of them.
    let both = filled(&table, &blocks, &crows);
    assert_eq!(both[1], Blank::Characters(Vec::new()));
    assert_eq!(both[2], Blank::Side(None));
    assert_eq!(both[3], Blank::Players(crows.clone()));
}
