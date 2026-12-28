//! Reading rules packs and scripts. See `contracts/rules-pack.md` and
//! `contracts/script.md` in `specs/002-storyteller-board`.

use lots_core::content::{Content, DeadVotes, Limits, Pack, Problem, Side, Ties, TypeKind, Votes};
use serde_json::{Value, json};

const PACK: &str = include_str!("../../content/example/lighthouse.pack.json");
const SCRIPT: &str = include_str!("../../content/example/gull-rock.script.json");

fn pack() -> Value {
    json!({
        "format": "lots-rules-pack", "formatVersion": 2, "name": "Orchard",
        "characterTypes": [
            { "id": "picker", "name": "Pickers", "color": "#2f6fb3", "kind": "player", "side": "good" },
            { "id": "crow", "name": "Crows", "color": "#b3402f", "kind": "player", "side": "evil" },
            { "id": "guest", "name": "Guests", "color": "#7a5fa8", "kind": "traveller" },
            { "id": "season", "name": "Seasons", "color": "#4f7f6a", "kind": "mutator" }
        ],
        "nightSteps": [
            { "id": "dark", "name": "Dark", "firstNight": 2, "otherNight": 2 },
            { "id": "owl", "name": "Owl hoots", "reminder": "Hoot.", "firstNight": 1 }
        ],
        "characters": [
            { "id": "beekeeper", "name": "Beekeeper", "characterType": "picker", "ability": "Bees.", "firstNight": 2, "otherNight": 3, "otherNightReminder": "Wake the Beekeeper." },
            { "id": "grafter", "name": "Grafter", "characterType": "picker", "ability": "Grafts.", "firstNight": 1.5 },
            { "id": "magpie", "name": "Magpie", "characterType": "crow", "ability": "Steals.", "firstNight": 0, "otherNight": 2, "reminders": ["Stolen"], "remindersGlobal": ["Shiny"] },
            { "id": "pedlar", "name": "Pedlar", "characterType": "guest", "ability": "Sells." },
            { "id": "harvest", "name": "Harvest", "characterType": "season", "ability": "Choose.", "special": [{ "type": "ability", "name": "distribute-roles" }] }
        ]
    })
}

fn read(pack: &Value, script: &Value) -> Result<Content, Vec<Problem>> {
    let pack = Pack::read(&pack.to_string())?;
    Content::read(&pack, &script.to_string())
}

#[track_caller]
fn pack_problems(change: impl FnOnce(&mut Value)) -> Vec<(String, String)> {
    let mut pack = pack();
    change(&mut pack);
    listed(Pack::read(&pack.to_string()).expect_err("the pack should be refused"))
}

#[track_caller]
fn script_problems(script: Value) -> Vec<(String, String)> {
    listed(read(&pack(), &script).expect_err("the script should be refused"))
}

fn listed(problems: Vec<Problem>) -> Vec<(String, String)> {
    problems.into_iter().map(|p| (p.path, p.message)).collect()
}

fn paths(problems: &[(String, String)]) -> Vec<&str> {
    problems.iter().map(|(path, _)| path.as_str()).collect()
}

fn steps(content: &Content, first: bool) -> Vec<&str> {
    let steps = if first {
        &content.first_night
    } else {
        &content.other_night
    };
    steps.iter().map(|step| step.id.as_str()).collect()
}

#[test]
fn the_example_files_are_accepted() {
    let pack = Pack::read(PACK).unwrap();
    let content = Content::read(&pack, SCRIPT).unwrap();
    assert_eq!(content.pack.name, "Lighthouse");
    assert_eq!(content.script.name, "Night at Gull Rock");
    assert_eq!(content.extra_rules, ["Nobody may touch the lamp."]);
    assert!(content.unsupported.is_empty(), "{:?}", content.unsupported);
    assert!(content.character("gullfeeder").unwrap().on_script);
    assert_eq!(content.death_reminders, ["Lost"]);
    assert_eq!(content.footnote.as_deref(), Some("* Not the first night"));
    assert_eq!(
        content
            .character_types
            .iter()
            .filter(|t| t.kind == TypeKind::Mutator)
            .count(),
        2
    );
}

#[test]
fn the_contracts_own_example_is_accepted() {
    let text = include_str!("../../specs/002-storyteller-board/contracts/rules-pack.example.json");
    let pack = Pack::read(text).unwrap();
    assert_eq!(pack.name(), "Lighthouse");
    assert!(pack.unsupported().is_empty());
}

#[test]
fn characters_named_by_id_come_from_the_pack() {
    let content = read(&pack(), &json!(["beekeeper", { "id": "magpie" }])).unwrap();
    let bees = content.character("beekeeper").unwrap();
    assert_eq!(
        (bees.name.as_str(), bees.ability.as_str()),
        ("Beekeeper", "Bees.")
    );
    assert_eq!(content.side_of("beekeeper"), Some(Side::Good));
    assert_eq!(content.side_of("magpie"), Some(Side::Evil));
    assert_eq!(
        content.character("magpie").unwrap().labels,
        ["Stolen", "Shiny"]
    );
    assert!(content.character("grafter").is_none(), "not on the script");
}

#[test]
fn a_complete_character_replaces_the_packs_for_this_script() {
    let own = json!([{ "id": "beekeeper", "name": "Hive Keeper", "team": "crow", "ability": "Other bees." }]);
    let content = read(&pack(), &own).unwrap();
    assert_eq!(content.character("beekeeper").unwrap().name, "Hive Keeper");
    assert_eq!(content.side_of("beekeeper"), Some(Side::Evil));
    // Nothing of the pack's is mixed in.
    assert!(!steps(&content, true).contains(&"beekeeper"));
}

#[test]
fn travellers_and_mutators_come_from_the_pack_too() {
    let content = read(&pack(), &json!(["beekeeper"])).unwrap();
    assert!(!content.character("pedlar").unwrap().on_script);
    let harvest = content.character("harvest").unwrap();
    assert!(harvest.chooses_assignments() && !harvest.on_script);
    assert_eq!(content.side_of("pedlar"), None);
}

#[test]
fn a_pack_says_which_character_types_see_bluffs() {
    let mut with = pack();
    with["characterTypes"][1]["seesBluffs"] = json!(true);
    let content = read(&with, &json!(["magpie"])).unwrap();
    let sees = |id: &str| content.character_type(id).unwrap().sees_bluffs;
    assert!(sees("crow"));
    assert!(!sees("picker"));
    let problems = pack_problems(|pack| {
        pack["characterTypes"][0]["seesBluffs"] = json!("yes");
        pack["characterTypes"][2]["seesBluffs"] = json!(true);
        pack["characterTypes"][3]["seesBluffs"] = json!(false);
    });
    assert_eq!(
        paths(&problems),
        [
            "characterTypes[0].seesBluffs",
            "characterTypes[2].seesBluffs"
        ]
    );
}

#[test]
fn a_pack_says_which_character_types_are_on_the_sheet() {
    let listed = |pack: &Value| {
        let content = read(pack, &json!(["magpie"])).unwrap();
        let types = content.character_types.iter();
        types
            .filter(|one| one.listed())
            .map(|one| one.id.clone())
            .collect::<Vec<_>>()
    };
    // Travellers aren't, unless the pack says.
    assert_eq!(listed(&pack()), ["picker", "crow", "season"]);
    let mut with = pack();
    with["characterTypes"][2]["listed"] = json!(true);
    with["characterTypes"][3]["listed"] = json!(false);
    assert_eq!(listed(&with), ["picker", "crow", "guest"]);
    let problems = pack_problems(|pack| pack["characterTypes"][0]["listed"] = json!("no"));
    assert_eq!(paths(&problems), ["characterTypes[0].listed"]);
}

#[test]
fn night_steps_are_sorted_by_number_with_the_packs_first() {
    let content = read(&pack(), &json!(["magpie", "beekeeper", "grafter"])).unwrap();
    // 1, 1.5, then two at 2: the pack's own step goes first. Zero is no step.
    assert_eq!(
        steps(&content, true),
        ["owl", "grafter", "dark", "beekeeper"]
    );
    assert_eq!(steps(&content, false), ["dark", "magpie", "beekeeper"]);
    let last = content.other_night.last().unwrap();
    assert_eq!(last.reminder.as_deref(), Some("Wake the Beekeeper."));
    assert!(last.character);
}

#[test]
fn equal_night_numbers_keep_the_files_order() {
    let character = |id: &str| json!({ "id": id, "name": id, "team": "picker", "ability": "", "firstNight": 7 });
    let content = read(
        &pack(),
        &json!([character("b"), character("c"), character("a")]),
    )
    .unwrap();
    assert_eq!(steps(&content, true), ["owl", "dark", "b", "c", "a"]);
}

#[test]
fn a_scripts_own_night_order_wins() {
    let script = json!([
        { "id": "_meta", "firstNight": ["beekeeper", "dark", "nobody", "grafter", "dark"] },
        "beekeeper", "grafter", "magpie"
    ]);
    let content = read(&pack(), &script).unwrap();
    assert_eq!(steps(&content, true), ["beekeeper", "dark", "grafter"]);
    assert_eq!(
        steps(&content, false),
        ["dark", "magpie", "beekeeper"],
        "still by number"
    );
    assert!(
        content
            .unsupported
            .iter()
            .any(|note| note.contains("nobody"))
    );
}

#[test]
fn every_problem_in_a_script_is_listed() {
    let problems = script_problems(json!([
        "beekeeper",
        "nobody",
        { "id": "beekeeper" },
        { "id": "new", "name": "New", "team": "crw", "ability": "" },
        { "id": "half", "name": "Half" },
        7
    ]));
    assert_eq!(paths(&problems), ["[1]", "[2]", "[3].team", "[4]", "[5]"]);
    let said = |at: usize, part: &str| assert!(problems[at].1.contains(part), "{:?}", problems[at]);
    said(0, "nobody");
    said(1, "beekeeper");
    said(2, "crw");
    said(3, "team and ability");
}

#[test]
fn scripts_have_one_information_entry_at_most() {
    let problems = script_problems(json!([{ "id": "_meta" }, "beekeeper", { "id": "_meta" }]));
    assert_eq!(paths(&problems), ["[2]"]);
}

#[test]
fn a_script_needs_a_character() {
    assert_eq!(script_problems(json!([])).len(), 1);
    assert_eq!(
        script_problems(json!([{ "id": "_meta", "name": "Empty" }])).len(),
        1
    );
    assert_eq!(script_problems(json!({ "id": "beekeeper" })).len(), 1);
}

#[test]
fn a_character_cannot_share_its_id_with_a_night_step() {
    let problems =
        script_problems(json!([{ "id": "dark", "name": "Dark", "team": "crow", "ability": "" }]));
    assert_eq!(paths(&problems), ["[0].id"]);
    let problems = pack_problems(|pack| pack["nightSteps"][0]["id"] = json!("magpie"));
    assert_eq!(paths(&problems), ["characters[2].id"]);
}

#[test]
fn unreadable_text_says_where() {
    let problems = listed(Pack::read("{\n  \"format\": ,\n}").unwrap_err());
    assert_eq!(problems.len(), 1);
    assert!(problems[0].1.contains("line 2"), "{problems:?}");
}

#[test]
fn files_over_the_limit_are_refused() {
    let pack = Pack::read(PACK).unwrap();
    let padded = |size: usize| format!("[\"lampkeeper\"{}]", " ".repeat(size));
    assert!(Content::read(&pack, &padded(500 * 1024)).is_ok());
    assert!(Content::read(&pack, &padded(512 * 1024)).is_err());
    assert!(Pack::read(&format!("{PACK}{}", " ".repeat(2 * 1024 * 1024))).is_err());
}

#[test]
fn other_formats_are_refused_before_anything_else() {
    let problems = pack_problems(|pack| {
        pack["format"] = json!("something-else");
        pack["characterTypes"] = json!([]);
    });
    assert_eq!(paths(&problems), ["format"]);
    assert_eq!(
        paths(&pack_problems(|pack| pack["formatVersion"] = json!(3))),
        ["formatVersion"]
    );
}

#[test]
fn a_pack_in_format_version_1_says_what_to_rename() {
    let problems = pack_problems(|pack| {
        pack["formatVersion"] = json!(1);
        pack["teams"] = pack["characterTypes"].take();
    });
    assert_eq!(paths(&problems), ["formatVersion"]);
    let message = &problems[0].1;
    assert!(
        message.contains("\"teams\" to \"characterTypes\""),
        "{message}"
    );
    assert!(
        message.contains("\"team\" to \"characterType\""),
        "{message}"
    );
}

#[test]
fn a_pack_calls_a_characters_type_its_character_type_and_a_script_its_team() {
    // A pack's character with a script's key has no type, and says so.
    let problems = pack_problems(|pack| {
        let character = &mut pack["characters"][0];
        character["team"] = character["characterType"].take();
        character.as_object_mut().unwrap().remove("characterType");
    });
    assert_eq!(paths(&problems), ["characters[0].characterType"]);
    let own = json!([{ "id": "odd", "name": "Odd", "characterType": "crow", "ability": "" }]);
    assert_eq!(paths(&script_problems(own)), ["[0]"]);
}

#[test]
fn every_problem_in_a_pack_is_listed() {
    let problems = pack_problems(|pack| {
        pack["name"] = json!("");
        pack["characterTypes"][1]["color"] = json!("red");
        pack["characterTypes"][2]["side"] = json!("good");
        pack["characterTypes"][3]["id"] = json!("crow");
        pack["characters"][0]["characterType"] = json!("bee");
        pack["characters"][1]["name"] = json!("x".repeat(61));
        pack["characters"][2]["id"] = json!("beekeeper");
        pack["characters"][3]["firstNight"] = json!("early");
        pack["characters"][3]["image"] = json!("http://images.example/a.png");
    });
    assert_eq!(
        paths(&problems),
        [
            "name",
            "characterTypes[1].color",
            "characterTypes[2].side",
            "characterTypes[3].id",
            "characters[0].characterType",
            "characters[1].name",
            "characters[2].id",
            "characters[3].image",
            "characters[3].firstNight",
            // Its character type's ID was taken.
            "characters[4].characterType",
        ]
    );
}

#[test]
fn player_character_types_need_a_side() {
    let problems = pack_problems(|pack| {
        pack["characterTypes"][0]
            .as_object_mut()
            .unwrap()
            .remove("side");
    });
    assert_eq!(paths(&problems), ["characterTypes[0].side"]);
}

#[test]
fn setup_numbers_must_add_up() {
    let problems = pack_problems(|pack| {
        pack["setup"] = json!({
            "5": { "picker": 4, "crow": 1 },
            "6": { "picker": 4, "crow": 1 },
            "7": { "picker": 5, "guest": 2 },
            "8": { "picker": 7, "wasp": 1 },
            "many": { "picker": 1 }
        });
    });
    assert_eq!(
        paths(&problems),
        ["setup.6", "setup.7.guest", "setup.8.wasp", "setup.many"]
    );
}

#[test]
fn sizes_must_not_overlap() {
    let size = |min: u32, max: u32| json!({ "name": "Size", "min": min, "max": max, "bluffs": 1 });
    let problems = pack_problems(|pack| {
        pack["sizes"] = json!([size(5, 8), size(9, 12), size(12, 15), size(20, 18)])
    });
    assert_eq!(paths(&problems), ["sizes[2]", "sizes[3]"]);
    let mut good = pack();
    good["sizes"] = json!([size(9, 12), size(5, 8)]);
    let content = read(&good, &json!(["beekeeper"])).unwrap();
    assert!(content.size(8).is_some() && content.size(13).is_none());
}

#[test]
fn votes_have_usual_shares_when_left_out() {
    let content = read(&pack(), &json!(["beekeeper"])).unwrap();
    // Half of the living, and half of everyone.
    assert_eq!(content.votes.execution.required(8, 11), 4);
    assert_eq!(content.votes.execution.required(7, 11), 4);
    assert_eq!(content.votes.exile.required(7, 11), 6);
    assert_eq!(content.votes.execution.required(0, 5), 1);
    let mut own = pack();
    own["votes"] = json!({ "execution": { "share": [2, 3], "of": "everyone" } });
    let content = read(&own, &json!(["beekeeper"])).unwrap();
    assert_eq!(content.votes.execution.required(2, 10), 7);
    assert_eq!(content.votes.exile.required(2, 10), 5);
    assert_eq!(
        paths(&pack_problems(
            |pack| pack["votes"] = json!({ "exile": { "share": [1, 0], "of": "some" } })
        )),
        ["votes.exile.share", "votes.exile.of"]
    );
}

#[test]
fn a_pack_can_change_what_votes_cost_and_decide() {
    let rules = |votes: Value| {
        let mut own = pack();
        own["votes"] = votes;
        read(&own, &json!(["beekeeper"])).unwrap().votes
    };
    let usual = Votes::default();
    assert_eq!((usual.dead, usual.ties), (DeadVotes::Once, Ties::Nobody));
    assert_eq!(
        (usual.nominations.made, usual.nominations.received),
        (Some(1), Some(1))
    );
    assert_eq!(rules(json!({})), usual);
    let spelt = json!({ "dead": "once", "ties": "nobody", "nominations": { "made": 1 } });
    assert_eq!(rules(spelt), usual);
    let own = json!({
        "dead": "never", "ties": "first", "nominations": { "made": 2, "received": null }
    });
    let limits = Limits {
        made: Some(2),
        received: None,
    };
    let changed = Votes {
        dead: DeadVotes::Never,
        ties: Ties::First,
        nominations: limits,
        ..usual
    };
    assert_eq!(rules(own), changed);
    let others = rules(json!({ "dead": "always", "ties": "last" }));
    assert_eq!((others.dead, others.ties), (DeadVotes::Always, Ties::Last));

    let wrong = json!({
        "dead": true, "ties": "both", "nominations": { "made": 0, "received": "many" }
    });
    assert_eq!(
        paths(&pack_problems(|pack| pack["votes"] = wrong)),
        [
            "votes.dead",
            "votes.ties",
            "votes.nominations.made",
            "votes.nominations.received"
        ]
    );
}

#[test]
fn a_pack_can_name_the_sides() {
    let names = |sides: Option<Value>| {
        let mut own = pack();
        if let Some(sides) = sides {
            own["sides"] = sides;
        }
        let sides = read(&own, &json!(["beekeeper"])).unwrap().sides;
        [Side::Good, Side::Evil].map(|side| sides.name(side).to_string())
    };
    assert_eq!(names(None), ["Good", "Evil"]);
    assert_eq!(names(Some(json!({ "evil": "Crows" }))), ["Good", "Crows"]);
    let both = json!({ "good": "Pickers", "evil": "Crows" });
    assert_eq!(names(Some(both)), ["Pickers", "Crows"]);
    for (sides, path) in [
        (json!("Crows"), "sides"),
        (json!({ "good": "" }), "sides.good"),
        (json!({ "evil": "x".repeat(31) }), "sides.evil"),
        (json!({ "good": "evil" }), "sides"),
    ] {
        let problems = pack_problems(|pack| pack["sides"] = sides);
        assert_eq!(paths(&problems), [path]);
    }
}

#[test]
fn a_pack_can_name_the_circle_and_mutators() {
    let mut own = pack();
    let usual = read(&own, &json!(["beekeeper"])).unwrap().terms;
    assert_eq!((usual.circle(), usual.mutators()), ("Circle", "Mutators"));
    own["terms"] = json!({ "circle": "Table", "mutators": "Weather" });
    let named = read(&own, &json!(["beekeeper"])).unwrap().terms;
    assert_eq!((named.circle(), named.mutators()), ("Table", "Weather"));
    for (terms, path) in [
        (json!("Table"), "terms"),
        (json!({ "circle": "" }), "terms.circle"),
        (json!({ "mutators": "x".repeat(31) }), "terms.mutators"),
        (json!({ "voice": "Rooms" }), "terms"),
    ] {
        let problems = pack_problems(|pack| pack["terms"] = terms);
        assert_eq!(paths(&problems), [path]);
    }
}

#[test]
fn unknown_fields_are_kept_and_reported() {
    let mut pack = pack();
    pack["music"] = json!("loud");
    pack["characters"][0]["flavour"] = json!("Sweet.");
    pack["characters"][1]["flavour"] = json!("Green.");
    pack["characters"][2]["special"] = json!([{ "type": "selection", "name": "later-idea" }]);
    let read = Pack::read(&pack.to_string()).unwrap();
    let notes = read.unsupported().join("\n");
    for part in ["music", "flavour", "2 characters", "later-idea"] {
        assert!(notes.contains(part), "{part} in {notes}");
    }
    // A script mentions only what its own characters use.
    let content = Content::read(&read, "[\"grafter\"]").unwrap();
    let notes = content.unsupported.join("\n");
    assert!(
        notes.contains("flavour") && !notes.contains("later-idea"),
        "{notes}"
    );
}

#[test]
fn markup_is_only_text() {
    let name = "<img src=x onerror=alert(1)>";
    let script = json!([{ "id": "odd", "name": name, "team": "crow", "ability": "<b>" }]);
    assert_eq!(
        read(&pack(), &script)
            .unwrap()
            .character("odd")
            .unwrap()
            .name,
        name
    );
}

#[test]
fn unreadable_files_never_crash() {
    for text in [
        "",
        "null",
        "7",
        "\"text\"",
        "[[[]]]",
        "[null]",
        "{}",
        "[{}]",
        "[{\"id\":7}]",
    ] {
        assert!(Pack::read(text).is_err(), "{text}");
        assert!(
            Content::read(&Pack::read(PACK).unwrap(), text).is_err(),
            "{text}"
        );
    }
}

#[test]
fn a_pack_can_be_looked_at_without_a_script() {
    let mut file: Value = serde_json::from_str(PACK).unwrap();
    file["music"] = json!("loud");
    let pack = Pack::read(&file.to_string()).unwrap();
    let content = pack.contents();
    assert_eq!(content.pack.name, "Lighthouse");
    assert_eq!(content.script.name, "");
    // Every character, whatever its character type, in the file's order.
    let ids: Vec<&str> = content
        .characters
        .iter()
        .map(|character| character.id.as_str())
        .collect();
    let in_file: Vec<&str> = file["characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|character| character["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, in_file);
    assert_eq!(
        content.character_types.len(),
        file["characterTypes"].as_array().unwrap().len()
    );
    assert_eq!(content.setup[&5]["crew"], 4);
    assert_eq!(steps(&content, true)[0], "lampsout");
    assert_eq!(steps(&content, false).last(), Some(&"sunrise"));
    assert_eq!(content.unsupported, pack.unsupported());
    assert!(content.unsupported[0].contains("music"));
}

#[test]
fn characters_say_how_they_are_set_up() {
    let mut file = pack();
    file["characters"][0]["setup"] = json!(true);
    file["characters"][1]["setup"] = json!(false);
    file["characters"][1]["special"] = json!([{ "type": "selection", "name": "bag-disabled" }]);
    file["characters"][2]["special"] = json!([{ "type": "selection", "name": "bag-duplicate" }]);
    file["characters"][3]["special"] =
        json!([{ "type": "signal", "name": "grimoire", "time": "night" }]);
    let content = Pack::read(&file.to_string()).unwrap().contents();
    let seeing = content.characters.iter().filter(|one| one.sees_board());
    let seeing: Vec<&str> = seeing.map(|one| one.id.as_str()).collect();
    assert_eq!(seeing, ["pedlar"]);
    let flags = |id: &str| {
        let character = content.character(id).unwrap();
        (
            character.changes_setup,
            character.never_dealt(),
            character.repeats(),
        )
    };
    assert_eq!(flags("beekeeper"), (true, false, false));
    assert_eq!(flags("grafter"), (false, true, false));
    assert_eq!(flags("magpie"), (false, false, true));
    assert_eq!(content.unsupported, Vec::<String>::new());
    let problems = pack_problems(|pack| pack["characters"][0]["setup"] = json!("yes"));
    assert_eq!(paths(&problems), ["characters[0].setup"]);
}

fn pairs(content: &Content) -> Vec<(&str, &str, &str)> {
    let rules = content.pair_rules.iter();
    rules
        .map(|rule| {
            let [one, other] = &rule.characters;
            (one.as_str(), other.as_str(), rule.text.as_str())
        })
        .collect()
}

#[test]
fn pair_rules_count_when_both_characters_are_on_the_script() {
    let mut file = pack();
    file["characters"][0]["jinxes"] = json!([
        { "id": "magpie", "reason": "No honey." },
        { "id": "pedlar", "reason": "Honey for sale." },
        { "id": "nobody", "reason": "Never shown." }
    ]);
    let content = read(&file, &json!(["grafter", "magpie", "beekeeper"])).unwrap();
    assert_eq!(pairs(&content), [("beekeeper", "magpie", "No honey.")]);
    assert_eq!(content.unsupported, Vec::<String>::new());
    // The pack's travellers can join any game, but this one isn't on the script.
    assert!(content.character("pedlar").is_some());
    let content = read(&file, &json!(["beekeeper", "grafter"])).unwrap();
    assert_eq!(pairs(&content), []);
    let content = Pack::read(&file.to_string()).unwrap().contents();
    assert_eq!(pairs(&content).len(), 2, "all that the pack can have");
}

#[test]
fn a_scripts_pair_rule_wins_whichever_character_has_it() {
    let mut file = pack();
    file["characters"][0]["jinxes"] = json!([
        { "id": "magpie", "reason": "No honey." },
        { "id": "grafter", "reason": "Twice the apples." }
    ]);
    let script = json!([
        "beekeeper",
        "grafter",
        { "id": "magpie", "name": "Magpie", "team": "crow", "ability": "Steals.",
          "jinxes": [{ "id": "beekeeper", "reason": "All the honey." }] }
    ]);
    let content = read(&file, &script).unwrap();
    assert_eq!(
        pairs(&content),
        [
            ("magpie", "beekeeper", "All the honey."),
            ("beekeeper", "grafter", "Twice the apples.")
        ]
    );
    // A character of the script's own still has the pack's rules for its ID.
    let own = json!(["magpie", { "id": "beekeeper", "name": "Hive Keeper", "team": "picker", "ability": "Bees." }]);
    let content = read(&file, &own).unwrap();
    assert_eq!(pairs(&content), [("beekeeper", "magpie", "No honey.")]);
}

#[test]
fn the_same_pair_rule_on_both_characters_is_one_rule() {
    let mut file = pack();
    file["characters"][0]["jinxes"] = json!([{ "id": "magpie", "reason": "No honey." }]);
    file["characters"][2]["jinxes"] = json!([
        { "id": "beekeeper", "reason": "No honey." },
        { "id": "beekeeper", "reason": "No wax either." }
    ]);
    let content = read(&file, &json!(["beekeeper", "magpie"])).unwrap();
    let texts: Vec<&str> = pairs(&content)
        .into_iter()
        .map(|(_, _, text)| text)
        .collect();
    assert_eq!(texts, ["No honey.", "No wax either."]);
}

#[test]
fn problems_in_pair_rules_are_listed() {
    let problems = pack_problems(|pack| {
        pack["characters"][0]["jinxes"] = json!("magpie");
        pack["characters"][1]["jinxes"] = json!([
            "magpie",
            { "reason": "Whose?" },
            { "id": "magpie" },
            { "id": "magpie", "reason": "x".repeat(1001) },
            { "id": "grafter", "reason": "Alone." }
        ]);
    });
    assert_eq!(
        paths(&problems),
        [
            "characters[0].jinxes",
            "characters[1].jinxes[0]",
            "characters[1].jinxes[1].id",
            "characters[1].jinxes[2].reason",
            "characters[1].jinxes[3].reason",
            "characters[1].jinxes[4].id"
        ]
    );
}

#[test]
fn the_example_script_has_pair_rules() {
    let content = Content::read(&Pack::read(PACK).unwrap(), SCRIPT).unwrap();
    let pairs: Vec<_> = pairs(&content)
        .into_iter()
        .map(|(a, b, _)| (a, b))
        .collect();
    // The Bosun isn't on it, so neither is the Bosun's rule.
    let expected = [
        ("gullfeeder", "mapmaker"),
        ("diver", "falselight"),
        ("smuggler", "understudy"),
    ];
    assert_eq!(pairs, expected);
}

#[test]
fn a_pack_names_where_people_talk_by_day() {
    let mut with = pack();
    with["locations"] = json!(["The well", " The barn "]);
    let content = read(&with, &json!(["beekeeper"])).unwrap();
    assert_eq!(content.locations, ["The well", "The barn"]);
    let content = read(&pack(), &json!(["beekeeper"])).unwrap();
    assert!(
        content.locations.is_empty(),
        "none unless the pack has them"
    );

    let twice = pack_problems(|pack| pack["locations"] = json!(["The well", "The well"]));
    assert_eq!(paths(&twice), ["locations[1]"]);
    let long = pack_problems(|pack| pack["locations"] = json!(["x".repeat(41)]));
    assert_eq!(paths(&long), ["locations[0]"]);
    let many = pack_problems(|pack| {
        pack["locations"] = json!((0..13).map(|n| format!("Place {n}")).collect::<Vec<_>>())
    });
    assert_eq!(paths(&many), ["locations"]);
}

#[test]
fn a_pack_has_reminder_tokens_of_its_own() {
    use lots_core::content::PackReminder;
    let mut with = pack();
    with["reminders"] = json!([
        "Sour",
        { "text": " Sweet ", "side": "good", "image": "https://example.test/sweet.png" }
    ]);
    let content = read(&with, &json!(["beekeeper"])).unwrap();
    let sour = PackReminder {
        text: "Sour".into(),
        image: None,
        side: None,
    };
    let sweet = PackReminder {
        text: "Sweet".into(),
        image: Some("https://example.test/sweet.png".into()),
        side: Some(Side::Good),
    };
    assert_eq!(content.reminders, [sour, sweet]);

    let wrong = pack_problems(|pack| {
        pack["reminders"] = json!([
            "",
            { "text": "Sour", "image": "http://example.test/sour.png" },
            { "text": "Bitter", "side": "sweet" },
            "Bitter",
            7
        ]);
    });
    assert_eq!(
        paths(&wrong),
        [
            "reminders[0]",
            "reminders[1].image",
            "reminders[2].side",
            "reminders[3]",
            "reminders[4]"
        ]
    );
    let many = pack_problems(|pack| pack["reminders"] = json!(vec!["Sour"; 21]));
    assert_eq!(paths(&many), ["reminders"]);
}

/// 007: each entry with its options, and what is wrong reported, never refused.
#[test]
fn trait_entries_are_read_with_their_options() {
    use lots_core::content::{Time, Trait};
    let mut pack = pack();
    pack["noAbility"] = json!(["Stolen", "Sleepy"]);
    let entries = json!([
        { "type": "vote", "name": "hidden" },
        { "type": "vote", "name": "multiplier", "value": -1 },
        { "type": "vote", "name": "extra-hands", "value": 2 },
        { "type": "vote", "name": "dead-only" },
        { "type": "ability", "name": "ghost-votes", "time": "day" },
        { "type": "ability", "name": "pointing", "time": "night", "global": "crow" },
        { "type": "reminder", "name": "public" },
        { "type": "reminder", "name": "replace-type", "value": "picker" },
        { "type": "reminder", "name": "takes-turn", "value": "Stolen", "when": "Shiny" },
        { "type": "ability", "name": "distribute-roles", "time": "pregame" },
        { "type": "player", "name": "open-eyes", "time": "night" }
    ]);
    pack["characters"][2]["special"] = entries;
    let read = Pack::read(&pack.to_string()).unwrap();
    let content = Content::read(&read, "[\"magpie\"]").unwrap();
    assert_eq!(content.no_ability, ["Stolen", "Sleepy"]);
    let magpie = content.character("magpie").unwrap();
    let crow = Some("crow".to_string());
    assert_eq!(
        magpie.traits,
        [
            Trait::SecretVotes,
            Trait::Multiplier { value: -1 },
            Trait::ExtraHands { most: 2 },
            Trait::DeadOnly,
            Trait::FinalVotesBack { time: Time::Day },
            Trait::Pointing {
                time: Time::Night,
                character_type: crow
            },
            Trait::PublicReminders,
            Trait::ReplaceType {
                character_type: "picker".into()
            },
            Trait::TakesTurn {
                token: "Stolen".into(),
                when: Some("Shiny".into())
            },
            Trait::ChoosesAssignments {
                time: Time::Pregame
            },
        ]
    );
    assert_eq!(magpie.multiplier(), Some(-1));
    assert_eq!(
        content.unsupported,
        ["The special feature \"open-eyes\", on 1 character"]
    );
}

#[test]
fn wrong_trait_options_are_reported_and_do_nothing() {
    let mut pack = pack();
    pack["characters"][2]["special"] = json!([
        { "type": "ability", "name": "ghost-votes", "time": "dusk" },
        { "type": "ability", "name": "pointing", "global": "owls" },
        { "type": "reminder", "name": "replace-type", "value": "owls" },
        { "type": "vote", "name": "multiplier" },
        { "type": "vote", "name": "extra-hands", "value": 12 },
        { "type": "reminder", "name": "takes-turn", "value": "Gone" }
    ]);
    let read = Pack::read(&pack.to_string()).unwrap();
    let content = Content::read(&read, "[\"magpie\"]").unwrap();
    assert!(content.character("magpie").unwrap().traits.is_empty());
    let notes = content.unsupported.join("\n");
    for part in [
        "\"ghost-votes\" has a time LOTS doesn't know, \"dusk\"",
        "\"pointing\" names a character type the pack doesn't have, \"owls\"",
        "\"replace-type\" names a character type the pack doesn't have, \"owls\"",
        "\"multiplier\" needs a whole number",
        "\"extra-hands\" needs a whole number from 1 to 9",
        "\"takes-turn\" names a reminder token it doesn't have, \"Gone\"",
    ] {
        assert!(notes.contains(part), "{part} in {notes}");
    }
    assert!(notes.contains("Magpie: "), "{notes}");
}

#[test]
fn a_pack_can_say_that_ids_ignore_underscores() {
    let mut loose = pack();
    loose["idsIgnoreUnderscores"] = json!(true);
    loose["characters"][1]["id"] = json!("graft_er");
    loose["characters"][1]["jinxes"] = json!([{ "id": "mag_pie", "reason": "Together." }]);
    let script = json!([
        { "id": "_meta", "firstNight": ["gr_after", "dark", "bee_keeper"] },
        "bee_keeper", "_grafter", { "id": "mag_pie" }
    ]);
    let content = read(&loose, &script).unwrap();
    let ids: Vec<&str> = content
        .characters
        .iter()
        .map(|one| one.id.as_str())
        .collect();
    for id in ["beekeeper", "grafter", "magpie"] {
        assert!(
            ids.contains(&id),
            "{id} is on the script, by the pack's own ID"
        );
    }
    assert_eq!(steps(&content, true), ["grafter", "dark", "beekeeper"]);
    assert_eq!(content.pair_rules[0].characters, ["grafter", "magpie"]);

    // The same character twice is still twice.
    let twice = listed(read(&loose, &json!(["beekeeper", "bee_keeper"])).unwrap_err());
    assert_eq!(paths(&twice), ["[1]"]);

    // Without it, an underscore counts.
    let strict = listed(read(&pack(), &json!(["bee_keeper"])).unwrap_err());
    assert_eq!(paths(&strict), ["[0]"]);

    // It is true or false.
    let wrong = pack_problems(|pack| pack["idsIgnoreUnderscores"] = json!("yes"));
    assert_eq!(paths(&wrong), ["idsIgnoreUnderscores"]);
}
