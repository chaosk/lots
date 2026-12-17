//! What the seats in the circle look like, and what picking one does.

use leptos::prelude::*;
use lots_types::sessions::command::{Command, Says};
use lots_types::sessions::content::{Side, TeamKind};
use lots_types::sessions::game::{Change, Seat};
use lots_types::sessions::view::{Board, Sitter};
use uuid::Uuid;

use super::circle::Circle;
use super::day::{Asking, Idle, OpenVote};
use super::desk::{Desk, Nominating, open_vote, phase_name, side_name, time, voting};
use super::geometry::Landing;
use super::seen::Kind;
use super::sky::Sky;

#[component]
pub fn Seats() -> impl IntoView {
    let desk: Desk = expect_context();
    let order = desk.part(|board| board.seats.iter().map(|seat| seat.id).collect::<Vec<_>>());
    let voting = desk.part(voting);
    // The circle holds still while a vote is open.
    let editing = Signal::derive(move || desk.arranges() && !voting.get() && desk.live());
    let select = move |id: Uuid| {
        let chosen = desk.chosen;
        chosen.update(|chosen| *chosen = (*chosen != Some(id)).then_some(id));
    };
    let pick = move |id: Uuid| {
        match desk.kind {
            Kind::Storyteller => {}
            Kind::Spectator if untrack(|| desk.is_free(id)) => {
                return desk.send(Command::Sit { seat: id });
            }
            _ => return select(id),
        }
        let vote =
            open_vote(&untrack(|| desk.board())).map(|vote| (vote.id, vote.voters.contains(&id)));
        match vote {
            // While a vote is open, a tap is a vote.
            Some((nomination, voted)) => desk.send(Command::SetVoter {
                nomination,
                seat: id,
                voted: !voted,
            }),
            None => {
                let (nominator, nominee) = match untrack(|| desk.nominates()) {
                    Some(Nominating::By(who)) => (who, id),
                    Some(Nominating::Whom(whom)) => (id, whom),
                    None => return select(id),
                };
                desk.nominating.set(None);
                desk.send(Command::Nominate { nominator, nominee });
            }
        }
    };
    let land = move |(seat, landing): (Uuid, Landing)| {
        let order = order.get_untracked();
        desk.send(match landing {
            Landing::Swap(place) => Command::SwapSeats {
                seats: [seat, order[place]],
            },
            Landing::Move(to) => Command::MoveSeat { seat, to },
        });
    };
    let own = desk.own_seat();
    let pointed = Memo::new(move |_| {
        let pointing = desk
            .pointing
            .get()
            .filter(|pointing| pointing.countdown == 0)?;
        order.with(|order| order.get(pointing.turn % order.len().max(1)).copied())
    });
    let class = move |id: Uuid| {
        let board = desk.board();
        let Some(seat) = board.seats.iter().find(|seat| seat.id == id) else {
            return String::new();
        };
        let vote = open_vote(&board);
        let locked = vote.is_some_and(|vote| {
            let pointer = vote.pointer.as_ref();
            pointer.is_none_or(|pointer| pointer.is_locked(id))
        });
        let mut class = String::new();
        for (name, is) in [
            ("own", own.get() == Some(id)),
            ("guess", is_guess(desk, seat)),
            ("free", desk.kind == Kind::Spectator && desk.is_free(id)),
            ("locked", locked),
            ("pointed", pointed.get() == Some(id)),
            ("dead", seat.dead),
            ("traveller", seat.traveller),
            ("unannounced", seat.unannounced.is_some()),
            ("voted", vote.is_some_and(|vote| vote.voters.contains(&id))),
            ("nominee", vote.is_some_and(|vote| vote.nominee == id)),
        ] {
            if is {
                class.push_str(name);
                class.push(' ');
            }
        }
        class
    };
    let label = move |id: Uuid| describe(desk, id);
    let phase = desk.phase();
    view! {
        <Circle
            seats=order.into()
            editing
            pick
            land
            face=move |id| view! { <Face id/> }.into_any()
            label
            name=move |id| desk.name(id)
            class
            chosen=desk.chosen
            hand=Signal::derive(move || desk.pointing.get().map(|pointing| pointing.turn))
            passing=desk.link.passing
        >
            <Sky phase/>
            <Middle/>
        </Circle>
    }
}

/// A seat in words, for people who don't see it.
fn describe(desk: Desk, id: Uuid) -> String {
    let board = desk.board();
    let Some(seat) = board.seats.iter().find(|seat| seat.id == id) else {
        return String::new();
    };
    let mut words = vec![seat.name.clone()];
    if desk.you().own.as_ref().is_some_and(|own| own.seat == id) {
        words.push("your seat".into());
    }
    match &seat.character {
        Some(character) if is_guess(desk, seat) => {
            words.push(format!("maybe {}", desk.character_name(character)));
        }
        Some(character) => words.push(desk.character_name(character)),
        None if seat.traveller => words.push("traveller".into()),
        // Others know that they don't know.
        None if desk.sees_all() => words.push("no character".into()),
        None => {}
    }
    words.extend(presence(desk, id).map(|presence| presence.to_lowercase()));
    words.extend(unusual_side(desk, seat).map(|side| side_name(side).to_lowercase()));
    if seat.dead {
        let spent = seat.final_vote_spent;
        words.push(if spent { "dead, no vote" } else { "dead" }.into());
    }
    words.extend(seat.unannounced.map(|change| unannounced(change).into()));
    if let Some(vote) = open_vote(&board) {
        let voted = vote.voters.contains(&id);
        words.push(if voted { "voting" } else { "not voting" }.into());
        let pointer = vote.pointer.as_ref();
        if pointer.is_some_and(|pointer| pointer.is_locked(id)) {
            words.push("locked".into());
        }
    }
    if !seat.markers.is_empty() {
        words.push(format!("markers: {}", says_of(seat)));
    }
    words.join(", ")
}

/// Who is there, when that matters. At a table nobody sits in the app, so the
/// storyteller sees it only once someone does.
fn presence(desk: Desk, id: Uuid) -> Option<&'static str> {
    let board = desk.board();
    match board.sitters.get(&id) {
        _ if desk.kind == Kind::Spectator && desk.is_free(id) => Some("Sit here"),
        Some(Sitter::Away { .. }) => Some("Away"),
        Some(Sitter::Here) => None,
        None | Some(Sitter::Nobody) if desk.sees_all() && board.sitters.is_empty() => None,
        None | Some(Sitter::Nobody) => Some("Empty"),
    }
}

/// Whether a character is only what this player thinks.
fn is_guess(desk: Desk, seat: &Seat) -> bool {
    let shown = |board: &Board| {
        let reveal = board.reveal.as_ref();
        reveal.is_some_and(|reveal| reveal.seats.contains(&seat.id))
    };
    let own = || {
        desk.you()
            .own
            .as_ref()
            .is_some_and(|own| own.seat == seat.id)
    };
    desk.plays() && !seat.traveller && seat.character.is_some() && !own() && !shown(&desk.board())
}

/// Worth a word only when the character alone would suggest otherwise.
fn unusual_side(desk: Desk, seat: &Seat) -> Option<Side> {
    let character = seat.character.as_ref();
    let usual = character.and_then(|character| desk.content().side_of(character));
    seat.alignment.filter(|side| Some(*side) != usual)
}

pub fn unannounced(change: Change) -> &'static str {
    match change {
        Change::Death => "death not announced",
        Change::Return => "return not announced",
    }
}

fn says_of(seat: &Seat) -> String {
    let says: Vec<&str> = seat
        .markers
        .iter()
        .map(|marker| match &marker.says {
            Says::Character { label, .. } => label.as_str(),
            Says::Custom { text } => text.as_str(),
        })
        .collect();
    says.join(", ")
}

#[component]
fn Face(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = desk.seat(id);
    let character = Memo::new(move |_| {
        let content = desk.content();
        let character = seat.get()?.character?;
        let color = content.team_of(&character).map(|team| team.color.clone());
        Some((
            content.character(&character)?.clone(),
            color.unwrap_or_default(),
        ))
    });
    let color = move || character.get().map(|(_, color)| color);
    let title = move || match (character.get(), seat.get()) {
        (Some((character, _)), _) => character.name,
        (None, Some(seat)) if seat.traveller => "Traveller".into(),
        _ => String::new(),
    };
    let markers = Memo::new(move |_| seat.get().map(|seat| seat.markers).unwrap_or_default());
    let badges = move || {
        let Some(seat) = seat.get() else {
            return Vec::new();
        };
        let mut badges = Vec::new();
        match seat.unannounced {
            Some(Change::Death) => badges.push(("secret", "Died, secret")),
            Some(Change::Return) => badges.push(("secret", "Back, secret")),
            None => {}
        }
        if seat.dead {
            let spent = seat.final_vote_spent;
            badges.push(("end", if spent { "Dead, no vote" } else { "Dead" }));
        }
        badges.extend(presence(desk, id).map(|presence| ("presence", presence)));
        badges.extend(unusual_side(desk, &seat).map(|side| ("side", side_name(side))));
        badges
    };
    view! {
        <span class="disc" style:--team=color>
            <Picture character/>
            <span class="character" style:--longest=move || longest(&title())>
                {title}
            </span>
        </span>
        <span class="player">{move || seat.get().map(|seat| seat.name)}</span>
        <span class="badges">
            {move || {
                badges()
                    .into_iter()
                    .map(|(class, text)| {
                        view! { <span class=format!("tag {class}")>{text}</span> }
                    })
                    .collect_view()
            }}
        </span>
        <span class="pins" data-count=move || markers.with(Vec::len).to_string()>
            {move || {
                markers
                    .get()
                    .into_iter()
                    .map(|marker| view! { <Pin says=marker.says/> })
                    .collect_view()
            }}
        </span>
    }
}

/// How many letters the longest word of a character's name has, so that it fits.
pub fn longest(name: &str) -> String {
    let words = name.split_whitespace().map(|word| word.chars().count());
    words.max().unwrap_or_default().max(6).to_string()
}

/// A character's picture. Without one, or when it doesn't load, its name does.
#[component]
pub fn Picture(
    #[prop(into)] character: Signal<Option<(lots_types::sessions::content::Character, String)>>,
) -> impl IntoView {
    let failed = RwSignal::new(None::<String>);
    let sees_all = use_context::<Desk>().is_none_or(Desk::sees_all);
    let link = Memo::new(move |_| {
        let link = character.with(|character| {
            let (character, _) = character.as_ref()?;
            // Only the script's pictures are here already. Asking for another one
            // would tell its site something about this game.
            let safe = sees_all || character.on_script;
            character.image.clone().filter(|_| safe)
        })?;
        (failed.get().as_ref() != Some(&link)).then_some(link)
    });
    move || {
        link.get().map(|link| {
            let this = link.clone();
            view! {
                <img
                    // First, because some browsers ask as soon as there is a source.
                    referrerpolicy="no-referrer"
                    src=link
                    alt=""
                    draggable="false"
                    on:error=move |_| failed.set(Some(this.clone()))
                />
            }
        })
    }
}

/// A marker, with whose it is.
#[component]
pub fn Pin(says: Says) -> impl IntoView {
    let desk: Desk = expect_context();
    let (text, character) = match says {
        Says::Character { character, label } => (label, Some(character)),
        Says::Custom { text } => (text, None),
    };
    let color = character.as_ref().and_then(|character| {
        let content = desk.content();
        content.team_of(character).map(|team| team.color.clone())
    });
    let whose = character.map(|character| desk.character_name(&character));
    let own = whose.is_none();
    view! {
        <span class="pin" class:own=own style:--team=color>
            <strong>{text}</strong>
            {whose.map(|whose| view! { <small>{whose}</small> })}
        </span>
    }
}

/// The middle of the circle: an open vote, or how many sit in it while that is
/// being changed.
#[component]
fn Middle() -> impl IntoView {
    let desk: Desk = expect_context();
    // The vote itself, so that nothing is drawn again while it is counted.
    let vote = desk.part(|board| open_vote(board).map(|vote| vote.id));
    let arranging = Memo::new(move |_| desk.arranges());
    let nominating = Memo::new(move |_| desk.nominates());
    view! {
        <div class="state">
            {move || match (vote.get(), arranging.get(), nominating.get()) {
                (Some(id), _, _) => view! { <OpenVote id/> }.into_any(),
                (None, true, _) => view! { <Size/> }.into_any(),
                (None, false, Some(nominating)) => view! { <Asking nominating/> }.into_any(),
                (None, false, None) => view! { <Idle/> }.into_any(),
            }}
        </div>
    }
}

/// How many there are, while that can be changed.
#[component]
fn Size() -> impl IntoView {
    let desk: Desk = expect_context();
    let all = desk.part(|board| board.seats.len());
    let size = desk.part(|board| board.size.clone());
    let players = move || match all.get() {
        0 => "No players yet".into(),
        1 => "1 player".into(),
        all => format!("{all} players"),
    };
    view! {
        <strong>{players}</strong>
        <span>{size}</span>
        <Show when=move || { all.get() > 1 }>
            <small>
                "Drop a seat on the top of another to sit after it, or on its bottom to swap"
            </small>
        </Show>
    }
}

/// Says so while the connection is lost.
#[component]
pub fn Lost() -> impl IntoView {
    let desk: Desk = expect_context();
    view! {
        <span class="trouble" role="status">
            {move || (!desk.live()).then_some("Connection lost. Reconnecting…")}
        </span>
    }
}

/// The corner: whether the connection is lost, and what is played and how
/// the game stands, with the usual characters for its size.
#[component]
pub fn Standing() -> impl IntoView {
    let desk: Desk = expect_context();
    let phase = desk.phase();
    let since = desk.part(|board| board.since);
    let stage = move || {
        let since = since.get().map(|at| format!(" (since {})", time(at)));
        format!("{}{}", phase_name(phase.get()), since.unwrap_or_default())
    };
    let living = desk.part(|board| {
        let living = board.seats.iter().filter(|seat| !seat.dead).count();
        (living, board.seats.len())
    });
    let count = move || {
        let (living, all) = living.get();
        let players = if all == 1 { "player" } else { "players" };
        format!("{living} of {all} {players} alive")
    };
    let spectators = desk.part(|board| board.spectators);
    let watching = move || {
        let count = spectators.get();
        (count > 0).then(|| view! { <span>{format!("{count} watching")}</span> })
    };
    let usual = desk.part(|board| board.usual.clone());
    let players = desk.part(|board| board.players);
    let characters = move || {
        let (players, content) = (players.get(), desk.content());
        let travellers = living.get().1 - players as usize;
        let besides = match travellers {
            0 => None,
            1 => Some("1 traveller besides.".to_string()),
            _ => Some(format!("{travellers} travellers besides.")),
        };
        let Some(usual) = usual.get() else {
            return view! {
                <span>{format!("No usual numbers for {players} players. ")} {besides}</span>
            }
            .into_any();
        };
        let teams = content.teams.iter();
        let teams = teams.filter(|team| team.kind == TeamKind::Player);
        let counts: Vec<_> = teams
            .map(|team| (team, usual.get(&team.id).copied().unwrap_or_default()))
            .collect();
        let short: Vec<_> = counts.iter().map(|(_, count)| count.to_string()).collect();
        let named = counts.into_iter().map(|(team, count)| {
            view! {
                <span class="teamed" style:--team=team.color.clone()>
                    {format!("{count} {} ", team.name)}
                </span>
            }
        });
        view! {
            <span>{format!("Usual characters for {players} players: ")}</span>
            <strong>{short.join(" / ")}</strong>
            {named.collect_view()}
            <span>{besides}</span>
        }
        .into_any()
    };
    let content = desk.content();
    let no_files = content.is_none();
    let plays = (!no_files).then(|| format!("{} · {}", content.script.name, content.pack.name));
    let lost = move || !desk.live();
    view! {
        <div class="standing" class:lost=lost>
            <Lost/>
            {plays.map(|plays| view! { <span class="plays">{plays}</span> })}
            <strong class="stands"><Sky phase/> {stage}</strong>
            <Show when=move || !no_files fallback=move || view! { <span>{count}</span> }>
                <button type="button" class="alive" aria-describedby="usual-characters">
                    {count}
                </button>
                <span id="usual-characters" class="tip" role="tooltip">{characters}</span>
            </Show>
            {watching}
        </div>
    }
}
