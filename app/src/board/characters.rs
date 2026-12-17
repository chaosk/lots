//! Choosing one character for a seat.

use leptos::html::Input;
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::{Character, TeamKind};
use lots_types::sessions::game::Phase;
use uuid::Uuid;

use super::desk::{Desk, find};
use super::dialogs::Ask;
use super::faces::Printed;
use super::motion::last;

#[component]
pub fn ChangeCharacter() -> impl IntoView {
    let desk: Desk = expect_context();
    let changing = desk.changing;
    let now = last(move || changing.get());
    view! {
        <Ask
            open=Signal::derive(move || changing.with(Option::is_some))
            close=move |()| changing.set(None)
            label="Choose a character"
            plain=true
        >
            {move || now.get().map(|seat| view! { <Characters seat/> })}
        </Ask>
    }
}

#[component]
fn Characters(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let board = untrack(|| desk.board());
    let now = find(&board, seat).and_then(|seat| seat.character.clone());
    let here: Vec<String> = board
        .seats
        .iter()
        .filter_map(|seat| seat.character.clone())
        .collect();
    let own = untrack(|| desk.own_seat().get() == Some(seat));
    let traveller = find(&board, seat).is_some_and(|seat| seat.traveller);
    // Until they are assigned, players only get theirs by assigning them.
    let dealt = find(&board, seat).is_some_and(|seat| seat.dealt.is_some());
    let waiting = desk.runs() && board.phase == Phase::Setup && !dealt;
    let mut teams = if waiting {
        Vec::new()
    } else {
        desk.teams(TeamKind::Player)
    };
    if !desk.runs() {
        for (_, characters) in &mut teams {
            characters.retain(|one| one.on_script || now.as_ref() == Some(&one.id));
        }
    } else {
        teams.extend(desk.teams(TeamKind::Traveller));
    }
    teams.retain(|(_, characters)| !characters.is_empty());
    let send = move |character: Option<String>| {
        desk.changing.set(None);
        desk.send(if desk.runs() {
            Command::SetCharacter { seat, character }
        } else if own {
            Command::SetOwnCharacter { character }
        } else {
            let board = untrack(|| desk.board());
            let alignment = find(&board, seat).and_then(|seat| seat.alignment);
            Command::Suspect {
                seat,
                character,
                alignment,
            }
        });
    };
    let search = RwSignal::new(String::new());
    let field = NodeRef::<Input>::new();
    Effect::new(move |_| {
        if let Some(field) = field.get().filter(|_| super::has_keyboard()) {
            let _ = field.focus();
        }
    });
    let is = now.clone();
    let tile = move |character: Character| {
        let pressed = is.as_ref() == Some(&character.id);
        // Players can't know.
        let here = desk.runs() && !pressed && here.contains(&character.id);
        let id = character.id.clone();
        let wanted = character.name.to_lowercase();
        let about = character.ability.clone();
        let hidden = move || !wanted.contains(&search.get().trim().to_lowercase());
        view! {
            <li hidden=hidden>
                <button
                    type="button"
                    class="tile"
                    title=about
                    aria-pressed=pressed.to_string()
                    on:click=move |_| send(Some(id.clone()))
                >
                    <span class="disc">
                        <Printed character/>
                    </span>
                    {here.then(|| view! { " " <small>"In play"</small> })}
                </button>
            </li>
        }
    };
    let team = |(team, characters): (String, Vec<Character>)| {
        let content = desk.content();
        let color = characters.first().and_then(|one| content.team(&one.team));
        let color = color.map(|team| team.color.clone());
        let tiles = characters.into_iter().map(&tile).collect_view();
        view! {
            <section class="team" style:--team=color>
                <h3>{team}</h3>
                <ul class="tiles">{tiles}</ul>
            </section>
        }
    };
    let none = if desk.runs() {
        "No character"
    } else {
        "Not known"
    };
    // What they were assigned can't go before the game starts.
    let may_clear = now.is_some() && (!waiting || traveller);
    view! {
        <div class="chooser">
            <h2>
                {move || {
                    let name = desk.name(seat);
                    if desk.runs() {
                        format!("{name}'s character")
                    } else if own {
                        "Your character".into()
                    } else {
                        format!("What do you think {name} is?")
                    }
                }}
            </h2>
            {waiting
                .then(|| {
                    view! {
                        <p class="note">
                            "Players get their characters when you assign them. Choose one here \
                             only for a traveller."
                        </p>
                    }
                })}
            <div class="row">
                <input
                    node_ref=field
                    type="search"
                    aria-label="Search characters"
                    placeholder="Search"
                    on:input=move |event| search.set(event_target_value(&event))
                />
                {may_clear
                    .then(|| {
                        view! {
                            <button type="button" class="quiet" on:click=move |_| send(None)>
                                {none}
                            </button>
                        }
                    })}
            </div>
            <div class="all-teams">{teams.into_iter().map(team).collect_view()}</div>
        </div>
    }
}
