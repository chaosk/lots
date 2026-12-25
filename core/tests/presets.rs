//! Messages that a rules pack or a character has ready (FR-011 to FR-013 of
//! specs/004-night-communication).

mod support;

use lots_core::content::{Content, Filled, Gap, Pack, Problem, Side};
use lots_core::messages::{Block, Look, Picture};
use serde_json::{Value, json};
use support::Table;
use uuid::Uuid;

fn pack(messages: &Value, of_character: &Value) -> Result<Pack, Vec<Problem>> {
    let pack = json!({
        "format": "lots-rules-pack", "formatVersion": 2, "name": "Orchard",
        "characterTypes": [
            { "id": "picker", "name": "Pickers", "color": "#2f6fb3", "kind": "player", "side": "good" },
            { "id": "crow", "name": "Crows", "color": "#b3402f", "kind": "player", "side": "evil" }
        ],
        "characters": [
            { "id": "picker-a", "name": "Picker a", "characterType": "picker", "ability": "", "messages": of_character },
            { "id": "crow-a", "name": "Crow a", "characterType": "crow", "ability": "" }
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
fn filled(table: &Table, blocks: &Value, to: &[Uuid]) -> Vec<Filled> {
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

fn phrase(text: &str) -> Filled {
    Filled::Ready(Block::Phrase {
        text: text.into(),
        look: Look::default(),
    })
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
            one(json!([{ "players": { "characterType": "bees" } }])),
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
        (
            json!([{ "id": "a", "name": "A", "color": "red", "blocks": [{ "text": "a" }] }]),
            "messages[0].color",
        ),
        (
            json!([{ "id": "a", "name": "A", "picture": "cat", "blocks": [{ "text": "a" }] }]),
            "messages[0].picture",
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
    let character = |id: &str| {
        Filled::Ready(Block::Characters {
            characters: vec![id.into()],
        })
    };
    assert_eq!(
        filled(&table, &blocks, &[]),
        [
            phrase("You are"),
            Filled::Ask(Gap::Text),
            Filled::Ready(Block::Side { side: Side::Evil }),
            Filled::Ask(Gap::Side),
            Filled::Ready(Block::YesNo { yes: false }),
            Filled::Ask(Gap::YesNo),
            Filled::Ready(Block::Understood),
            Filled::Ready(Block::Number { number: 3 }),
            Filled::Ask(Gap::Number),
            // One at a time, so that each can be taken out.
            character("crow-a"),
            character("picker-a"),
            Filled::Ask(Gap::Character),
            Filled::Ask(Gap::Player),
        ]
    );
}

#[test]
fn a_look_belongs_to_the_first_words() {
    let messages = json!([{
        "id": "one", "name": "One", "color": "#7a4a21", "picture": "fork",
        "blocks": [{ "text": "Either" }, { "text": "or" }]
    }]);
    let content = pack(&messages, &json!([])).unwrap().contents();
    let look = Look {
        color: Some("#7a4a21".into()),
        picture: Some(Picture::Fork),
    };
    assert_eq!(content.messages[0].look, look);
    let first = Filled::Ready(Block::Phrase {
        text: "Either".into(),
        look,
    });
    let filled = content.messages[0].fill(&content, &[], &[], &[]);
    assert_eq!(filled, [first, phrase("or")]);
}

#[test]
fn packs_without_messages_get_the_usual_ones() {
    let content = support::content();
    let names: Vec<_> = content.starts().into_iter().map(|one| one.name).collect();
    // Each evil character type has one, with the name that the pack gives it.
    let evil = content.character_types.iter();
    let evil = evil.filter(|character_type| character_type.side == Some(Side::Evil));
    for character_type in evil {
        let name = format!("These are your {}", character_type.name);
        assert!(names.contains(&name), "{names:?}");
    }
    assert!(names.contains(&"You are".to_string()));

    let table = Table::dealt(7);
    let board = table.board();
    let seat = &board.seats[0];
    for start in content.starts() {
        let filled = start.fill(&content, &board.seats, &[], &[seat.id]);
        // Every one of them starts with words, and those can be sent.
        assert!(
            matches!(&filled[0], Filled::Ready(Block::Phrase { look, .. }) if look.picture.is_some())
        );
        if start.id == "you-are" {
            let own = seat.character.clone().unwrap();
            let own = Block::Characters {
                characters: vec![own],
            };
            assert_eq!(filled.len(), 3);
            assert_eq!(filled[2], Filled::Ready(own));
        }
    }

    // A pack that has some knows better.
    let own = json!([{ "id": "one", "name": "One", "blocks": [{ "text": "a" }] }]);
    let content = pack(&own, &json!([])).unwrap().contents();
    assert_eq!(content.starts(), content.messages);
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
        { "players": "evil" }, { "players": { "characterType": "crow" } }
    ]);
    let one = filled(&table, &blocks, &crows[..1]);
    let own = seats.iter().find(|seat| seat.id == crows[0]).unwrap();
    let character = |id: &String| {
        Filled::Ready(Block::Characters {
            characters: vec![id.clone()],
        })
    };
    let player = |id: Uuid| Filled::Ready(Block::Players { seats: vec![id] });
    let evil = Filled::Ready(Block::Side { side: Side::Evil });
    assert_eq!(
        one,
        [
            character(&bluffs[0]),
            character(&bluffs[1]),
            character(own.character.as_ref().unwrap()),
            evil,
            // Nobody needs to be told of themselves.
            player(crows[1]),
            player(crows[1]),
        ]
    );

    // Several have no character in common, but may all see all of them.
    let both = filled(&table, &blocks, &crows);
    assert_eq!(
        both[2..4],
        [Filled::Ask(Gap::Character), Filled::Ask(Gap::Side)]
    );
    assert_eq!(both[4..6], [player(crows[0]), player(crows[1])]);
}

/// A face-up token that counts its seat as another character type moves the seat from one
/// character type's list to the other (007, User Story 8).
#[test]
fn a_seat_counted_as_another_character_type_is_listed_with_it() {
    let mut table = Table::by_day(5).traits();
    let dealt = ["crow-a", "crow-b", "picker-a", "picker-b", "picker-c"];
    for (number, character) in dealt.iter().enumerate() {
        table.deal_to(&format!("P{}", number + 1), character);
    }
    let listed = |table: &Table, character_type: &str| -> Vec<Uuid> {
        let blocks = json!([{ "players": { "characterType": character_type } }]);
        let filled = filled(table, &blocks, &[]);
        // One block each, so that a storyteller can still take anyone out.
        filled
            .into_iter()
            .map(|one| match one {
                Filled::Ready(Block::Players { seats }) if seats.len() == 1 => seats[0],
                other => panic!("{other:?}"),
            })
            .collect()
    };
    let ids = |table: &Table, names: &[&str]| -> Vec<Uuid> {
        names.iter().map(|name| table.id(name)).collect()
    };
    let (crows, pickers) = (ids(&table, &["P1", "P2"]), ids(&table, &["P3", "P4", "P5"]));
    assert_eq!(listed(&table, "crow"), crows);

    table.tell(lots_core::command::Command::AddReminder {
        seat: table.id("P1"),
        says: support::label("mask", "Wears the mask"),
        cause: false,
        duplicates: false,
    });
    assert_eq!(listed(&table, "crow"), ids(&table, &["P2"]));
    let counted = ids(&table, &["P1", "P3", "P4", "P5"]);
    assert_eq!(listed(&table, "picker"), counted);

    // Upside down, it counts for nothing.
    let reminder = table.seat("P1").reminders[0].id;
    table.tell(lots_core::command::Command::TurnReminder {
        reminder,
        turned: true,
    });
    assert_eq!(listed(&table, "crow"), crows);
    assert_eq!(listed(&table, "picker"), pickers);
}
