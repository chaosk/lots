//! What the seats in the circle look like, and what picking one does.

use leptos::prelude::*;
use leptos::web_sys::{Element, HtmlElement};
use lots_types::sessions::command::{Command, Says};
use lots_types::sessions::content::{Character, Side, TeamKind};
use lots_types::sessions::game::{Change, Seat};
use lots_types::sessions::view::{Board, Sitter};
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::art::{Cloth, Curved, Eye, Eyes, Flower, Leaf, PointingHand, RaisedHand, Skull};
use super::chat::TalkTo;
use super::circle::Circle;
use super::day::{Idle, OpenVote};
use super::desk::{Desk, open_vote, phase_name, revealing, side_name, time, voting};
use super::geometry::Landing;
use super::lid::{FinalVote, Lid, Shroud};
use super::motion::last;
use super::reminders::{Cause, Stack, words};
use super::reveal;
use super::seat::{Popover, TakeAway};
use super::seen::Kind;
use super::sky::Moon;

#[component]
pub fn Seats() -> impl IntoView {
    let desk: Desk = expect_context();
    let order = desk.part(|board| board.seats.iter().map(|seat| seat.id).collect::<Vec<_>>());
    let voting = desk.part(voting);
    // The circle holds still while a vote is open.
    let editing = Signal::derive(move || desk.arranges() && !voting.get() && desk.live());
    // Someone who has left has nothing to look at.
    Effect::new(move |_| {
        // Setting it while it is already empty would run this again, forever.
        let Some(chosen) = desk.chosen.get() else {
            return;
        };
        if voting.get() || order.with(|order| !order.contains(&chosen)) {
            desk.chosen.set(None);
        }
    });
    dismiss(desk);
    let shown = move |id: Uuid| reveal::shown(&desk.board(), id);
    let watched = reveal::Watched::new(desk);
    let pick = move |id: Uuid| {
        if let Some(shown) = untrack(|| shown(id)) {
            if desk.runs() && !shown {
                desk.send(Command::RevealSeat { seat: id });
            }
            return;
        }
        // While a vote is open, there is nothing to see on a token or to do to it.
        if untrack(|| super::desk::voting(&desk.board())) {
            return;
        }
        match desk.kind {
            Kind::Spectator if untrack(|| desk.is_free(id)) => {
                desk.send(Command::Sit { seat: id });
            }
            _ => match untrack(|| desk.nominates()) {
                Some(nominator) if nominator != id => {
                    desk.chosen.set(None);
                    desk.send(Command::Nominate {
                        nominator,
                        nominee: id,
                    });
                }
                _ => {
                    let chosen = desk.chosen;
                    chosen.update(|chosen| *chosen = (*chosen != Some(id)).then_some(id));
                }
            },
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
        if let Some(shown) = reveal::shown(&board, id) {
            return reveal::class(desk, watched, id, shown);
        }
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
            ("over", vote.is_some()),
            ("aimed", aimed(desk, id)),
            ("pointed", pointed.get() == Some(id)),
            ("dead", seat.dead),
            ("traveller", seat.traveller),
            ("unannounced", seat.unannounced.is_some()),
            ("voted", vote.is_some_and(|vote| vote.voters.contains(&id))),
            ("nominee", vote.is_some_and(|vote| vote.nominee == id)),
            ("marked", board.marked == Some(id)),
            ("raising", board.hands.contains(&id)),
        ] {
            if is {
                class.push_str(name);
                class.push(' ');
            }
        }
        class
    };
    let label = move |id: Uuid| match shown(id) {
        Some(shown) => reveal::describe(desk, id, shown),
        None => describe(desk, id),
    };
    let parties = Memo::new(move |_| {
        let board = desk.board();
        let vote = open_vote(&board)?;
        let place = |id: Uuid| order.with(|order| order.iter().position(|seat| *seat == id));
        Some((place(vote.nominator)?, place(vote.nominee)?))
    });
    let revealing = desk.part(revealing);
    let extras = move |id: Uuid| {
        view! {
            <Show when=move || !revealing.get()>
                <Popover id/>
                {desk.runs().then(|| view! { <Lid seat=id/> <TakeAway seat=id/> <Cause seat=id/> })}
                <FinalVote seat=id/>
                <Stack seat=id/>
                <TalkTo seat=id/>
            </Show>
        }
        .into_any()
    };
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
            extras=Callback::new(extras)
            hand=desk.swept
            parties
            passing=desk.link.passing
            measured=desk.token
        >
            <Middle/>
        </Circle>
    }
}

/// Who runs the game, at the edge of the board, whatever else is open.
#[component]
pub fn Tellers() -> impl IntoView {
    let desk: Desk = expect_context();
    let tellers = desk.part(|board| board.storytellers.clone());
    let each = move || {
        let names = tellers.get().into_iter().map(|teller| teller.name);
        names.enumerate().collect::<Vec<_>>()
    };
    let away = move |at: usize| tellers.with(|all| all.get(at).is_some_and(|one| one.away));
    view! {
        <Show when=move || tellers.with(|all| !all.is_empty())>
            <ul
                class="tellers"
                aria-label="Storytellers"
                style:--token=move || format!("{:.1}px", desk.token.get())
            >
                <For each=each key=|(at, name)| (*at, name.clone()) let:((at, name))>
                    <li>
                        <span class="teller-disc">
                            <Eyes/>
                        </span>
                        <span class="player">{name}</span>
                        <Show when=move || away(at)>
                            <span class="tag presence">{DISCONNECTED}</span>
                        </Show>
                        <TalkTo/>
                    </li>
                </For>
            </ul>
        </Show>
    }
}

/// Whether a press on this seat nominates its player.
fn aimed(desk: Desk, id: Uuid) -> bool {
    desk.nominates().is_some_and(|who| who != id)
}

/// Pressing beside what is open closes it, and so does Escape.
fn dismiss(desk: Desk) {
    let close = move || {
        if !untrack(|| desk.arranges()) {
            desk.chosen.set(None);
        }
        desk.opened.close();
        desk.talking.set(false);
    };
    let pressed = window_event_listener(leptos::ev::pointerdown, move |event| {
        let open = desk.chosen.with_untracked(Option::is_some)
            || desk.opened.any()
            || desk.talking.get_untracked();
        let target = event.target();
        let target = target.and_then(|target| target.dyn_into::<Element>().ok());
        let inside = |target: Element| {
            let found = target.closest(".popover, .token, .lid, .reminders, .talk-to, dialog");
            found.ok().flatten().is_some()
        };
        if open && !target.is_some_and(inside) {
            close();
        }
    });
    let escaped = window_event_listener(leptos::ev::keydown, move |event| {
        let asked = document().query_selector("dialog[open]").ok().flatten();
        if event.key() != "Escape" || asked.is_some() {
            return;
        }
        // The keyboard goes back to the token.
        let chosen = desk.chosen.get_untracked();
        let token = chosen.map(|id| format!("[data-seat='{id}']"));
        let token = token.and_then(|token| document().query_selector(&token).ok().flatten());
        close();
        if let Some(token) = token.and_then(|token| token.dyn_into::<HtmlElement>().ok()) {
            let _ = token.focus();
        }
    });
    on_cleanup(move || {
        pressed.remove();
        escaped.remove();
    });
}

/// A seat in words, for people who don't see it.
fn describe(desk: Desk, id: Uuid) -> String {
    let board = desk.board();
    let Some(seat) = board.seats.iter().find(|seat| seat.id == id) else {
        return String::new();
    };
    let mut said = vec![seat.name.clone()];
    said.extend(board.pronouns.get(&id).cloned());
    if desk.you().own.as_ref().is_some_and(|own| own.seat == id) {
        said.push("your seat".into());
    }
    match &seat.character {
        Some(character) if is_guess(desk, seat) => {
            said.push(format!("maybe {}", desk.character_name(character)));
        }
        Some(character) => said.push(desk.character_name(character)),
        None if seat.traveller => said.push("traveller".into()),
        // Others know that they don't know.
        None if desk.sees_all() => said.push("no character".into()),
        None => {}
    }
    said.extend(presence(desk, id).map(|presence| presence.to_lowercase()));
    said.extend(unusual_side(desk, seat).map(|side| side_name(side).to_lowercase()));
    said.extend(reveal::played_as(desk, id).map(|played| format!("played as {played}")));
    if seat.dead {
        let spent = seat.final_vote_spent;
        said.push(if spent { "dead, no vote" } else { "dead" }.into());
    }
    said.extend(seat.unannounced.map(|change| unannounced(change).into()));
    if let Some(vote) = open_vote(&board) {
        let voted = vote.voters.contains(&id);
        said.push(if voted { "voting" } else { "not voting" }.into());
        let pointer = vote.pointer.as_ref();
        if let Some(pointer) = pointer.filter(|pointer| pointer.is_locked(id)) {
            said.push("locked".into());
            let count = pointer.count_at(id, &vote.voters);
            said.extend(count.map(|count| format!("vote {count}")));
        }
    }
    if board.marked == Some(id) {
        said.push("marked for execution".into());
    }
    if board.hands.contains(&id) {
        said.push("hand up".into());
    }
    if !seat.markers.is_empty() {
        said.push(format!("reminder tokens: {}", says_of(seat)));
    }
    said.join(", ")
}

/// Below the name of someone who has a part here but no connection.
const DISCONNECTED: &str = "Disconnected";

/// Who is there, when that matters. At a table nobody sits in the app, so the
/// storyteller sees it only once someone does.
fn presence(desk: Desk, id: Uuid) -> Option<&'static str> {
    let board = desk.board();
    match board.sitters.get(&id) {
        _ if desk.kind == Kind::Spectator && desk.is_free(id) => Some("Sit here"),
        Some(Sitter::Away { .. }) => Some(DISCONNECTED),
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
/// How a seat's token looks: its character, with the picture for its side, the
/// colour of its team, and the side that colours its ring.
#[derive(Clone, PartialEq)]
struct Looks {
    character: lots_types::sessions::content::Character,
    color: String,
    side: Option<Side>,
}

/// What the leaves around a token say about its character.
#[derive(Clone, Copy, PartialEq)]
struct Said {
    first_night: bool,
    other_nights: bool,
    reminders: usize,
    setup: bool,
}

fn leaves(desk: Desk, character: &Character) -> Option<Said> {
    let content = desk.content();
    let wakes = |steps: &[lots_types::sessions::content::NightStep]| {
        steps
            .iter()
            .any(|step| step.character && step.id == character.id)
    };
    Some(Said {
        first_night: wakes(&content.first_night),
        other_nights: wakes(&content.other_night),
        reminders: character.labels.len().min(9),
        setup: character.changes_setup,
    })
}

/// Left: it wakes on the first night. Right: on the other nights. Above: one for
/// each reminder token it has. A flower, below: it changes the setup.
#[component]
fn Leaves(leaves: Said) -> impl IntoView {
    let mut at: Vec<f64> = Vec::new();
    if leaves.first_night {
        at.push(-90.0);
    }
    if leaves.other_nights {
        at.push(90.0);
    }
    let count = leaves.reminders as f64;
    for one in 0..leaves.reminders {
        at.push((one as f64 - (count - 1.0) / 2.0) * 17.0);
    }
    view! {
        <span class="leaves" aria-hidden="true">
            {at
                .into_iter()
                .map(|angle| {
                    view! {
                        <span class="on-edge" style:--at=format!("{angle}deg")>
                            <Leaf/>
                        </span>
                    }
                })
                .collect_view()}
            {leaves
                .setup
                .then(|| {
                    view! {
                        <span class="on-edge bloom" style:--at="128deg">
                            <Flower/>
                        </span>
                    }
                })}
        </span>
    }
}

fn looks(desk: Desk, seat: &Seat) -> Option<Looks> {
    let content = desk.content();
    let id = seat.character.as_ref()?;
    let mut character = content.character(id)?.clone();
    let team = content.team_of(id);
    let traveller = team.is_some_and(|team| team.kind == TeamKind::Traveller);
    let usual = content.side_of(id);
    // A traveller's pictures are its own and then one for each side. Anyone
    // else's are their side's and then the other side's.
    let side = if traveller {
        seat.alignment
    } else {
        seat.alignment.filter(|side| Some(*side) != usual)
    };
    let picture = match (traveller, side) {
        (true, Some(Side::Good)) | (false, Some(_)) => 1,
        (true, Some(Side::Evil)) => 2,
        (_, None) => 0,
    };
    if let Some(link) = character.images.get(picture) {
        character.image = Some(link.clone());
    }
    Some(Looks {
        character,
        color: team.map(|team| team.color.clone()).unwrap_or_default(),
        side,
    })
}

pub fn unusual_side(desk: Desk, seat: &Seat) -> Option<Side> {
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
        .map(|marker| words(&marker.says))
        .collect();
    says.join(", ")
}

/// A seat's token and name.
#[component]
fn Face(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let seat = desk.seat(id);
    // In the final reveal: whether this seat has been revealed.
    let shown = desk.part(move |board| reveal::shown(board, id));
    let looks = Memo::new(move |_| looks(desk, &seat.get()?));
    let character = Memo::new(move |_| looks.get().map(|looks| (looks.character, looks.color)));
    let color = move || character.get().map(|(_, color)| color);
    let side = move || {
        looks.get()?.side.map(|side| match side {
            Side::Good => "var(--good)",
            Side::Evil => "var(--evil)",
        })
    };
    let title = move || match (character.get(), seat.get()) {
        (Some((character, _)), _) => character.name,
        (None, Some(seat)) if seat.traveller => "Traveller".into(),
        _ => String::new(),
    };
    let pronouns = desk.part(move |board| board.pronouns.get(&id).cloned());
    let marked = desk.part(move |board| board.marked == Some(id));
    let hand = desk.part(move |board| !revealing(board) && board.hands.contains(&id));
    let aimed = Memo::new(move |_| aimed(desk, id));
    let good = move || {
        let seat = seat.get();
        let side = seat.and_then(|seat| {
            let usual = || desk.content().side_of(seat.character.as_ref()?);
            seat.alignment.or_else(usual)
        });
        side != Some(Side::Evil)
    };
    let badges = move || {
        let Some(seat) = seat.get().filter(|_| shown.get() != Some(false)) else {
            return Vec::new();
        };
        let mut badges = Vec::new();
        badges.extend(unusual_side(desk, &seat).map(|side| ("allegiance", side_name(side))));
        badges
    };
    view! {
        <Show when=move || shown.get() == Some(true)>
            <span class="flare" class:good=good class:evil=move || !good()></span>
        </Show>
        <span class="flip">
            <span class="front">
                <span class="disc" class:sided=move || side().is_some() style:--team=color style:--side=side>
                    <Design character title=Signal::derive(title)/>
                </span>
                <Shroud seat=id announced=Signal::derive(move || shown.get().is_some())/>
                <Show when=move || desk.runs() && shown.get() == Some(false)>
                    <span class="peek">
                        <Eye/>
                    </span>
                </Show>
            </span>
            <Back id/>
        </span>
        <Show when=move || aimed.get()>
            <span class="points" aria-hidden="true">
                <PointingHand/>
            </span>
        </Show>
        <Plate name=Signal::derive(move || desk.name(id)) pronouns>
            {move || {
                presence(desk, id)
                    .filter(|_| shown.get().is_none())
                    .map(|presence| view! { <span class="tag presence">{presence}</span> })
            }}
            {move || {
                reveal::played_as(desk, id)
                    .filter(|_| shown.get() != Some(false))
                    .map(|played| view! { <span class="tag played">{format!("Played as {played}")}</span> })
            }}
        </Plate>
        <Show when=move || marked.get()>
            <span class="skull">
                <Skull/>
            </span>
        </Show>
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
        <Show when=move || hand.get()>
            <span class="hand-up">
                <RaisedHand/>
            </span>
        </Show>
    }
}

/// What is on the front of every character token: leaves, its picture, and its name
/// along the lower edge, or in the middle without a picture.
#[component]
fn Design(
    #[prop(into)] character: Signal<Option<(Character, String)>>,
    title: Signal<String>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let pictured = move || {
        character.with(|character| character.as_ref().is_some_and(|(c, _)| c.image.is_some()))
    };
    let leaves =
        Memo::new(move |_| character.with(|character| leaves(desk, &character.as_ref()?.0)));
    view! {
        {move || leaves.get().map(|leaves| view! { <Leaves leaves/> })}
        <Picture character/>
        <Show when=pictured>
            <Curved text=title largest=14.0/>
        </Show>
        <span
            class="character"
            class:unseen=pictured
            style:--longest=move || longest(&title.get())
        >
            {title}
        </span>
    }
}

/// The same for a character that nobody has here, to choose or to look at.
#[component]
pub fn Printed(character: Character) -> impl IntoView {
    let title = Signal::stored(character.name.clone());
    view! { <Design character=Signal::stored(Some((character, String::new()))) title/> }
}

/// What the back of a token says.
#[derive(Clone, Copy, PartialEq)]
enum Reverse {
    /// Nothing, in the final reveal.
    Empty,
    Vote {
        dead: bool,
        spent: bool,
        choice: Choice,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Waits,
    Raised,
    /// The hand has passed, with this many votes up to here if they voted.
    Passed(Option<usize>),
}

/// During a vote it shows who can vote, and then who did.
#[component]
fn Back(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    // It stays the same while the token turns back.
    let says = last(move || {
        let board = desk.board();
        if reveal::shown(&board, id).is_some() {
            return Some(Reverse::Empty);
        }
        let vote = open_vote(&board)?;
        let seat = board.seats.iter().find(|seat| seat.id == id)?;
        let passed = vote.pointer.as_ref().filter(|one| one.is_locked(id));
        Some(Reverse::Vote {
            dead: seat.dead,
            spent: seat.final_vote_spent,
            choice: match passed {
                Some(pointer) => Choice::Passed(pointer.count_at(id, &vote.voters)),
                None if vote.voters.contains(&id) => Choice::Raised,
                None => Choice::Waits,
            },
        })
    });
    view! {
        <span
            class="reverse"
            class:blank=move || says.get() == Some(Reverse::Empty)
            aria-hidden="true"
        >
            {move || match says.get()? {
                Reverse::Empty => None,
                Reverse::Vote { dead, spent, choice } => {
                    let choice = match choice {
                        Choice::Waits => ().into_any(),
                        Choice::Raised => view! { <span class="raised"><RaisedHand/></span> }.into_any(),
                        Choice::Passed(None) => view! { <span class="count none">"×"</span> }.into_any(),
                        Choice::Passed(Some(count)) => {
                            view! { <span class="count">{count}</span> }.into_any()
                        }
                    };
                    Some(
                        view! {
                            {dead.then(|| view! { <span class="shroud on"><Cloth/></span> })}
                            {(dead && !spent)
                                .then(|| {
                                    view! { <span class="final"><RaisedHand/></span> }
                                })}
                            {choice}
                        }
                            .into_any(),
                    )
                }
            }}
        </span>
    }
}

/// A name on a seat, with their pronouns below it, and then what else there is.
#[component]
pub fn Plate(
    #[prop(into)] name: Signal<String>,
    #[prop(into)] pronouns: Signal<Option<String>>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <span class="plate">
            <span class="player">
                <span>{name}</span>
                {move || pronouns.get().map(|theirs| view! { <small>{theirs}</small> })}
            </span>
            {children.map(|children| children())}
        </span>
    }
}

/// How many letters the longest word of a character's name has, so that it fits.
fn longest(name: &str) -> String {
    let words = name.split_whitespace().map(|word| word.chars().count());
    words.max().unwrap_or_default().max(6).to_string()
}

/// A character's picture. Without one, or when it doesn't load, its name does.
#[component]
pub fn Picture(#[prop(into)] character: Signal<Option<(Character, String)>>) -> impl IntoView {
    let failed = RwSignal::new(None::<String>);
    let desk = use_context::<Desk>();
    let sees_all = desk.is_none_or(Desk::sees_all);
    let link = Memo::new(move |_| {
        let link = character.with(|character| {
            let (character, _) = character.as_ref()?;
            // Only the script's pictures are here already. Asking for another one
            // would tell its site something about this game. Everyone knows
            // which traveller someone is anyway.
            let traveller = desk.is_some_and(|desk| {
                desk.content().kind_of(&character.id) == Some(TeamKind::Traveller)
            });
            let safe = sees_all || character.on_script || traveller;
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
    let revealing = desk.part(revealing);
    view! {
        <Show when=move || !revealing.get() fallback=|| view! { <reveal::Finale/> }>
            <div class="state" class:voting=move || vote.get().is_some()>
                {move || match (vote.get(), arranging.get()) {
                    (Some(id), _) => view! { <OpenVote id/> }.into_any(),
                    (None, true) => view! { <Size/> }.into_any(),
                    (None, false) => view! { <Idle/> }.into_any(),
                }}
            </div>
        </Show>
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
/// the game stands, with the character distribution for its size.
#[component]
pub fn Standing() -> impl IntoView {
    let desk: Desk = expect_context();
    let phase = desk.part(phase_name);
    let since = desk.part(|board| board.since);
    let stage = move || {
        let since = since.get().map(|at| format!(" (since {})", time(at)));
        format!("{}{}", phase.get(), since.unwrap_or_default())
    };
    let living = desk.part(|board| {
        let living = |traveller: bool| {
            let seats = board
                .seats
                .iter()
                .filter(|seat| seat.traveller == traveller);
            seats.filter(|seat| !seat.dead).count()
        };
        (living(false), board.players, living(true))
    });
    let count = move || {
        let (living, all, travellers) = living.get();
        let travellers = match travellers {
            0 => String::new(),
            1 => " +1 traveller".into(),
            _ => format!(" +{travellers} travellers"),
        };
        format!("{living}/{all} alive{travellers}")
    };
    let spectators = desk.part(|board| board.spectators);
    let watching = move || {
        let count = spectators.get();
        (count > 0).then(|| view! { <span>{format!("{count} watching")}</span> })
    };
    let usual = desk.part(|board| board.usual.clone());
    let players = desk.part(|board| board.players);
    let characters = move || {
        let Some(usual) = usual.get() else {
            let players = players.get();
            return view! { {format!("No character distribution for {players} players.")} }
                .into_any();
        };
        let content = desk.content();
        let teams = content.teams.iter();
        let teams = teams.filter(|team| team.kind == TeamKind::Player);
        let pills = teams.enumerate().map(|(at, team)| {
            let count = usual.get(&team.id).copied().unwrap_or_default();
            view! {
                {(at > 0).then_some(" / ")}
                <strong class="pill" style:--team=team.color.clone()>
                    {count}
                    <span class="unseen">{format!(" {}", team.name)}</span>
                </strong>
            }
        });
        view! { "Character distribution: " {pills.collect_view()} }.into_any()
    };
    let content = desk.content();
    let no_files = content.is_none();
    let plays = (!no_files).then(|| format!("{} · {}", content.script.name, content.pack.name));
    let lost = move || !desk.live();
    view! {
        <div class="standing" class:lost=lost>
            <Lost/>
            {plays.map(|plays| view! { <span class="plays">{plays}</span> })}
            <strong class="stands"><Moon night=desk.night()/> {stage}</strong>
            <Show when=move || !no_files fallback=move || view! { <span>{count}</span> }>
                <button type="button" class="alive" aria-describedby="distribution">
                    {count}
                </button>
                <span id="distribution" class="tip" role="tooltip">{characters}</span>
            </Show>
            {watching}
        </div>
    }
}
