//! The game as a whole: its files and its extra rules.

use leptos::prelude::*;
use lots_types::rooms::content::About;
use lots_types::rooms::game::Phase;

use super::desk::Desk;
use super::files::FilesPanel;
use super::pairs::GamePairs;

#[component]
pub fn Rules() -> impl IntoView {
    let desk: Desk = expect_context();
    let content = desk.content();
    let setting_up = desk.part(|board| board.phase == Phase::Setup);
    if content.is_none() {
        return view! {
            <FilesPanel/>
        }
        .into_any();
    }
    let by = |about: &About| match about.author.as_deref() {
        None | Some("") => about.name.clone(),
        Some(author) => format!("{} by {author}", about.name),
    };
    let listed = |title: &'static str, lines: &[String]| {
        (!lines.is_empty()).then(|| {
            let lines = lines.iter().cloned();
            let lines = lines.map(|line| view! { <li>{line}</li> }).collect_view();
            view! {
                <section>
                    <h3>{title}</h3>
                    <ul>{lines}</ul>
                </section>
            }
        })
    };
    view! {
        <h2>{by(&content.script)}</h2>
        <p>{format!("Played with the rules pack {}.", by(&content.pack))}</p>
        <Show when=move || setting_up.get()>
            <FilesPanel/>
        </Show>
        {listed("Extra rules", &content.extra_rules)}
        <GamePairs/>
        {listed("Not supported yet", &content.unsupported)}
        <Show when=move || !setting_up.get()>
            <details>
                <summary>"Start over, or change the files"</summary>
                <FilesPanel/>
            </details>
        </Show>
    }
    .into_any()
}
