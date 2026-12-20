//! Every nomination of the game, in a table that opens over the board.

use leptos::prelude::*;
use lots_types::sessions::game::{Aim, Nomination, Phase, PointingVote, VoteKind, VoteState};

use super::desk::{Desk, time};
use super::dialogs::Ask;

#[component]
pub fn History() -> impl IntoView {
    let desk: Desk = expect_context();
    let votes = desk.part(|board| {
        // A cancelled one never happened.
        let votes = board.votes.iter();
        votes
            .filter(|vote| vote.state != VoteState::Cancelled)
            .cloned()
            .collect::<Vec<_>>()
    });
    let days = move || {
        let votes = votes.get();
        // The newest day first, and each from its start.
        let mut days: Vec<u32> = votes.iter().map(|vote| vote.day).collect();
        days.dedup();
        days.reverse();
        days.into_iter()
            .map(|day| {
                let today = votes.iter().filter(|vote| vote.day == day);
                view! {
                    <tbody>
                        <tr>
                            <th colspan="7" scope="rowgroup">{format!("Day {day}")}</th>
                        </tr>
                        {today.map(|vote| row(desk, vote)).collect_view()}
                    </tbody>
                }
            })
            .collect_view()
    };
    view! {
        <Ask open=desk.history close=move |()| desk.history.set(false) label="Vote history" plain=true>
            <div class="past">
                <h2>"Vote history"</h2>
                <Pointed/>
                <Show
                    when=move || !votes.with(Vec::is_empty)
                    fallback=|| view! { <p>"No nominations yet."</p> }
                >
                    // It can be wider than a phone.
                    <div class="scrolls" role="region" aria-label="Nominations" tabindex="0">
                        <table class="plain">
                            <thead>
                                <tr>
                                    {[
                                        "Time",
                                        "Nominator",
                                        "Nominee",
                                        "Type",
                                        "Votes",
                                        "Needed",
                                        "Voters",
                                    ]
                                        .map(|title| view! { <th scope="col">{title}</th> })
                                        .collect_view()}
                                </tr>
                            </thead>
                            {days}
                        </table>
                    </div>
                </Show>
            </div>
        </Ask>
    }
}

fn row(desk: Desk, vote: &Nomination) -> impl IntoView + use<> {
    let voters: Vec<String> = vote.voters.iter().map(|id| desk.name(*id)).collect();
    view! {
        <tr>
            <td>{(vote.at > 0).then(|| time(vote.at))}</td>
            <td>{desk.name(vote.nominator)}</td>
            <td>{desk.name(vote.nominee)}</td>
            <td>
                {match vote.kind {
                    VoteKind::Execution => "Execution",
                    VoteKind::Exile => "Exile",
                }}
            </td>
            <td>{vote.total()}</td>
            <td class:passed=vote.passes()>
                {match vote.aim {
                    Aim::None => "None".into(),
                    _ => vote.required.to_string(),
                }}
                {vote.passes().then(|| view! { " " <span role="img" aria-label="reached">"✓"</span> })}
            </td>
            <td>{voters.join(", ")}</td>
        </tr>
    }
}

/// Fixed results of pointing votes, newest first. Only those who see the board
/// receive them.
#[component]
fn Pointed() -> impl IntoView {
    let desk: Desk = expect_context();
    let pointed = desk.part(|board| board.pointed.clone());
    let line = move |one: &PointingVote| {
        let when = match one.phase {
            Phase::Night { number } => format!("Night {number}"),
            Phase::Day { number } => format!("Day {number}"),
            Phase::Setup | Phase::Ended => String::new(),
        };
        let (seats, count) = one.most();
        let names: Vec<String> = seats.iter().map(|seat| desk.name(*seat)).collect();
        let most = match names.as_slice() {
            [] => "nobody pointed at".to_string(),
            [name] => format!("{name}, {count}"),
            names => format!("{}, {count} each", names.join(" and ")),
        };
        let character = desk.character_name(&one.character);
        view! { <li>{format!("{when}, {character}: {most}")}</li> }
    };
    view! {
        <Show when=move || !pointed.with(Vec::is_empty)>
            <h3>"Pointing"</h3>
            <ul class="pointed">
                {move || pointed.with(|all| all.iter().rev().map(line).collect_view())}
            </ul>
        </Show>
    }
}
