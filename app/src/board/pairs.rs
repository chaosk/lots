//! Rules for two characters that are on the same script.

use leptos::prelude::*;
use lots_types::sessions::content::PairRule;

use super::desk::{Desk, in_play};

fn names(desk: Desk, rule: &PairRule) -> String {
    let [one, other] = &rule.characters;
    format!(
        "{} and {}",
        desk.character_name(one),
        desk.character_name(other)
    )
}

/// All of the script's, and nothing about this game.
#[component]
pub fn ScriptPairs(#[prop(into)] wide: Signal<bool>) -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let rules = content.pair_rules.iter().map(|rule| {
        let text = StoredValue::new(rule.text.clone());
        view! {
            <li>
                <strong>{names(desk, rule)}</strong>
                <Show when=move || wide.get()>
                    <p>{text.get_value()}</p>
                </Show>
            </li>
        }
    });
    let rules = rules.collect_view();
    (!content.pair_rules.is_empty()).then(|| {
        view! {
            <h2>"Pair rules"</h2>
            <ul class="pair-rules">{rules}</ul>
        }
    })
}

/// All of the script's, with a mark on those that matter now.
#[component]
pub fn GamePairs() -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let here = desk.part(in_play);
    let rules = content.pair_rules.iter().cloned().map(|rule| {
        let (names, text) = (names(desk, &rule), rule.text.clone());
        let now = move || here.with(|here| rule.within(here));
        view! {
            <li>
                <strong>{names}</strong>
                {move || now().then(|| view! { " " <span class="tag">"In play"</span> })}
                <p>{text}</p>
            </li>
        }
    });
    let rules = rules.collect_view();
    (!content.pair_rules.is_empty()).then(|| {
        view! {
            <section>
                <h3>"Pair rules"</h3>
                <ul class="pair-rules">{rules}</ul>
            </section>
        }
    })
}

/// The ones for these characters together.
#[component]
pub fn PairsAmong(#[prop(into)] characters: Signal<Vec<String>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let rules = Memo::new(move |_| {
        let content = desk.content();
        let rules = content.pair_rules.iter();
        rules
            .filter(|rule| characters.with(|characters| rule.within(characters)))
            .cloned()
            .collect::<Vec<_>>()
    });
    view! { <Shown rules/> }
}

/// The ones for this character with another that is in play.
/// Whether there is anything to say about a character's pairs, with these in play.
pub fn has_pairs(desk: Desk, character: &str, here: &[String]) -> bool {
    let content = desk.content();
    let mut rules = content.pair_rules.iter();
    rules.any(|rule| rule.characters.iter().any(|one| one == character) && rule.within(here))
}

#[component]
pub fn PairsWith(#[prop(into)] character: Signal<Option<String>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let here = desk.part(in_play);
    let rules = Memo::new(move |_| {
        let content = desk.content();
        let Some(character) = character.get() else {
            return Vec::new();
        };
        let rules = content.pair_rules.iter();
        rules
            .filter(|rule| {
                rule.characters.contains(&character) && here.with(|here| rule.within(here))
            })
            .cloned()
            .collect()
    });
    view! { <Shown rules/> }
}

#[component]
fn Shown(rules: Memo<Vec<PairRule>>) -> impl IntoView {
    let desk: Desk = expect_context();
    let items = move || {
        let item = |rule: PairRule| {
            view! {
                <li>
                    <strong>{names(desk, &rule)}</strong>
                    <p>{rule.text}</p>
                </li>
            }
        };
        rules.get().into_iter().map(item).collect_view()
    };
    view! {
        <Show when=move || rules.with(|rules| !rules.is_empty())>
            // The keyboard can scroll it too.
            <section class="pair-notes" tabindex="0" aria-label="Pair rules">
                <h2>"Pair rules"</h2>
                <ul class="pair-rules">{items}</ul>
            </section>
        </Show>
    }
}
