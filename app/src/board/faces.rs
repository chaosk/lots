//! What the seats in the circle look like, and what picking one does.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use leptos::prelude::*;
use leptos::web_sys::{Element, HtmlElement};
use lots_types::sessions::Talk;
use lots_types::sessions::command::Command;
use lots_types::sessions::content::{Character, DeadVotes, NightStep, Side, TypeKind};
use lots_types::sessions::game::{Change, Nomination, Seat};
use lots_types::sessions::view::{Board, Sitter};
use uuid::Uuid;
use wasm_bindgen::JsCast;

use super::actions::{Abilities, has_abilities};
use super::arrows::{PointingPanel, arrows, point};
use super::art::{
    Curved, Eye, Flower, Icon, Leaf, NoHand, PointingHand, RaisedHand, SignArt, Skull, Small,
};
use super::chat::TalkTo;
use super::circle::Circle;
use super::compose::NameSomeone;
use super::day::{Idle, OpenVote};
use super::desk::{Desk, find, held, open_vote, phase_name, revealing, time, voting};
use super::geometry::Landing;
use super::lid::{FinalVote, Lid, Shroud};
use super::motion::{last, linger};
use super::night::{self, Nameable, Wakes};
use super::reminders::{Cause, Stack, changes, words};
use super::reveal;
use super::seat::{Popover, TakeAway};
use super::seen::Kind;
use super::sheets::Sheet;
use super::sky::Moon;
use super::voice::{Camera, PlateMarks, TellerCamera, TellerPlateMarks, has_pictures};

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
    let watched = reveal::Watched::new(desk);
    let pick = move |id: Uuid| pick(desk, id);
    let shown = move |id: Uuid| reveal::shown(&desk.board(), id);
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
    let speaking = desk.voice.speaking_seats();
    let apart = desk.voice.apart_seats();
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
            ("free", desk.stands() && desk.is_free(id)),
            ("locked", locked),
            ("over", vote.is_some()),
            ("turned", desk.town.get()),
            ("aimed", aimed(desk, id)),
            ("idle", idle(desk, id)),
            ("pointed", pointed.get() == Some(id)),
            ("dead", seat.dead),
            ("traveller", seat.traveller),
            ("unannounced", seat.unannounced.is_some()),
            ("voted", vote.is_some_and(|vote| vote.voters.contains(&id))),
            ("secret", vote.is_some_and(|vote| vote.secret)),
            ("nominee", vote.is_some_and(|vote| vote.nominee == id)),
            ("marked", !revealing(&board) && board.marked == Some(id)),
            ("raising", board.hands.contains(&id)),
            ("speaking", speaking.with(|all| all.contains(&id))),
            ("apart", apart.with(|all| all.has(id))),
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
    let pictures = has_pictures(desk);
    let unread = super::chat::unread_by_seat(desk);
    let asking = desk.voice.part(|talking| {
        let asks = talking.you.asks.iter().map(|ask| ask.from);
        let people = &talking.people;
        let seats = asks.filter_map(|from| people.iter().find(|one| one.id == from)?.seat);
        seats.collect::<BTreeSet<_>>()
    });
    let extras = move |id: Uuid| {
        view! {
            <Show when=move || !revealing.get()>
                {super::with_part(desk, move || view! { <Popover id/> })}
                {move || desk.runs().then(|| view! {
                    <Lid seat=id/>
                    <TakeAway seat=id/>
                    {super::with_files(desk, move || view! { <Cause seat=id/> })}
                })}
                <FinalVote seat=id/>
                <Waiting seat=id unread asking/>
                {move || desk.sees_all().then(|| view! { <NightNumbers seat=id/> })}
                <Stack seat=id/>
                <Wakes seat=id/>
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
            loud=move |id| desk.voice.loudness(desk.voice.sitter(id))
            chosen=desk.chosen
            extras=Callback::new(extras)
            hand=desk.swept
            parties
            passing=desk.link.passing
            arrows=arrows(desk)
            measured=desk.token
            pictures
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
        let names = tellers.get().into_iter();
        names
            .map(|teller| (teller.id, teller.name, teller.pronouns))
            .collect::<Vec<_>>()
    };
    let away = move |id: Uuid| tellers.with(|all| all.iter().any(|one| one.id == id && one.away));
    let hands = desk.part(|board| board.hands.clone());
    let signs = desk.part(|board| board.signs.clone());
    let apart = desk.voice.apart();
    let me = desk.part(|board| {
        let managing = board.managing.as_ref()?;
        managing.people.iter().find(|one| one.you).map(|one| one.id)
    });
    // Nobody runs the game who is here: anyone may take it on, in their place.
    let here = desk.part(|board| board.storytellers.iter().any(|one| !one.away));
    let invited = Memo::new(move |_| desk.you().invited);
    let untold = Memo::new(move |_| !desk.runs() && !here.get() && !invited.get());
    view! {
        <Show when=move || untold.get() || tellers.with(|all| !all.is_empty())>
            <ul
                class="tellers"
                aria-label="Storytellers"
                style:--token=move || format!("{:.1}px", desk.teller_size())
            >
                <For each=each key=Clone::clone let:((id, name, pronouns))>
                    <li class:apart=move || apart.with(|apart| apart.contains(&id))>
                        <TellerCamera teller=id label=Signal::derive(move || describe_teller(desk, id))/>
                        <Show when=move || me.get() == Some(id)>
                            <Yourself/>
                        </Show>
                        <Holding teller=id/>
                        <span class="player" class:away=move || away(id)>
                            <span>{name.clone()}</span>
                            {pronouns.map(|theirs| view! { <small>{theirs}</small> })}
                            <TellerPlateMarks teller=id/>
                        </span>
                        <Show when=move || away(id)>
                            <span class="tag presence">{DISCONNECTED}</span>
                        </Show>
                        <Show when=move || hands.with(|hands| hands.contains(&id))>
                            {
                                let name = name.clone();
                                move || {
                                    let sign = signs.with(|signs| signs.get(&id).copied());
                                    let said = match sign {
                                        Some(sign) => format!("{name} shows {}", sign.name().to_lowercase()),
                                        None => format!("{name} has a hand up"),
                                    };
                                    view! {
                                        <span class="hand-up" class:showing=sign.is_some() role="img" aria-label=said>
                                            <SignArt sign=sign.unwrap_or_default()/>
                                        </span>
                                    }
                                }
                            }
                        </Show>
                        <TalkTo teller=id/>
                    </li>
                </For>
                <Show when=move || untold.get()>
                    <Untold/>
                </Show>
            </ul>
        </Show>
    }
}

/// In the storytellers' place while none of them is here: pressed, it offers to
/// take it on.
#[component]
fn Untold() -> impl IntoView {
    let desk: Desk = expect_context();
    let menu = RwSignal::new(false);
    let said = move || match desk.kind() {
        Kind::Player => "Nobody is the storyteller. You would leave your seat and see everything.",
        _ => "Nobody is the storyteller. You would see everything.",
    };
    view! {
        <li class="untold">
            <button
                type="button"
                class="outline"
                aria-label="Nobody is the storyteller"
                title=said
                aria-expanded=move || menu.get().to_string()
                on:click=move |_| menu.update(|open| *open = !*open)
            ></button>
            <Show when=move || menu.get()>
                <div class="held-menu" role="group" aria-label="Nobody is the storyteller">
                    <button
                        type="button"
                        class="quiet"
                        title=said
                        disabled=move || !desk.live()
                        on:click=move |_| {
                            menu.set(false);
                            desk.send(Command::BecomeStoryteller);
                        }
                    >
                        "Become the storyteller"
                    </button>
                </div>
            </Show>
        </li>
    }
}

/// A storyteller's own token: pressed, it offers to step down. What they saw stays
/// in front of them.
#[component]
fn Yourself() -> impl IntoView {
    let desk: Desk = expect_context();
    let menu = RwSignal::new(false);
    view! {
        <button
            type="button"
            class="yourself"
            aria-label="You, the storyteller"
            aria-expanded=move || menu.get().to_string()
            on:click=move |_| menu.update(|open| *open = !*open)
        ></button>
        <Show when=move || menu.get()>
            <div class="held-menu" role="group" aria-label="You, the storyteller">
                <button
                    type="button"
                    class="quiet"
                    title="You keep seeing the board, but no longer run the game."
                    disabled=move || !desk.live()
                    on:click=move |_| {
                        menu.set(false);
                        desk.send(Command::StepDown);
                    }
                >
                    "Step down"
                </button>
            </div>
        </Show>
    }
}

/// What a storyteller holds: a character of their own, which some abilities give
/// them, and reminder tokens. Storytellers see the true ones, and players their notes.
#[component]
fn Holding(teller: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let id = desk.part(move |board| held(board, teller).and_then(|held| held.character.clone()));
    let character = Memo::new(move |_| {
        let id = id.get()?;
        let content = desk.content();
        let character = content.character(&id)?.clone();
        let character_type = content.type_of(&id);
        Some((
            character,
            character_type
                .map(|character_type| character_type.color.clone())
                .unwrap_or_default(),
        ))
    });
    let title = Signal::derive(move || {
        character.with(|now| {
            now.as_ref()
                .map(|(one, _)| one.name.clone())
                .unwrap_or_default()
        })
    });
    let may = Memo::new(move |_| changes(desk));
    let points = Memo::new(move |_| {
        desk.runs() && may.get() && id.get().is_some_and(|id| has_abilities(desk, &id))
    });
    let menu = RwSignal::new(false);
    let name = move || desk.name(teller);
    let label = move || match character.get() {
        Some((one, _)) if may.get() => format!("{}'s character: {}. Change it", name(), one.name),
        Some((one, _)) => format!("{}'s character: {}", name(), one.name),
        None => format!("Choose a character for {}", name()),
    };
    view! {
        <Show when=move || may.get() || character.with(Option::is_some)>
            <button
                type="button"
                class="held"
                class:empty=move || character.with(Option::is_none)
                aria-label=label
                title=label
                aria-disabled=move || (!may.get()).then_some("true")
                aria-expanded=move || points.get().then(|| menu.get().to_string())
                on:click=move |_| {
                    if points.get_untracked() {
                        menu.update(|open| *open = !*open);
                    } else if may.get_untracked() {
                        desk.changing.set(Some(teller));
                    }
                }
            >
                <span class="disc" style:--type=super::look::tint_with(move || character.get().map(|(_, color)| color))>
                    <Design character title/>
                </span>
            </button>
        </Show>
        // A character that does something from here offers it, beside changing it.
        <Show when=move || menu.get() && points.get()>
            <div class="held-menu" role="group" aria-label=move || title.get()>
                <Abilities character=id done=move |()| menu.set(false)/>
                <button
                    type="button"
                    class="quiet"
                    on:click=move |_| {
                        menu.set(false);
                        desk.changing.set(Some(teller));
                    }
                >
                    "Change character"
                </button>
            </div>
        </Show>
        <Stack seat=teller/>
    }
}

/// Whether a press on this seat nominates its player.
/// What pressing a seat's token does, wherever that token is.
pub fn pick(desk: Desk, id: Uuid) {
    let shown = |id: Uuid| reveal::shown(&desk.board(), id);
    // Choosing someone for a night message comes before everything else.
    let writing = desk.letters.writing;
    if writing.naming.get_untracked().is_some() {
        writing.named(desk, id);
        return;
    }
    if let Some(shown) = untrack(|| shown(id)) {
        if desk.runs() && !shown {
            desk.send(Command::RevealSeat { seat: id });
        }
        return;
    }
    // In the town square, a storyteller takes a dead player's one vote, or gives
    // it back, during a vote too.
    if untrack(|| desk.town.get() && desk.runs())
        && desk.content().votes.dead == DeadVotes::Once
        && let Some((true, spent)) =
            untrack(|| find(&desk.board(), id).map(|seat| (seat.dead, seat.final_vote_spent)))
    {
        desk.send(Command::SetFinalVote {
            seat: id,
            spent: !spent,
        });
        return;
    }
    if point(desk, id) {
        return;
    }
    // While a vote is open, there is nothing else to see on a token or to do to it.
    if untrack(|| super::desk::voting(&desk.board())) {
        return;
    }
    match desk.kind() {
        Kind::Spectator | Kind::Watcher if untrack(|| desk.is_free(id)) => {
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
                // A popover with nothing in it doesn't open.
                let open = untrack(|| chosen.get() == Some(id) || desk.arranges());
                if !open
                    && !desk
                        .offering
                        .with_untracked(|offering| offering.contains(&id))
                {
                    return;
                }
                chosen.update(|chosen| *chosen = (*chosen != Some(id)).then_some(id));
            }
        },
    }
}

/// Whether pressing a seat's token would do nothing, so that it doesn't look as if
/// it would. Only where that is certain.
fn idle(desk: Desk, id: Uuid) -> bool {
    let board = desk.board();
    let free = desk.stands() && desk.is_free(id);
    desk.letters.writing.naming.get().is_none()
        && reveal::shown(&board, id).is_none()
        && !desk.town.get()
        && board.pointing.is_none()
        && !super::desk::voting(&board)
        && !free
        && desk.nominates().is_none()
        && !desk.arranges()
        && desk.chosen.get() != Some(id)
        && !desk.offering.with(|offering| offering.contains(&id))
}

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
            // A copy of the board is in a dialog itself.
            let found = target
                .closest(".popover, .token, .lid, .reminders, .talk-to, dialog:not(:has(.copied))");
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
        Some(character) => said.push(desk.character_name(character)),
        None if seat.traveller => said.push("traveller".into()),
        // Others know that they don't know.
        None if desk.sees_all() => said.push("no character".into()),
        None => {}
    }
    said.extend(presence(desk, id).map(|presence| presence.to_lowercase()));
    said.extend(unusual_side(desk, seat).map(|side| desk.side_name(side).to_lowercase()));
    if seat.dead {
        let votes = desk.content().votes;
        let may_vote = votes.may_vote(true, seat.final_vote_spent);
        said.push(if may_vote { "dead" } else { "dead, no vote" }.into());
    }
    said.extend(seat.unannounced.map(|change| unannounced(change).into()));
    let own = desk.you().own.as_ref().map(|own| own.seat);
    // In a secret vote, a player knows only their own hand.
    let unknown = |vote: &Nomination| vote.secret && !desk.sees_all() && own != Some(id);
    if let Some(vote) = open_vote(&board).filter(|vote| !unknown(vote)) {
        let voted = vote.voters.contains(&id);
        said.push(if voted { "voting" } else { "not voting" }.into());
        if let Some(hands) = vote.hands.get(&id).filter(|hands| voted && **hands > 1) {
            said.push(format!("with {hands} hands"));
        }
        let pointer = vote.pointer.as_ref();
        if pointer.is_some_and(|pointer| pointer.is_locked(id)) {
            said.push("locked".into());
            let count = vote.count_at(id);
            let count = count.filter(|_| !vote.secret || desk.sees_all());
            said.extend(count.map(|count| format!("vote {count}")));
        }
    }
    if board.marked == Some(id) {
        said.push("marked for execution".into());
    }
    // In a pointing vote this page receives: the arrows at this seat.
    if let Some(pointing) = &board.pointing {
        let mine = desk.own_seat().get_untracked();
        let arrows = pointing.arrows.iter().filter(|(_, at)| **at == id);
        let (yours, others): (Vec<_>, Vec<_>) = arrows.partition(|(from, _)| Some(**from) == mine);
        let count = yours.len() + others.len();
        if count > 0 {
            said.push(format!(
                "{count} {}",
                if count == 1 { "arrow" } else { "arrows" }
            ));
        }
        if !yours.is_empty() {
            said.push("your arrow".into());
        }
    }
    if board.hands.contains(&id) {
        said.push(match board.signs.get(&id) {
            Some(sign) => format!("hand up showing {}", sign.name().to_lowercase()),
            None => "hand up".into(),
        });
    }
    said.extend(night::standing(desk, id).map(|standing| standing.words().into()));
    if !seat.reminders.is_empty() {
        said.push(format!("reminder tokens: {}", says_of(seat)));
    }
    said.join(", ")
}

/// A storyteller in words, for people who don't see them. What they hold and a
/// hand up say themselves.
fn describe_teller(desk: Desk, id: Uuid) -> String {
    let board = desk.board();
    let Some(teller) = board.storytellers.iter().find(|one| one.id == id) else {
        return String::new();
    };
    let mut said = vec![teller.name.clone()];
    said.extend(teller.pronouns.clone());
    said.push("storyteller".into());
    if desk.own_hand() == Some(id) {
        said.push("you".into());
    }
    if teller.away {
        said.push(DISCONNECTED.to_lowercase());
    }
    said.join(", ")
}

/// Below the name of someone who has a part here but no connection.
const DISCONNECTED: &str = "Disconnected";

/// Below the name of a seat nobody sits in. Its camera square shows that already.
const EMPTY: &str = "Empty";

/// Who is there, when that matters. At a table nobody sits in the app, so the
/// storyteller sees it only once someone does.
fn presence(desk: Desk, id: Uuid) -> Option<&'static str> {
    let board = desk.board();
    match board.sitters.get(&id) {
        _ if desk.stands() && desk.is_free(id) => Some("Sit here"),
        Some(Sitter::Away { .. }) => Some(DISCONNECTED),
        Some(Sitter::Here) => None,
        None | Some(Sitter::Nobody) if desk.sees_all() && board.sitters.is_empty() => None,
        None | Some(Sitter::Nobody) => Some(EMPTY),
    }
}

/// Worth a word only when the character alone would suggest otherwise.
/// How a seat's token looks: its character, with the picture for its side, and the
/// colour of its character type.
#[derive(Clone, PartialEq)]
struct Looks {
    character: lots_types::sessions::content::Character,
    color: String,
}

/// On a seat whose player waits for this person: they asked to talk, or wrote
/// something not yet read. Pressing the letter opens it.
#[component]
fn Waiting(
    seat: Uuid,
    unread: Memo<BTreeMap<Uuid, (usize, Talk)>>,
    asking: Memo<BTreeSet<Uuid>>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let letters = Memo::new(move |_| unread.with(|all| all.get(&seat).copied()));
    let asks = Memo::new(move |_| asking.with(|all| all.contains(&seat)));
    view! {
        <span class="waiting">
            <Show when=move || asks.get()>
                <span
                    class="notice asks"
                    role="img"
                    aria-label=move || format!("{} asks to talk with you", desk.name(seat))
                    title="Asks to talk with you"
                >
                    <Small icon=Icon::Bubble/>
                </span>
            </Show>
            {move || {
                letters
                    .get()
                    .map(|(count, talk)| {
                        let new = if count == 1 { "message" } else { "messages" };
                        view! {
                            <button
                                type="button"
                                class="notice letters"
                                aria-label=format!("{count} new {new} from {}", desk.name(seat))
                                title="New messages. Press to read them"
                                on:click=move |_| super::chat::open_talk(desk, talk)
                            >
                                <Small icon=Icon::Envelope/>
                                <span class="count-of">{count}</span>
                            </button>
                        }
                    })
            }}
        </span>
    }
}

/// Where each character in play wakes in a night's order, from 1.
fn night_ranks(board: &Board, steps: &[NightStep]) -> BTreeMap<String, usize> {
    // With players, and with storytellers.
    let seats = board
        .seats
        .iter()
        .filter_map(|seat| seat.character.as_ref());
    let tellers = board
        .held
        .values()
        .filter_map(|held| held.character.as_ref());
    let held: BTreeSet<&String> = seats.chain(tellers).collect();
    let mut ranks = BTreeMap::new();
    let waking = steps
        .iter()
        .filter(|step| step.character && held.contains(&step.id));
    for step in waking {
        let next = ranks.len() + 1;
        ranks.entry(step.id.clone()).or_insert(next);
    }
    ranks
}

/// For storytellers who want them: when this seat's character wakes, on the left
/// for the first night and on the right for the others. The night that isn't next
/// is dimmed.
#[component]
fn NightNumbers(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let numbers = Memo::new(move |_| {
        if !desk.night_numbers.get() {
            return None;
        }
        let board = desk.board();
        let content = desk.content();
        let character = find(&board, seat)?.character.clone()?;
        let first = night_ranks(&board, &content.first_night)
            .get(&character)
            .copied();
        let other = night_ranks(&board, &content.other_night)
            .get(&character)
            .copied();
        let first_next = Sheet::of_phase(board.phase) == Sheet::FirstNight;
        (first.is_some() || other.is_some()).then_some((first, other, first_next))
    });
    move || {
        numbers.get().map(|(first, other, first_next)| {
            view! {
                {first
                    .map(|number| {
                        view! {
                            <span
                                class="night-number first"
                                class:later=!first_next
                                title=format!("Wakes {number} on the first night")
                                aria-hidden="true"
                            >
                                {number}
                            </span>
                        }
                    })}
                {other
                    .map(|number| {
                        view! {
                            <span
                                class="night-number other"
                                class:later=first_next
                                title=format!("Wakes {number} on other nights")
                                aria-hidden="true"
                            >
                                {number}
                            </span>
                        }
                    })}
            }
        })
    }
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
    let character = content.character(id)?;
    let character_type = content.type_of(id);
    Some(Looks {
        character: on_side(desk, character, seat.alignment),
        color: character_type
            .map(|character_type| character_type.color.clone())
            .unwrap_or_default(),
    })
}

/// A character with the picture for a side, if it has one.
pub fn on_side(desk: Desk, character: &Character, side: Option<Side>) -> Character {
    let content = desk.content();
    let mut character = character.clone();
    let id = &character.id;
    let character_type = content.type_of(id);
    let traveller =
        character_type.is_some_and(|character_type| character_type.kind == TypeKind::Traveller);
    let usual = content.side_of(id);
    // A traveller's pictures are its own and then one for each side. Anyone
    // else's are their side's and then the other side's.
    let side = if traveller {
        side
    } else {
        side.filter(|side| Some(*side) != usual)
    };
    let picture = match (traveller, side) {
        (true, Some(Side::Good)) | (false, Some(_)) => 1,
        (true, Some(Side::Evil)) => 2,
        (_, None) => 0,
    };
    if let Some(link) = character.images.get(picture) {
        character.image = Some(link.clone());
    }
    character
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
        .reminders
        .iter()
        .map(|reminder| words(&reminder.says))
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
    // For a moment, the mutator that kept a player's character from them.
    let masked = RwSignal::new(None::<String>);
    let character = Memo::new(move |_| {
        let looks = looks.get().map(|looks| (looks.character, looks.color));
        looks.or_else(|| {
            let id = masked.get()?;
            let content = desk.content();
            let character_type = content.type_of(&id);
            let color = character_type
                .map(|character_type| character_type.color.clone())
                .unwrap_or_default();
            Some((content.character(&id)?.clone(), color))
        })
    });
    let color = move || character.get().map(|(_, color)| color);
    let title = move || match (character.get(), seat.get()) {
        (Some((character, _)), _) => character.name,
        (None, Some(seat)) if seat.traveller => "Traveller".into(),
        _ => String::new(),
    };
    let pronouns = desk.part(move |board| board.pronouns.get(&id).cloned());
    let marked = desk.part(move |board| !revealing(board) && board.marked == Some(id));
    // It goes the way it came, when the mark is taken away.
    let skull = linger(Signal::derive(move || marked.get()));
    let hand = desk.part(move |board| !revealing(board) && board.hands.contains(&id));
    let sign = desk.part(move |board| board.signs.get(&id).copied());
    let aimed = Memo::new(move |_| aimed(desk, id));
    let pictures = has_pictures(desk);
    let good = move || {
        let seat = seat.get();
        let side = seat.and_then(|seat| {
            let usual = || desk.content().side_of(seat.character.as_ref()?);
            seat.alignment.or_else(usual)
        });
        side != Some(Side::Evil)
    };
    // A player's own character spins in when it is dealt: not when the page opens,
    // and not when they set it themselves.
    let own = desk.own_seat();
    let arrives = RwSignal::new(false);
    // Whether it had a character, and was this person's seat, last time.
    let had = StoredValue::new(None::<(bool, bool)>);
    Effect::new(move |_| {
        let has = character.with(Option::is_some);
        let mine = own.get() == Some(id);
        let before = had.get_value();
        had.set_value(Some((has, mine)));
        let theirs = desk.link.now.get_untracked() - desk.own_set.get_value() < 5_000;
        // Sitting down again shows what was there; only a new one spins.
        if has && before == Some((false, true)) && mine && !desk.runs() && !theirs {
            arrives.set(true);
            set_timeout(
                move || _ = arrives.try_set(false),
                Duration::from_millis(2000),
            );
        }
    });
    // Sent no character, a player sees what kept it from them spin in, and go.
    let hidden = desk.part(|board| board.hidden_by.clone());
    let was_hidden = StoredValue::new(None::<bool>);
    Effect::new(move |_| {
        let now = hidden.get();
        let before = was_hidden.get_value();
        was_hidden.set_value(Some(now.is_some()));
        let mine = own.get_untracked() == Some(id);
        if mine && before == Some(false) && now.is_some() && !desk.runs() {
            masked.set(now);
            arrives.set(true);
            set_timeout(
                move || {
                    _ = arrives.try_set(false);
                    _ = masked.try_set(None);
                },
                Duration::from_millis(2000),
            );
        }
    });
    view! {
        {(!desk.link.is_copy).then(|| view! { <Camera seat=id/> })}
        <Show when=move || shown.get() == Some(true)>
            <span class="flare" class:good=good class:evil=move || !good()></span>
        </Show>
        <span class="flip" class:arrives=move || arrives.get()>
            <span class="front">
                <span class="disc" style:--type=super::look::tint_with(color)>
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
        <Nameable seat=id/>
        <Show when=move || aimed.get()>
            <span class="points" aria-hidden="true">
                <PointingHand/>
            </span>
        </Show>
        <Plate name=Signal::derive(move || desk.name(id)) pronouns seat=id>
            {move || {
                presence(desk, id)
                    .filter(|_| shown.get().is_none())
                    .filter(|presence| *presence != EMPTY || !pictures.get())
                    .map(|presence| view! { <span class="tag presence">{presence}</span> })
            }}
        </Plate>
        <Show when=move || skull.get()>
            <span class="skull" class:going=move || !marked.get()>
                <Skull/>
            </span>
        </Show>
        <VoteMark id/>
        <Show when=move || hand.get()>
            <span class="hand-up" class:showing=move || sign.get().is_some()>
                {move || view! { <SignArt sign=sign.get().unwrap_or_default()/> }}
            </span>
        </Show>
    }
}

/// How someone has voted, or whether they still may, during a vote.
fn choice(desk: Desk, id: Uuid) -> Option<Choice> {
    let board = desk.board();
    let vote = open_vote(&board)?;
    // In a secret vote, a player knows only their own hand, and no count.
    let hidden = vote.secret && !desk.sees_all();
    let own = desk.you().own.as_ref().map(|own| own.seat) == Some(id);
    if hidden && !own {
        return Some(Choice::Waits);
    }
    let passed = vote.pointer.as_ref().filter(|one| one.is_locked(id));
    Some(match passed {
        Some(_) if hidden && vote.voters.contains(&id) => Choice::Unknown,
        Some(_) => Choice::Passed(vote.count_at(id)),
        None if vote.voters.contains(&id) => {
            Choice::Raised(vote.hands.get(&id).copied().unwrap_or(1))
        }
        None => Choice::Waits,
    })
}

fn chose(choice: Choice) -> AnyView {
    match choice {
        Choice::Waits => ().into_any(),
        Choice::Raised(1) => view! { <span class="raised"><RaisedHand/></span> }.into_any(),
        Choice::Raised(hands) => view! {
            <span class="raised many" style:--hands=hands.to_string()>
                {(0..hands)
                    .map(|i| view! { <span class="one" style:--i=i.to_string()><RaisedHand/></span> })
                    .collect_view()}
            </span>
        }
        .into_any(),
        Choice::Passed(None) => view! { <span class="count none">"×"</span> }.into_any(),
        Choice::Passed(Some(count)) => view! { <span class="count">{count}</span> }.into_any(),
        Choice::Unknown => view! { <span class="count">"?"</span> }.into_any(),
    }
}

/// Over the token's face during a vote: a raised hand, and then the count.
#[component]
fn VoteMark(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let choice = Memo::new(move |_| choice(desk, id));
    view! {
        <Show when=move || {
            matches!(choice.get(), Some(Choice::Raised(_) | Choice::Passed(_) | Choice::Unknown))
        }>
            <span class="vote-mark" aria-hidden="true">{move || choice.get().map(chose)}</span>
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
            <Curved text=title largest=11.5/>
        </Show>
        <span
            class="character"
            class:unseen=pictured
            style:--longest=move || longest(&title.get())
            style:--squeeze=move || squeezed(&title.get())
        >
            {title}
        </span>
    }
}

/// A seat's token on its own, beside a camera: as this person sees it, with its
/// reminder tokens, and pressed the way it is in the circle. Nothing in the final
/// reveal until it is shown.
#[component]
pub fn TokenOf(seat: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    let id = seat;
    let seat = desk.seat(id);
    let shown = desk.part(move |board| reveal::shown(board, id));
    let dead = desk.part(move |board| find(board, id).is_some_and(|seat| seat.dead));
    let traveller = desk.part(move |board| find(board, id).is_some_and(|seat| seat.traveller));
    let looks = Memo::new(move |_| looks(desk, &seat.get()?));
    let character = Memo::new(move |_| looks.get().map(|looks| (looks.character, looks.color)));
    let title = move || match (character.get(), seat.get()) {
        (Some((character, _)), _) => character.name,
        (None, Some(seat)) if seat.traveller => "Traveller".into(),
        _ => String::new(),
    };
    let chosen = Memo::new(move |_| desk.chosen.get() == Some(id));
    view! {
        <Show when=move || shown.get() != Some(false)>
            <div
                class="seat beside"
                class:chosen=chosen
                class:idle=move || idle(desk, id)
                class:dead=dead
                class:traveller=traveller
            >
                <button
                    type="button"
                    class="token"
                    aria-label=move || describe(desk, id)
                    aria-pressed=move || chosen.get().to_string()
                    on:click=move |_| pick(desk, id)
                >
                    <span class="flip">
                        <span class="front">
                            <span class="disc" style:--type=super::look::tint_with(move || character.get().map(|(_, color)| color))>
                                <Design character title=Signal::derive(title)/>
                            </span>
                            <Shroud seat=id announced=Signal::derive(move || shown.get().is_some())/>
                        </span>
                    </span>
                </button>
                <Show when=move || shown.get().is_none()>
                    <Stack seat=id/>
                    <Popover id beside=true/>
                </Show>
            </div>
        </Show>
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
        may_vote: bool,
        choice: Choice,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Waits,
    /// With this many hands: more than one only for those whose notes allow it.
    Raised(u8),
    /// The hand has passed, with this many votes up to here if they voted.
    Passed(Option<i32>),
    /// Their own vote counted, in a secret vote: nobody tells them the count.
    Unknown,
}

/// During a vote it shows who can vote, and then who did.
#[component]
fn Back(id: Uuid) -> impl IntoView {
    let desk: Desk = expect_context();
    // The mark goes under the vote on this side, so the hand stays on top.
    let marked = desk.part(move |board| !revealing(board) && board.marked == Some(id));
    // It stays the same while the token turns back.
    let says = last(move || {
        let board = desk.board();
        if reveal::shown(&board, id).is_some() {
            return Some(Reverse::Empty);
        }
        let votes = desk.content().votes;
        let seat = board.seats.iter().find(|seat| seat.id == id)?;
        Some(Reverse::Vote {
            dead: seat.dead,
            may_vote: votes.may_vote(seat.dead, seat.final_vote_spent),
            choice: choice(desk, id).unwrap_or(Choice::Waits),
        })
    });
    // What pressing it would do, shown while the pointer is over it.
    let takes = move || {
        let free = open_vote(&desk.board()).is_some_and(|vote| vote.only_dead);
        desk.runs() && desk.content().votes.dead == DeadVotes::Once && !free
    };
    view! {
        <span
            class="reverse"
            class:blank=move || says.get() == Some(Reverse::Empty)
            class:dead=move || matches!(says.get(), Some(Reverse::Vote { dead: true, .. }))
            aria-hidden="true"
        >
            {move || match says.get()? {
                Reverse::Empty => None,
                Reverse::Vote { dead, may_vote, choice } => {
                    let choice = chose(choice);
                    let instead = (dead && takes()).then(|| {
                        if may_vote {
                            view! { <span class="final instead gone"><NoHand/></span> }.into_any()
                        } else {
                            view! { <span class="final instead"><RaisedHand/></span> }.into_any()
                        }
                    });
                    Some(
                        view! {
                            {dead
                                .then(|| {
                                    if may_vote {
                                        view! { <span class="final"><RaisedHand/></span> }.into_any()
                                    } else {
                                        view! { <span class="final gone"><NoHand/></span> }.into_any()
                                    }
                                })}
                            {instead}
                            {marked.get().then(|| view! { <span class="skull"><Skull/></span> })}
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
    #[prop(optional)] seat: Option<Uuid>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let desk: Desk = expect_context();
    let away = move || seat.is_some_and(|seat| desk.is_away(seat));
    let empty = move || seat.is_some_and(|seat| presence(desk, seat) == Some(EMPTY));
    view! {
        <span class="plate">
            <span class="player" class:away=away class:empty=empty>
                <span>{name}</span>
                {move || pronouns.get().map(|theirs| view! { <small>{theirs}</small> })}
                {seat.map(|seat| view! { <PlateMarks seat/> })}
            </span>
            {children.map(|children| children())}
        </span>
    }
}

/// How many letters the longest word of a character's name has, so that it fits.
/// How much narrower a name's letters are drawn, by its longest word.
fn squeezed(name: &str) -> String {
    let words = name.split_whitespace().map(|word| word.chars().count());
    let longest = words.max().unwrap_or_default().max(1) as f64;
    format!("{:.3}", super::art::squeeze(longest))
}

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
            // which traveller someone is anyway, and which mutators are about.
            let public = desk.is_some_and(|desk| {
                matches!(
                    desk.content().kind_of(&character.id),
                    Some(TypeKind::Traveller | TypeKind::Mutator)
                )
            });
            let safe = sees_all || character.on_script || public;
            character.image.clone().filter(|_| safe)
        })?;
        (failed.get().as_ref() != Some(&link)).then_some(link)
    });
    // Which side the picture shows, so that other colours can be put on it.
    let side = Memo::new(move |_| {
        let desk = desk?;
        character.with(|character| {
            let (character, _) = character.as_ref()?;
            let content = desk.content();
            let image = character.image.as_ref()?;
            let at = character.images.iter().position(|one| one == image);
            let traveller = content
                .type_of(&character.id)
                .is_some_and(|character_type| character_type.kind == TypeKind::Traveller);
            let usual = content.side_of(&character.id);
            let other = |side: Side| match side {
                Side::Good => Side::Evil,
                Side::Evil => Side::Good,
            };
            match (traveller, at.unwrap_or_default()) {
                (true, 1) => Some(Side::Good),
                (true, 2) => Some(Side::Evil),
                (true, _) => None,
                (false, 0) => usual,
                (false, _) => usual.map(other),
            }
        })
    });
    move || {
        link.get().map(|link| {
            let this = link.clone();
            view! {
                <img
                    class:good=move || side.get() == Some(Side::Good)
                    class:evil=move || side.get() == Some(Side::Evil)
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

/// The middle of the circle: an open vote, or how many sit in it while that is
/// being changed.
#[component]
fn Middle() -> impl IntoView {
    let desk: Desk = expect_context();
    // The vote itself, so that nothing is drawn again while it is counted.
    let vote = desk.part(|board| open_vote(board).map(|vote| vote.id));
    let pointing = desk.part(|board| board.pointing.is_some());
    let arranging = Memo::new(move |_| desk.arranges());
    let naming = Memo::new(move |_| desk.letters.writing.naming.get().is_some());
    let revealing = desk.part(revealing);
    if desk.link.is_copy {
        return ().into_any();
    }
    view! {
        <Show when=move || !revealing.get() fallback=|| view! { <reveal::Finale/> }>
            <div
                class="state"
                class:voting=move || vote.get().is_some() || naming.get() || pointing.get()
            >
                {move || match (vote.get(), arranging.get()) {
                    _ if naming.get() => view! { <NameSomeone/> }.into_any(),
                    (Some(id), _) => view! { <OpenVote id/> }.into_any(),
                    (None, _) if pointing.get() => view! { <PointingPanel/> }.into_any(),
                    (None, true) => view! { <Size/> }.into_any(),
                    (None, false) => view! { <Idle/> }.into_any(),
                }}
            </div>
        </Show>
    }
    .into_any()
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
    }
}

/// Says so while the connection is lost.
#[component]
pub fn Lost() -> impl IntoView {
    let desk: Desk = expect_context();
    view! {
        <span class="trouble" role="status">
            {move || desk.lost().then_some("Connection lost. Reconnecting…")}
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
    let spectators = desk.part(|board| board.spectators.len());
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
        let character_types = content.character_types.iter();
        let character_types =
            character_types.filter(|character_type| character_type.kind == TypeKind::Player);
        let pills = character_types.enumerate().map(|(at, character_type)| {
            let count = usual.get(&character_type.id).copied().unwrap_or_default();
            view! {
                {(at > 0).then_some(" / ")}
                <strong class="pill" style:--type=super::look::tint(character_type.color.clone())>
                    {count}
                    <span class="unseen">{format!(" {}", character_type.name)}</span>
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
