//! Choosing one character for a seat.

use leptos::html::Input;
use leptos::prelude::*;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::{Character, Side, TypeKind};
use lots_types::sessions::game::Phase;
use uuid::Uuid;

use super::desk::{Desk, find, held, in_play};
use super::dialogs::Ask;
use super::faces::{Printed, on_side};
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

/// Which characters are listed while nothing is searched for.
#[derive(Clone, Copy, PartialEq)]
enum Listed {
    /// Those of the script, and whoever else is in play.
    Available,
    Travellers,
}

#[component]
fn Characters(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let board = untrack(|| desk.board());
    let found = find(&board, seat);
    // A storyteller's own, which some abilities give them.
    let teller = found.is_none() && board.storytellers.iter().any(|one| one.id == seat);
    let now = found
        .and_then(|seat| seat.character.clone())
        .or_else(|| held(&board, seat).and_then(|held| held.character.clone()));
    let here = in_play(&board);
    let own = untrack(|| desk.own_seat().get() == Some(seat));
    let traveller = found.is_some_and(|seat| seat.traveller);
    // Until they are assigned, players only get theirs by assigning them, unless
    // the storyteller chooses who gets which.
    let dealt = found.is_some_and(|seat| seat.dealt.is_some());
    let waiting =
        !teller && desk.runs() && board.phase == Phase::Setup && !dealt && !board.may_assign;
    let mut character_types = Vec::new();
    if !waiting {
        character_types.extend(desk.character_types(TypeKind::Player));
    }
    // A player can note another traveller for a traveller's seat.
    if desk.runs() || traveller {
        character_types.extend(desk.character_types(TypeKind::Traveller));
    }
    if teller {
        character_types.extend(desk.character_types(TypeKind::Mutator));
    }
    let available = {
        let (now, here) = (now.clone(), here.clone());
        // Players don't know who else is in play.
        move |one: &Character| {
            one.on_script
                || now.as_ref() == Some(&one.id)
                || (desk.runs() && here.contains(&one.id))
        }
    };
    if !desk.runs() {
        let content = desk.content();
        let kind = |one: &Character| content.kind_of(&one.id);
        for (_, characters) in &mut character_types {
            characters.retain(|one| {
                available(one) || (traveller && kind(one) == Some(TypeKind::Traveller))
            });
        }
    }
    character_types.retain(|(_, characters)| !characters.is_empty());
    let tab_of = move |one: &Character| {
        if available(one) {
            return Some(Listed::Available);
        }
        let kind = desk.content().kind_of(&one.id);
        (kind == Some(TypeKind::Traveller)).then_some(Listed::Travellers)
    };

    // Without one, it is the usual one of whichever character is chosen.
    let side = RwSignal::new(None::<Side>);
    let send = move |character: Option<String>| {
        desk.changing.set(None);
        let content = desk.content();
        let usual = character.as_ref().and_then(|id| content.side_of(id));
        let chosen = side.get_untracked();
        if desk.runs() {
            let nobody = character.is_none();
            // This gives them its usual alignment as well.
            desk.send(Command::SetCharacter { seat, character });
            if !teller && chosen.is_some() && (nobody || chosen != usual) {
                let alignment = chosen;
                desk.send(Command::SetAlignment { seat, alignment });
            }
        } else if own {
            let nobody = character.is_none();
            desk.own_set.set_value(desk.link.now.get_untracked());
            desk.send(Command::SetOwnCharacter { character });
            if chosen.is_some() || !nobody {
                let alignment = chosen.or(usual);
                desk.send(Command::SetOwnAlignment { alignment });
            }
        } else {
            let alignment = chosen.or(usual);
            desk.send(Command::Suspect {
                seat,
                character,
                alignment,
            });
        }
    };
    let turn = move |_| {
        side.update(|side| {
            *side = match side {
                None => Some(Side::Good),
                Some(Side::Good) => Some(Side::Evil),
                Some(Side::Evil) => None,
            };
        });
    };

    let called = move || {
        let side = side.get();
        side.map_or_else(|| "regular".to_string(), |side| desk.side_name(side))
    };
    let vowel = |letter: char| "AEIOUaeiou".contains(letter);

    let search = RwSignal::new(String::new());
    let wanted = Memo::new(move |_| search.with(|text| text.trim().to_lowercase()));
    let listed = RwSignal::new(Listed::Available);
    let field = NodeRef::<Input>::new();
    Effect::new(move |_| {
        if let Some(field) = field.get().filter(|_| super::has_keyboard()) {
            let _ = field.focus();
        }
    });

    let all = character_types
        .iter()
        .flat_map(|(_, characters)| characters);
    let all = all.map(|one| (one.name.to_lowercase(), tab_of(one)));
    let all = StoredValue::new(all.collect::<Vec<_>>());
    let shows = move |name: &str, tab: Option<Listed>| {
        let listed = listed.get();
        // Searching finds every character, whichever are listed.
        wanted.with(|wanted| match wanted.as_str() {
            "" => tab == Some(listed),
            wanted => name.contains(wanted),
        })
    };
    let nothing = Memo::new(move |_| {
        wanted.track();
        listed.track();
        !all.with_value(|all| all.iter().any(|(name, tab)| shows(name, *tab)))
    });

    let is = now.clone();
    let tile = move |character: Character| {
        let pressed = is.as_ref() == Some(&character.id);
        // Players can't know.
        let here = desk.runs() && !pressed && here.contains(&character.id);
        let tab = tab_of(&character);
        let id = character.id.clone();
        let name = character.name.to_lowercase();
        let about = character.ability.clone();
        let hidden = move || !shows(&name, tab);
        view! {
            <li hidden=hidden>
                <button
                    type="button"
                    class="tile"
                    title=about
                    aria-pressed=pressed.to_string()
                    on:click=move |_| send(Some(id.clone()))
                >
                    // As it would look on the side chosen above.
                    <span class="disc">
                        {move || {
                            let character = on_side(desk, &character, side.get());
                            view! { <Printed character/> }
                        }}
                    </span>
                    {here.then(|| view! { " " <small>"In play"</small> })}
                </button>
            </li>
        }
    };
    let character_type = |(name, characters): (String, Vec<Character>)| {
        let content = desk.content();
        let character_type = characters
            .first()
            .and_then(|one| content.character_type(&one.character_type));
        let color = character_type.map(|character_type| character_type.color.clone());
        let either =
            character_type.is_some_and(|character_type| character_type.kind == TypeKind::Traveller);
        let tiles = characters.into_iter().map(&tile).collect_view();
        view! {
            <ul class="tiles" class:either=either aria-label=name style:--type=super::look::tint(color)>
                {tiles}
            </ul>
        }
    };
    let none = if desk.runs() {
        "No character"
    } else {
        "Not known"
    };
    // What they were assigned can't go before the game starts.
    let may_clear = !waiting || (traveller && now.is_some());
    let nobody = now.is_none();
    let tab = move |which: Listed, name: &'static str| {
        let pressed = move || wanted.with(String::is_empty) && listed.get() == which;
        let press = move |_| {
            search.set(String::new());
            listed.set(which);
        };
        view! {
            <button type="button" aria-pressed=move || pressed().to_string() on:click=press>
                {name}
            </button>
        }
    };
    view! {
        <div class="chooser cast">
            <header>
                <h2>
                    {teller.then_some("Select a character for ")}
                    <Show when=move || !teller>
                    {move || if called().starts_with(vowel) { "Select an " } else { "Select a " }}
                    <button
                        type="button"
                        class="side"
                        class:good=move || side.get() == Some(Side::Good)
                        class:evil=move || side.get() == Some(Side::Evil)
                        title="Alignment. Regular is the usual one of the character."
                        on:click=turn
                    >
                        {called}
                    </button> " character for "
                    </Show>
                    <strong>{move || if own { "yourself".into() } else { desk.name(seat) }}</strong>
                </h2>
                <input
                    node_ref=field
                    type="search"
                    aria-label="Search characters"
                    placeholder="Search"
                    prop:value=search
                    on:input=move |event| search.set(event_target_value(&event))
                />
            </header>
            {waiting
                .then(|| {
                    view! {
                        <p class="note">
                            "Players get their characters when you assign them. Choose one here \
                             only for a traveller."
                        </p>
                    }
                })}
            <div class="everyone">
                <p class="note" role="status">
                    {move || nothing.get().then_some("Nobody to choose from here.")}
                </p>
                {character_types.into_iter().map(character_type).collect_view()}
                {may_clear
                    .then(|| {
                        view! {
                            <ul class="tiles" hidden=move || !wanted.with(String::is_empty)>
                                <li>
                                    <button
                                        type="button"
                                        class="tile"
                                        aria-label=none
                                        title=none
                                        aria-pressed=nobody.to_string()
                                        on:click=move |_| send(None)
                                    >
                                        <span class="disc"></span>
                                    </button>
                                </li>
                            </ul>
                        }
                    })}
            </div>
            {desk
                .runs()
                .then(|| {
                    view! {
                        <div class="switch" role="group" aria-label="Which characters">
                            {tab(Listed::Available, "Available Characters")}
                            {tab(Listed::Travellers, "Other Travellers")}
                        </div>
                    }
                })}
        </div>
    }
}
