//! Rules for two characters that are on the same script. They are listed on the
//! characters sheet only, after the characters.

use leptos::prelude::*;
use lots_types::sessions::content::PairRule;

use super::desk::Desk;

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
