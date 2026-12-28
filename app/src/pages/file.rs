//! What is in one rules pack or script. Only for looking: files are changed
//! elsewhere, and imported again.

use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;
use lots_types::sessions::FileDetails;
use lots_types::sessions::content::{
    Character, Content, Counted, DeadVotes, Limits, NightStep, Requirement, Side, Ties, TypeKind,
};

use super::library::{Kind, ProblemList};
use super::{ForMembers, Loading, Task, Trouble};
use crate::api;

#[component]
pub fn PackPage() -> impl IntoView {
    view! {
        <ForMembers>
            <File kind=Kind::Pack/>
        </ForMembers>
    }
}

#[component]
pub fn ScriptPage() -> impl IntoView {
    view! {
        <ForMembers>
            <File kind=Kind::Script/>
        </ForMembers>
    }
}

#[component]
fn File(kind: Kind) -> impl IntoView {
    let params = use_params_map();
    let task = Task::new();
    let shown = RwSignal::new(None::<FileDetails>);
    Effect::new(move |_| {
        shown.set(None);
        let id = params.with(|params| params.get("id").and_then(|id| id.parse().ok()));
        match (id, kind) {
            (Some(id), Kind::Pack) => task.run_latest(api::pack(id), move |it| shown.set(Some(it))),
            (Some(id), Kind::Script) => {
                task.run_latest(api::script(id), move |it| shown.set(Some(it)));
            }
            (None, _) => task.refuse("There is no such file in your library."),
        }
    });
    let title = move || {
        let name = shown.with(|shown| shown.as_ref().map(|shown| shown.entry.name.clone()));
        crate::titled(&name.unwrap_or_else(|| "Library".into()))
    };
    view! {
        <Title text=title/>
        <div class="wide">
            <p class="back">
                <a href=format!("/library#{}", kind.id())>"Back to the library"</a>
            </p>
            <Trouble task/>
            <Show when=move || shown.with(Option::is_none)>
                <Loading task what="Loading the file…"/>
            </Show>
            {move || shown.get().map(|details| view! { <Details kind details/> })}
        </div>
    }
}

#[component]
fn Details(kind: Kind, details: FileDetails) -> impl IntoView {
    let FileDetails {
        entry,
        content,
        problems,
    } = details;
    let (what, path) = match kind {
        Kind::Pack => ("Rules pack", "packs"),
        Kind::Script => ("Script", "scripts"),
    };
    let about = content.as_ref().map(|content| match kind {
        Kind::Pack => content.pack.clone(),
        Kind::Script => content.script.clone(),
    });
    let mut line = vec![what.to_string()];
    if let Some(about) = about {
        let filled = |text: Option<String>| text.filter(|text| !text.is_empty());
        line.extend(filled(about.author).map(|author| format!("by {author}")));
        line.extend(filled(about.version).map(|version| format!("version {version}")));
    }
    line.push(format!("added {}", api::date(&entry.added_at)));
    if entry.public {
        line.push("public".into());
    }
    let used_pack = entry.pack.zip(content.as_ref()).map(|(id, content)| {
        let name = content.pack.name.clone();
        view! { <p>"Uses the rules pack " <a href=format!("/library/packs/{id}")>{name}</a></p> }
    });
    let body = match content {
        Some(content) => view! { <Inside kind content/> }.into_any(),
        None if problems.is_empty() => view! {
            <p>
                "The rules pack for this script is no longer in your library, so "
                {crate::site_name()}
                " can't show what is in it. Import the script again with a rules pack, or \
                 download it."
            </p>
        }
        .into_any(),
        None => view! {
            <p>"This version of "{crate::site_name()}" can't read this file. You can still download it."</p>
            <ProblemList problems=Signal::stored(problems)/>
        }
        .into_any(),
    };
    view! {
        <header class="head titled">
            <div>
                <h1>{entry.name}</h1>
                <p>{line.join(" · ")}</p>
                {used_pack}
            </div>
            <a class="button quiet" href=format!("/api/{path}/{}/file", entry.id) download="">
                "Download the file"
            </a>
        </header>
        {body}
    }
}

#[component]
fn Inside(kind: Kind, content: Content) -> impl IntoView {
    let listed = |title: &'static str, lines: &[String]| {
        (!lines.is_empty()).then(|| {
            let lines = lines.iter().cloned();
            let lines = lines.map(|line| view! { <li>{line}</li> }).collect_view();
            view! {
                <section class="card">
                    <h2>{title}</h2>
                    <ul>{lines}</ul>
                </section>
            }
        })
    };
    let rules = (kind == Kind::Pack).then(|| {
        view! {
            <div class="halves">
                <CharacterTypes content=&content/>
                <Votes content=&content/>
            </div>
            <Numbers content=&content/>
        }
    });
    view! {
        <div class="contents">
            {listed("Not supported yet", &content.unsupported)}
            {listed("Extra rules", &content.extra_rules)}
            {rules}
            <Characters kind content=&content/>
            <Pairs content=&content/>
            <Messages content=&content/>
            <div class="halves">
                <Night title="First night" steps=&content.first_night/>
                <Night title="Other nights" steps=&content.other_night/>
            </div>
        </div>
    }
}

fn kind_and_side(content: &Content, kind: TypeKind, side: Option<Side>) -> String {
    match (kind, side) {
        (TypeKind::Player, Some(side)) => {
            format!("Players, {}", content.sides.name(side).to_lowercase())
        }
        (TypeKind::Player, None) => "Players".into(),
        (TypeKind::Traveller, _) => "Travellers".into(),
        (TypeKind::Mutator, _) => "Mutators: they change the rules, and belong to nobody".into(),
    }
}

#[component]
fn CharacterTypes<'a>(content: &'a Content) -> impl IntoView {
    let character_types = content.character_types.iter().map(|character_type| {
        let count = content
            .characters
            .iter()
            .filter(|character| character.character_type == character_type.id)
            .count();
        let characters = if count == 1 {
            "character"
        } else {
            "characters"
        };
        view! {
            <li class="typed" style:--type=character_type.color.clone()>
                <span>
                    {character_type.name.clone()}
                    <span class="note">
                        {kind_and_side(content, character_type.kind, character_type.side)}
                        {character_type.sees_bluffs.then_some(". They see bluffs")}
                        {(!character_type.listed()).then_some(". Not on the Characters sheet")}
                    </span>
                </span>
                <span>{format!("{count} {characters}")}</span>
            </li>
        }
    });
    view! {
        <section class="card">
            <h2>"Character types"</h2>
            <ul class="rows">{character_types.collect_view()}</ul>
        </section>
    }
}

/// Such as "At least half of the living players".
fn needed(requirement: Requirement) -> String {
    let [part, whole] = requirement.share;
    let share = match (part, whole) {
        (1, 2) => "half of".into(),
        (1, 3) => "a third of".into(),
        (2, 3) => "two thirds of".into(),
        _ if part == whole => "as many as".into(),
        _ => format!("{part}/{whole} of"),
    };
    let players = match requirement.of {
        Counted::Living => "the living players",
        Counted::Everyone => "all players, living or dead",
    };
    format!("At least {share} {players}")
}

/// Such as "Each player makes 1 and receives 1 a day".
fn nominations(limits: Limits) -> String {
    let number = |limit: Option<u32>| limit.map_or("any number".into(), |limit| limit.to_string());
    match (limits.made, limits.received) {
        (None, None) => "As many as anyone likes".into(),
        (made, received) => format!(
            "Each player makes {} and receives {} a day",
            number(made),
            number(received)
        ),
    }
}

#[component]
fn Votes<'a>(content: &'a Content) -> impl IntoView {
    let dead = match content.votes.dead {
        DeadVotes::Once => "They have one final vote for an execution",
        DeadVotes::Never => "They don't vote for executions",
        DeadVotes::Always => "They vote like the living",
    };
    let ties = match content.votes.ties {
        Ties::Nobody => "Nobody is executed",
        Ties::First => "The first of them is executed",
        Ties::Last => "The last of them is executed",
    };
    let reminders = (!content.death_reminders.is_empty()).then(|| {
        let labels = content.death_reminders.join(", ");
        view! {
            <dt>"Death reminder tokens"</dt>
            <dd>{labels}</dd>
        }
    });
    view! {
        <section class="card">
            <h2>"Votes and deaths"</h2>
            <dl>
                <dt>"Execution"</dt>
                <dd>{needed(content.votes.execution)}</dd>
                <dt>"Exile"</dt>
                <dd>{needed(content.votes.exile)}</dd>
                <dt>"Nominations"</dt>
                <dd>{nominations(content.votes.nominations)}</dd>
                <dt>"Two with as many votes"</dt>
                <dd>{ties}</dd>
                <dt>"Dead players"</dt>
                <dd>{dead}</dd>
                {reminders}
            </dl>
        </section>
    }
}

/// How many of each character type play, and what games of each size are called.
#[component]
fn Numbers<'a>(content: &'a Content) -> impl IntoView {
    let character_types: Vec<_> = content
        .character_types
        .iter()
        .filter(|character_type| character_type.kind == TypeKind::Player)
        .collect();
    let heads = character_types
        .iter()
        .map(|character_type| view! { <th scope="col">{character_type.name.clone()}</th> })
        .collect_view();
    let rows = content
        .setup
        .iter()
        .map(|(players, numbers)| {
            let cells = character_types
                .iter()
                .map(|character_type| {
                    let number = numbers.get(&character_type.id).copied().unwrap_or_default();
                    view! { <td>{number}</td> }
                })
                .collect_view();
            view! { <tr><th scope="row">{*players}</th>{cells}</tr> }
        })
        .collect_view();
    let setup = if content.setup.is_empty() {
        view! { <p>"This pack doesn't say how many characters each character type gets."</p> }
            .into_any()
    } else {
        view! {
            // Wide packs scroll here, also with the keyboard.
            <div class="scroll" tabindex="0" role="group" aria-labelledby="numbers">
                <table class="plain">
                    <thead>
                        <tr><th scope="col">"Players"</th>{heads}</tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        }
        .into_any()
    };
    let sizes = content.sizes.iter().map(|size| {
        let players = if size.min == size.max {
            format!("{} players", size.min)
        } else {
            format!("{} to {} players", size.min, size.max)
        };
        let bluffs = match size.bluffs {
            0 => "no bluffs".into(),
            1 => "1 bluff".into(),
            many => format!("{many} bluffs"),
        };
        view! {
            <li>
                <span>
                    {size.name.clone()}
                    <span class="note">{players}</span>
                </span>
                <span>{bluffs}</span>
            </li>
        }
    });
    let sizes = (!content.sizes.is_empty()).then(|| {
        view! {
            <section class="card">
                <h2>"Game sizes"</h2>
                <ul class="rows">{sizes.collect_view()}</ul>
            </section>
        }
    });
    view! {
        <div class="halves">
            <section class="card">
                <h2 id="numbers">"Characters for each character type"</h2>
                {setup}
            </section>
            {sizes}
        </div>
    }
}

#[component]
fn Characters<'a>(kind: Kind, content: &'a Content) -> impl IntoView {
    // A script's page shows what the script lists, and not the rest of its pack.
    let listed = |character: &&Character| kind == Kind::Pack || character.on_script;
    let total = content.characters.iter().filter(listed).count();
    let character_types = content.character_types.iter().filter_map(|character_type| {
        let characters: Vec<_> = content
            .characters
            .iter()
            .filter(listed)
            .filter(|character| character.character_type == character_type.id)
            .map(|character| view! { <CharacterItem character content/> })
            .collect();
        (!characters.is_empty()).then(|| {
            view! {
                <h3>{format!("{} ({})", character_type.name, characters.len())}</h3>
                <ul class="character-list" style:--type=character_type.color.clone()>{characters}</ul>
            }
        })
    });
    let none = (total == 0).then(|| {
        view! { <p>"This pack has no characters of its own. Scripts for it bring theirs."</p> }
    });
    view! {
        <section class="card">
            <h2>{format!("Characters ({total})")}</h2>
            {none}
            {character_types.collect_view()}
        </section>
    }
}

#[component]
fn CharacterItem<'a>(character: &'a Character, content: &'a Content) -> impl IntoView {
    let on = |title: &'static str, steps: &[NightStep]| {
        let step = steps
            .iter()
            .find(|step| step.character && step.id == character.id)?;
        let text = step.reminder.clone();
        let text = text.unwrap_or_else(|| "Wakes, without instructions.".into());
        Some(view! { <p class="note"><strong>{title}</strong> " " {text}</p> })
    };
    let picture = character.image.clone().map(|link| {
        let failed = RwSignal::new(false);
        view! {
            <Show when=move || !failed.get()>
                <img
                    referrerpolicy="no-referrer"
                    loading="lazy"
                    src=link.clone()
                    alt=""
                    on:error=move |_| failed.set(true)
                />
            </Show>
        }
    });
    let reminders = (!character.labels.is_empty()).then(|| {
        let labels = character.labels.join(", ");
        view! { <p class="note"><strong>"Reminder tokens:"</strong> " " {labels}</p> }
    });
    let chooses = character.chooses_assignments().then(|| {
        view! {
            <p class="note">"While this is in play, the storyteller may choose who gets which character."</p>
        }
    });
    let sides = character.lets_repeat().into_iter();
    let sides = sides.map(|side| content.sides.name(side).to_lowercase());
    let sides = sides.collect::<Vec<_>>().join(" and ");
    let lets_repeat = (!sides.is_empty()).then(|| {
        view! {
            <p class="note">
                {format!("While this is in play, several players can have the same {sides} character.")}
            </p>
        }
    });
    let dealing = [
        (character.changes_setup, "It changes the setup."),
        (
            character.never_dealt(),
            "It is never assigned. The storyteller gives it to a player once the game has started.",
        ),
        (character.repeats(), "Several players can have it."),
    ];
    let replaces = character.replaces_with().map(|label| {
        view! {
            <p class="note">
                {format!(
                    "Whoever has its reminder token “{label}” is shown as this character in the final reveal.",
                )}
            </p>
        }
    });
    let dealing = dealing
        .into_iter()
        .filter(|(is, _)| *is)
        .map(|(_, what)| view! { <p class="note">{what}</p> })
        .collect_view();
    view! {
        <li>
            {picture}
            <div>
                <h4>{character.name.clone()} " " <code>{character.id.clone()}</code></h4>
                <p>{character.ability.clone()}</p>
                {on("First night:", &content.first_night)}
                {on("Other nights:", &content.other_night)}
                {reminders}
                {chooses}
                {lets_repeat}
                {replaces}
                {dealing}
            </div>
        </li>
    }
}

#[component]
fn Pairs<'a>(content: &'a Content) -> impl IntoView {
    let name = |id: &String| {
        content
            .character(id)
            .map(|character| character.name.clone())
    };
    let rules = content.pair_rules.iter().map(|rule| {
        let names = rule.characters.iter().filter_map(name).collect::<Vec<_>>();
        view! {
            <li>
                <strong>{names.join(" and ")}</strong>
                <p class="note">{rule.text.clone()}</p>
            </li>
        }
    });
    let rules = rules.collect_view();
    (!content.pair_rules.is_empty()).then(|| {
        view! {
            <section class="card">
                <h2>{format!("Pair rules ({})", content.pair_rules.len())}</h2>
                <ul class="pair-rules">{rules}</ul>
            </section>
        }
    })
}

/// The messages that storytellers can start from at night.
#[component]
fn Messages<'a>(content: &'a Content) -> impl IntoView {
    let general = content.messages.iter().map(|preset| preset.name.clone());
    let own = content.characters.iter().flat_map(|character| {
        let presets = character.messages.iter();
        presets.map(|preset| format!("{}: {}", character.name, preset.name))
    });
    let all: Vec<String> = general.chain(own).collect();
    (!all.is_empty()).then(|| {
        let names = all.iter().map(|name| view! { <li>{name.clone()}</li> });
        view! {
            <section class="card">
                <h2>{format!("Night messages ({})", all.len())}</h2>
                <ul>{names.collect_view()}</ul>
            </section>
        }
    })
}

#[component]
fn Night<'a>(title: &'static str, steps: &'a [NightStep]) -> impl IntoView {
    let body = if steps.is_empty() {
        view! { <p>"Nothing happens."</p> }.into_any()
    } else {
        let steps = steps.iter().map(|step| {
            view! {
                <li>
                    <strong>{step.name.clone()}</strong>
                    {step.reminder.clone().map(|text| view! { <p class="note">{text}</p> })}
                </li>
            }
        });
        view! { <ol class="order">{steps.collect_view()}</ol> }.into_any()
    };
    view! {
        <section class="card">
            <h2>{title}</h2>
            {body}
        </section>
    }
}
