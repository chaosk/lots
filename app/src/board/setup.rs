//! Choosing characters and bluffs, and assigning characters.

use leptos::ev;
use leptos::html::{Button, Section};
use leptos::prelude::*;
use leptos::web_sys::Element;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::{Character, TeamKind};
use lots_types::sessions::game::Phase;
use wasm_bindgen::JsCast;

use super::art::{Icon, Small};
use super::desk::{Desk, Draft, Picking};
use super::faces::Printed;
use super::fields::{Select, with_none};
use super::pairs::PairsAmong;

#[component]
pub fn Setup() -> impl IntoView {
    let desk: Desk = expect_context();
    let chosen = desk.part(|board| board.chosen.clone());
    let players = desk.part(|board| board.players);
    let dealt = desk.part(|board| {
        board
            .seats
            .iter()
            .any(|seat| !seat.traveller && seat.character.is_some())
    });
    let someone = desk.part(|board| !board.sitters.is_empty());
    let size = desk.part(|board| board.size.clone());
    let too_many = move || {
        let content = desk.content();
        let most = content
            .setup
            .keys()
            .next_back()
            .copied()
            .unwrap_or(u32::MAX);
        (players.get() > most).then(|| {
            format!(
                "This rules pack has numbers for up to {most} players. \
                 You could make the others travellers."
            )
        })
    };
    let summary = move || {
        let (characters, players) = (chosen.with(Vec::len), players.get());
        let size = size
            .get()
            .map(|size| format!("{size}. "))
            .unwrap_or_default();
        format!("{size}{characters} of {players} characters chosen.")
    };
    let dealing = StoredValue::new(false);
    let deal = move |_| {
        desk.send(Command::Deal);
        dealing.set_value(true);
    };
    // Everyone's character is worth seeing, once there is one for everyone. The
    // last one chosen may still be on its way when this is pressed.
    Effect::new(move |_| {
        desk.link.answers.track();
        if !dealing.get_value() || !desk.link.settled() {
            return;
        }
        dealing.set_value(false);
        let characters = chosen.with_untracked(Vec::len);
        if characters > 0 && characters == players.get_untracked() as usize {
            desk.picking.set(None);
            // The circle is what to look at now.
            desk.hide();
        }
    });
    let picking = move || desk.picks() == Some(Picking::Characters);
    let turn = move |_| {
        let picking = untrack(picking);
        desk.picking.set((!picking).then_some(Picking::Characters));
    };
    view! {
        <h2>"Characters in play"</h2>
        <p role="status">{summary}</p>
        <p class="note">{too_many}</p>
        <div class="actions">
            <button
                type="button"
                class="quiet"
                aria-expanded=move || picking().to_string()
                on:click=turn
            >
                "Choose characters"
            </button>
        </div>
        <Assigned/>
        <div class="deal">
            <Tally chosen/>
            <button type="button" on:click=deal>
                {move || if dealt.get() { "Assign again" } else { "Assign characters" }}
            </button>
        </div>
        <Show when=move || someone.get()>
            <p class="note">
                "Everyone sitting here sees their character at once. Later changes are never sent."
            </p>
        </Show>
        <PairsAmong characters=chosen/>
    }
}

/// As many tokens as a row has at most, when there is space for them.
const ROW: usize = 7;

/// Any order is as likely as any other, for which this is random enough.
fn shuffle<T>(things: &mut [T]) {
    for last in (1..things.len()).rev() {
        let pick = js_sys::Math::random() * (last + 1) as f64;
        things.swap(last, pick as usize);
    }
}

/// Pressing beside the characters closes them, and so does Escape. What is used
/// along with them doesn't: the controls, the trays and the sheets.
fn dismiss(desk: Desk) {
    let pressed = window_event_listener(ev::click, move |event| {
        let target = event.target();
        let Some(target) = target.and_then(|target| target.dyn_into::<Element>().ok()) else {
            return;
        };
        let inside = target.closest(".picker, .side, .trays, .sheets, .notices, dialog");
        // What has gone because it was pressed was beside nothing.
        if target.is_connected() && inside.ok().flatten().is_none() {
            desk.picking.set(None);
        }
    });
    let escaped = window_event_listener(ev::keydown, move |event| {
        let asked = document().query_selector("dialog[open]").ok().flatten();
        if event.key() == "Escape" && asked.is_none() {
            desk.picking.set(None);
        }
    });
    on_cleanup(move || {
        pressed.remove();
        escaped.remove();
    });
}

/// Every character that a player can have, as tokens over the circle. Their text is
/// in the characters sheet, and shown when pointing at one.
#[component]
pub fn Picker(picking: Picking) -> impl IntoView {
    let desk: Desk = expect_context();
    let chosen = desk.part(move |board| match picking {
        Picking::Characters => board.chosen.clone(),
        Picking::Bluff(_) => board.bluffs.clone(),
    });
    let draft = Draft::of(desk, chosen);
    dismiss(desk);
    let picker = NodeRef::<Section>::new();
    let (label, bluffs) = match picking {
        Picking::Characters => ("Choose characters", false),
        Picking::Bluff(_) => ("Select a bluff", true),
    };
    // On a phone it opens above what was pressed, so it has to come into view.
    Effect::new(move |_| {
        if let Some(picker) = picker.get().filter(|_| bluffs) {
            let _ = picker.focus();
        }
    });
    let mut teams = desk.teams(TeamKind::Player);
    for (_, characters) in &mut teams {
        characters.retain(|character| character.on_script);
    }
    teams.retain(|(_, characters)| !characters.is_empty());
    // The tokens are as large as lets all of them fit.
    let rows = teams.iter();
    let rows: usize = rows
        .map(|(_, characters)| characters.len().div_ceil(ROW))
        .sum();
    let shuffles = RwSignal::new(0);
    let teams = teams.into_iter();
    let teams = teams
        .map(|(team, characters)| view! { <Team team characters picking chosen draft shuffles/> })
        .collect_view();
    // For a storyteller who would rather not choose by habit. Opening this again
    // brings the script's order back.
    let shuffle = (desk.runs() && !bluffs).then(|| {
        view! {
            <button
                type="button"
                class="quiet"
                title="Put each team in a random order"
                on:click=move |_| shuffles.update(|count| *count += 1)
            >
                "Shuffle"
            </button>
        }
    });
    view! {
        <section class="picker" aria-label=label node_ref=picker tabindex=bluffs.then_some("-1")>
            <header>
                <h2>{label}</h2>
                {shuffle}
                <button
                    type="button"
                    class="quiet close"
                    aria-label="Close"
                    title="Close"
                    on:click=move |_| desk.picking.set(None)
                >
                    <Small icon=Icon::Remove/>
                </button>
            </header>
            <fieldset disabled=move || !desk.live() style:--rows=rows.to_string()>
                {teams}
            </fieldset>
        </section>
    }
}

/// How many of each team there are and should be, always in view.
#[component]
fn Tally(chosen: Memo<Vec<String>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let usual = desk.part(|board| board.usual.clone());
    let counts = move || {
        let content = desk.content();
        let players = content.teams.iter();
        let players = players.filter(|team| team.kind == TeamKind::Player);
        players
            .map(|team| {
                let count = chosen.with(|chosen| {
                    let of_team = |character: &&String| {
                        content
                            .character(character)
                            .is_some_and(|character| character.team == team.id)
                    };
                    chosen.iter().filter(of_team).count()
                });
                let wanted = usual.with(|usual| usual.as_ref()?.get(&team.id).copied());
                let wanted = wanted.map(|wanted| format!(" of {wanted}"));
                view! {
                    <li style:--team=team.color.clone()>
                        {team.name.clone()} " "
                        <strong>{count} {wanted}</strong>
                    </li>
                }
            })
            .collect_view()
    };
    // The numbers can't follow an ability, so the storyteller has to.
    let changing = move || {
        let content = desk.content();
        let mut names: Vec<String> = chosen.with(|chosen| {
            let characters = chosen
                .iter()
                .filter_map(|character| content.character(character));
            let characters = characters.filter(|character| character.changes_setup);
            characters.map(|character| character.name.clone()).collect()
        });
        names.dedup();
        (!names.is_empty()).then(|| {
            let verb = if names.len() == 1 {
                "changes"
            } else {
                "change"
            };
            format!(
                "{} {verb} the setup. Adjust the numbers yourself.",
                names.join(" and ")
            )
        })
    };
    let mutators = desk.part(|board| board.mutators.clone());
    let unexplained = move || {
        let characters = chosen
            .with(|chosen| mutators.with(|mutators| desk.content().unexplained(chosen, mutators)));
        let names: Vec<String> = characters
            .iter()
            .map(|character| desk.character_name(character))
            .collect();
        (!names.is_empty()).then(|| {
            format!(
                "Chosen more than once, which nothing allows now: {}.",
                names.join(", ")
            )
        })
    };
    view! {
        <ul class="tally">{counts}</ul>
        <p class="warned" role="status">{unexplained}</p>
        <p class="warned" role="status">{changing}</p>
    }
}

#[component]
fn Team(
    team: String,
    characters: Vec<Character>,
    picking: Picking,
    chosen: Memo<Vec<String>>,
    draft: Draft,
    /// How often they were shuffled.
    shuffles: RwSignal<u32>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let id = characters
        .first()
        .map(|character| character.team.clone())
        .unwrap_or_default();
    let team_id = StoredValue::new(id.clone());
    let usual = desk.part(move |board| board.usual.as_ref()?.get(&id).copied());
    let ids: Vec<String> = characters
        .iter()
        .map(|character| character.id.clone())
        .collect();
    let count = move || {
        chosen.with(|chosen| {
            chosen
                .iter()
                .filter(|character| ids.contains(character))
                .count()
        })
    };
    let count = move || match (picking, usual.get()) {
        // Bluffs can be of any team.
        (Picking::Bluff(_), _) => String::new(),
        (_, Some(usual)) => format!("{} of {usual}", count()),
        (_, None) => count().to_string(),
    };
    let color = desk
        .content()
        .team(&team_id.get_value())
        .map(|team| team.color.clone());
    // Rows of about the same length, and not one token alone in the last.
    let rows = characters.len().div_ceil(ROW);
    let row = characters.len().div_ceil(rows.max(1));
    let characters = RwSignal::new(characters);
    Effect::new(move |_| {
        if shuffles.get() > 0 {
            characters.update(|characters| shuffle(characters));
        }
    });
    view! {
        <section class="team" style:--team=color style:--row=row.to_string()>
            <h3>{team} " " <span class="note">{count}</span></h3>
            <ul class="tiles">
                <For
                    each=move || characters.get()
                    key=|character| character.id.clone()
                    let(character)
                >
                    <Choice character picking chosen draft/>
                </For>
            </ul>
        </section>
    }
}

#[component]
fn Choice(
    character: Character,
    picking: Picking,
    chosen: Memo<Vec<String>>,
    draft: Draft,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let place = match picking {
        Picking::Characters => None,
        Picking::Bluff(place) => Some(place),
    };
    let bluffs = place.is_some();
    let id = StoredValue::new(character.id.clone());
    let send = move |characters| {
        desk.send(match picking {
            Picking::Characters => Command::ChooseCharacters { characters },
            Picking::Bluff(_) if desk.plays() => Command::SetOwnBluffs { characters },
            Picking::Bluff(_) => Command::SetBluffs { characters },
        });
    };
    let in_play = desk.part(move |board| {
        // Players can't know.
        bluffs
            && desk.runs()
            && id.with_value(|id| {
                let mut seats = board.seats.iter();
                seats.any(|seat| seat.character.as_ref() == Some(id))
                    || (board.phase == Phase::Setup && board.chosen.contains(id))
            })
    });
    let count = Memo::new(move |_| {
        id.with_value(|id| chosen.with(|chosen| chosen.iter().filter(|one| *one == id).count()))
    });
    // The one in this place, where only one is being chosen.
    let here = move || {
        id.with_value(|id| chosen.with(|chosen| chosen.get(place?).map(|one| one == id)))
            .unwrap_or_default()
    };
    let toggle = move |_| {
        let id = id.get_value();
        let characters = draft.change(|characters| {
            if let Some(place) = place {
                match characters.get_mut(place) {
                    // Pressing the same one again leaves the place empty.
                    Some(one) if *one == id => drop(characters.remove(place)),
                    Some(one) => *one = id,
                    None => characters.push(id),
                }
            } else if characters.contains(&id) {
                characters.retain(|character| *character != id);
            } else {
                characters.push(id);
            }
        });
        send(characters);
        if bluffs {
            desk.picking.set(None);
        }
    };
    let tile = NodeRef::<Button>::new();
    let more = move |_| {
        let characters = draft.change(|characters| characters.push(id.get_value()));
        send(characters);
    };
    let fewer = move |_| {
        let characters = draft.change(|characters| {
            let last = id.with_value(|id| characters.iter().rposition(|character| character == id));
            last.map(|at| characters.remove(at));
        });
        // The server may not have answered an earlier press yet, so this asks the list.
        let none = id.with_value(|id| !characters.contains(id));
        if none && let Some(tile) = tile.get_untracked() {
            // The buttons go, so the keyboard needs somewhere to be.
            let _ = tile.focus();
        }
        send(characters);
    };
    let mutators = desk.part(|board| board.mutators.clone());
    let may_repeat = Memo::new(move |_| {
        let content = desk.content();
        mutators.with(|mutators| {
            chosen.with(|chosen| {
                id.with_value(|id| content.may_repeat(id, mutators.iter().chain(chosen)))
            })
        })
    });
    // More than one can be left from before something else went.
    let counted =
        Memo::new(move |_| !bluffs && (count.get() > 1 || (count.get() > 0 && may_repeat.get())));
    let (one_more, one_fewer) = (
        format!("One more {}", character.name),
        format!("One fewer {}", character.name),
    );
    // The rest is about choosing what players get.
    let never = character.never_dealt && !bluffs;
    let warns = character.changes_setup && !bluffs;
    let about = if never {
        Some("This is never assigned. Give it to a player once the game has started.")
    } else if character.repeats && !bluffs {
        Some("Several players can have this.")
    } else {
        None
    };
    let mark = if never {
        Some("Not assigned")
    } else {
        warns.then_some("Changes setup")
    };
    let text = [Some(character.ability.as_str()), about];
    let text = text.into_iter().flatten().collect::<Vec<_>>().join(" ");
    // Two places can't have the same one.
    let taken = move || bluffs && count.get() > 0 && !here();
    let mark = move || match (in_play.get(), taken()) {
        (true, _) => Some("In play"),
        (_, true) => Some("Chosen"),
        _ => mark,
    };
    let printed = character.clone();
    view! {
        <li>
            <button
                type="button"
                node_ref=tile
                class="tile"
                // One that came into play after it was chosen can still be taken away.
                disabled=move || never || taken() || (in_play.get() && count.get() == 0)
                title=text
                aria-pressed=move || {
                    (if bluffs { here() } else { count.get() > 0 }).to_string()
                }
                on:click=toggle
            >
                <span class="disc">
                    <Printed character=printed/>
                </span>
                {move || mark().map(|mark| view! { " " <small>{mark}</small> })}
            </button>
            <Show when=move || counted.get()>
                <span class="copies">
                    <button type="button" aria-label=one_fewer.clone() on:click=fewer>
                        "−"
                    </button>
                    <strong>{count}</strong>
                    <button
                        type="button"
                        aria-label=one_more.clone()
                        disabled=move || !may_repeat.get()
                        on:click=more
                    >
                        "+"
                    </button>
                </span>
            </Show>
        </li>
    }
}

/// Who gets which character, where the storyteller may say so.
#[component]
fn Assigned() -> impl IntoView {
    let desk: Desk = expect_context();
    let allowed = desk.part(|board| board.may_assign);
    let players = desk.part(|board| {
        let players = board.seats.iter().filter(|seat| !seat.traveller);
        players
            .map(|seat| (seat.id, seat.name.clone()))
            .collect::<Vec<_>>()
    });
    let characters = desk.part(|board| {
        let mut characters = board.chosen.clone();
        characters.sort();
        characters.dedup();
        characters
    });
    let options = move || {
        let characters = characters.get().into_iter();
        let named =
            characters.map(|character| (character.clone(), desk.character_name(&character)));
        with_none("At random", named.collect())
    };
    view! {
        <Show when=move || allowed.get()>
            <section>
                <h3>"Who gets what"</h3>
                <p class="note">"Everyone else gets one of the other characters at random."</p>
                <ul class="pairs">
                    <For each=move || players.get() key=Clone::clone let((seat, name))>
                        <li>
                            <label>
                                <span>{name}</span>
                                <Select
                                    value=Signal::derive(move || {
                                        desk.board().assigned.get(&seat).cloned().unwrap_or_default()
                                    })
                                    change=move |character: String| {
                                        desk.send(Command::AssignCharacter {
                                            seat,
                                            character: (!character.is_empty()).then_some(character),
                                        })
                                    }
                                    options=Signal::derive(options)
                                />
                            </label>
                        </li>
                    </For>
                </ul>
            </section>
        </Show>
    }
}
