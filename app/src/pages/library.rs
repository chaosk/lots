//! Someone's rules packs and scripts, and the public ones, a tab for each, as in
//! a game's settings. Sessions offer them too, so nobody has to come here to play.

use leptos::html::{Input, Textarea};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_location;
use lots_types::sessions::content::Problem;
use lots_types::sessions::{Imported, LibraryEntry};
use uuid::Uuid;

use super::{ForMembers, Loading, Task, Trouble};
use crate::{Person, api};

/// How many files one page of a list shows.
const PAGE: usize = 8;

#[component]
pub fn LibraryPage() -> impl IntoView {
    view! {
        <Title text=crate::titled("Library")/>
        <ForMembers>
            <Library/>
        </ForMembers>
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pack,
    Script,
}

impl Kind {
    fn plural(self) -> &'static str {
        match self {
            Kind::Pack => "Rules packs",
            Kind::Script => "Scripts",
        }
    }

    fn lower(self) -> &'static str {
        match self {
            Kind::Pack => "rules packs",
            Kind::Script => "scripts",
        }
    }

    fn add(self) -> &'static str {
        match self {
            Kind::Pack => "Add a rules pack",
            Kind::Script => "Add a script",
        }
    }

    fn search(self) -> &'static str {
        match self {
            Kind::Pack => "Search rules packs",
            Kind::Script => "Search scripts",
        }
    }

    fn pages(self) -> &'static str {
        match self {
            Kind::Pack => "Pages of rules packs",
            Kind::Script => "Pages of scripts",
        }
    }

    fn one(self) -> &'static str {
        match self {
            Kind::Pack => "rules pack",
            Kind::Script => "script",
        }
    }

    /// After the `#` in the page's address, and in the addresses of its files.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Pack => "packs",
            Kind::Script => "scripts",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Kind::Pack => {
                "A rules pack describes a game: its character types, how many of each play, \
                 the steps of the night, and every character it has."
            }
            Kind::Script => {
                "A script picks the characters of one game from a rules pack, and can bring its \
                 own. Paste a link to one, or import its file."
            }
        }
    }
}

type Entries = RwSignal<Option<Vec<LibraryEntry>>>;

#[component]
fn Library() -> impl IntoView {
    let task = Task::new();
    let packs: Entries = RwSignal::new(None);
    let scripts: Entries = RwSignal::new(None);
    let refresh = RwSignal::new(0);
    Effect::new(move |_| {
        refresh.track();
        let both = async { Ok((api::packs().await?, api::scripts().await?)) };
        task.run_latest(both, move |(new_packs, new_scripts)| {
            packs.set(Some(new_packs));
            scripts.set(Some(new_scripts));
        });
    });
    let chosen = RwSignal::new(Kind::Pack);
    // The server never sees what follows `#`, so it is read once the page is in
    // the browser, and the page drawn first is the same on both.
    let hash = use_location().hash;
    Effect::new(move |_| match hash.get().trim_start_matches('#') {
        "packs" => chosen.set(Kind::Pack),
        "scripts" => chosen.set(Kind::Script),
        _ => {}
    });
    // Not through the router, which may still be on its way to this page.
    let choose = move |kind: Kind| {
        chosen.set(kind);
        api::mark_part(kind.id());
    };
    let entries = move |kind: Kind| match kind {
        Kind::Pack => packs,
        Kind::Script => scripts,
    };
    let awake = super::awake();
    let tab = move |kind: Kind| {
        let count = move || entries(kind).with(|all| all.as_ref().map(|all| all.len().to_string()));
        view! {
            <button
                type="button"
                role="tab"
                aria-selected=move || (chosen.get() == kind).to_string()
                disabled=move || !awake.get()
                on:click=move |_| choose(kind)
            >
                <span>{kind.plural()}</span>
                <span class="tally">{count}</span>
            </button>
        }
    };
    view! {
        <div class="stack library">
            <div class="card settings-card">
                <div class="settings">
                    <nav>
                        <h1>"Library"</h1>
                        <div class="tabs" role="tablist" aria-label="Library">
                            {tab(Kind::Pack)}
                            {tab(Kind::Script)}
                        </div>
                        <p class="note bring">
                            {crate::site_name()}
                            " comes without any games. You bring the files, and are responsible \
                             for what is in them. Only you can see them."
                        </p>
                        <p class="note bring">
                            "Files marked public are chosen by this server's admins, who are \
                             responsible for them. Every member can play with them."
                        </p>
                    </nav>
                    <div
                        role="tabpanel"
                        class="settings-pane"
                        aria-label=move || chosen.get().plural()
                    >
                        <Trouble task/>
                        <Show when=move || entries(chosen.get()).with(Option::is_none)>
                            <Loading task what="Loading your library…"/>
                        </Show>
                        {move || {
                            let kind = chosen.get();
                            let to_packs = Callback::new(move |()| choose(Kind::Pack));
                            view! {
                                <Shelf kind entries=entries(kind) packs refresh to_packs/>
                            }
                        }}
                    </div>
                </div>
            </div>
        </div>
    }
}

/// One kind of file: found by its name, a page at a time, with a way to add more.
#[component]
fn Shelf(
    kind: Kind,
    entries: Entries,
    packs: Entries,
    refresh: RwSignal<u32>,
    to_packs: Callback<()>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let page = RwSignal::new(0_usize);
    let adding = RwSignal::new(false);
    let pack_name = move |id: Option<Uuid>| {
        packs.with(|packs| {
            let pack = packs.as_ref()?.iter().find(|pack| Some(pack.id) == id)?;
            Some(pack.name.clone())
        })
    };
    // A script is found by its pack's name too.
    let found = Memo::new(move |_| {
        let words = query.get().to_lowercase();
        let words: Vec<&str> = words.split_whitespace().collect();
        entries.with(|all| {
            let all = all.iter().flatten();
            all.filter(|entry| {
                let pack = pack_name(entry.pack).unwrap_or_default();
                let text = format!("{} {pack}", entry.name).to_lowercase();
                words.iter().all(|word| text.contains(word))
            })
            .map(|entry| entry.id)
            .collect::<Vec<Uuid>>()
        })
    });
    let pages = move || found.with(Vec::len).div_ceil(PAGE).max(1);
    // A page that a deletion emptied shows the one before.
    let at = Memo::new(move |_| page.get().min(pages() - 1));
    let shown = move || {
        let at = at.get();
        found.with(|found| {
            found
                .iter()
                .skip(at * PAGE)
                .take(PAGE)
                .copied()
                .collect::<Vec<_>>()
        })
    };
    let loaded = move || entries.with(Option::is_some);
    let none = move || entries.with(|all| all.as_ref().is_some_and(Vec::is_empty));
    let unmatched = move || loaded() && !none() && found.with(Vec::is_empty);
    let no_packs = move || packs.with(|packs| packs.as_ref().is_some_and(Vec::is_empty));
    let lower = kind.lower();
    let what = kind.one();
    let search = kind.search();
    let summary = {
        move || {
            let total = entries.with(|all| all.as_ref().map_or(0, Vec::len));
            let found = found.with(Vec::len);
            match (query.with(String::is_empty), total) {
                (_, 0) => String::new(),
                (true, 1) => format!("1 {what}"),
                (true, total) => format!("{total} {lower}"),
                (false, _) => format!("{found} of {total}"),
            }
        }
    };
    // Moving one of their own files swaps it with the one before or after it,
    // at once here, and then for good.
    let ordering = Task::new();
    let again = StoredValue::new(false);
    let move_by = Callback::new(move |(id, by): (Uuid, isize)| {
        let mut moved = false;
        entries.update(|all| {
            let Some(all) = all else { return };
            let mine: Vec<usize> = (0..all.len()).filter(|at| !all[*at].theirs).collect();
            let Some(at) = mine.iter().position(|one| all[*one].id == id) else {
                return;
            };
            let Some(to) = at.checked_add_signed(by).filter(|to| *to < mine.len()) else {
                return;
            };
            all.swap(mine[at], mine[to]);
            moved = true;
        });
        if moved {
            save_order(kind, entries, refresh, ordering, again);
        }
    });
    let movable = Signal::derive(move || query.with(|query| query.trim().is_empty()));
    let pick_pack = RwSignal::new(None::<Uuid>);
    // The newest pack is the likeliest.
    let pack = Memo::new(move |_| {
        packs.with(|packs| {
            let packs = packs.as_ref()?;
            let picked = packs.iter().find(|pack| Some(pack.id) == pick_pack.get());
            picked.or(packs.first()).map(|pack| pack.id)
        })
    });
    // Open where there is nothing yet, and it stays open to say what came in.
    Effect::new(move |_| {
        if none() {
            adding.set(true);
        }
    });
    let again = move |_: Imported| {
        refresh.update(|count| *count += 1);
        query.set(String::new());
        page.set(0);
    };
    let example = Task::new();
    let add_example = move |_| {
        #[cfg(feature = "hydrate")]
        example.run(api::example(), move |_| refresh.update(|count| *count += 1));
    };
    let add_label = kind.add();
    view! {
        <header class="shelf-head">
            <h2 class="pane-title">{kind.plural()}</h2>
            <p class="note">{kind.about()}</p>
        </header>
        <div class="shelf-tools">
            <input
                type="search"
                placeholder=search
                aria-label=search
                disabled=move || none() || !loaded()
                prop:value=query
                on:input=move |event| {
                    query.set(event_target_value(&event));
                    page.set(0);
                }
            />
            <span class="note found" aria-live="polite">{summary}</span>
            <button
                type="button"
                class="add-button"
                aria-expanded=move || adding.get().to_string()
                on:click=move |_| adding.update(|open| *open = !*open)
            >
                {add_label}
            </button>
        </div>
        <Show when=move || loaded() && adding.get()>
            <section class="add-file" aria-label=add_label>
                <Show
                    when=move || !(kind == Kind::Script && no_packs())
                    fallback=move || {
                        view! {
                            <div class="empty">
                                <p>"Import a rules pack first."</p>
                                <p class="note">"Every script is read with one of your rules packs."</p>
                                <button type="button" on:click=move |_| to_packs.run(())>
                                    "Go to rules packs"
                                </button>
                            </div>
                        }
                    }
                >
                    {(kind == Kind::Script)
                        .then(|| {
                            view! {
                                <label class="for-pack">
                                    <span>"Rules pack for the new script"</span>
                                    <Pick entries=packs value=pack pick=move |id| pick_pack.set(id)/>
                                </label>
                            }
                        })}
                    <Import kind pack done=again/>
                </Show>
            </section>
        </Show>
        <Show when=move || none() && !(kind == Kind::Script && no_packs())>
            <div class="empty">
                <p>"Nothing here yet."</p>
                {(kind == Kind::Pack)
                    .then(|| {
                        view! {
                            <p class="note">
                                "Bring your own above, or start with the example that comes with "
                                {crate::site_name()} ": a rules pack, and a script for it."
                            </p>
                            <button
                                type="button"
                                class="quiet"
                                disabled=move || example.waits() aria-busy=move || example.busy.get().then_some("true")
                                on:click=add_example
                            >
                                "Add the example"
                            </button>
                            <Trouble task=example/>
                        }
                    })}
            </div>
        </Show>
        <Show when=unmatched>
            <div class="empty">
                <p>{move || format!("Nothing here matches “{}”.", query.get().trim())}</p>
                <button type="button" class="quiet" on:click=move |_| query.set(String::new())>
                    "Clear the search"
                </button>
            </div>
        </Show>
        <Trouble task=ordering/>
        <ul
            class="books"
            aria-label=kind.plural()
            aria-busy=move || ordering.busy.get().then_some("true")
        >
            <For each=shown key=|id| *id let(id)>
                <Book kind id entries packs refresh movable move_by/>
            </For>
        </ul>
        <Pager page at pages=Signal::derive(pages) label=kind.pages()/>
    }
}

/// Saves the order of someone's own files as shown. While one order is on its
/// way, the newest is sent after it, so that none is lost or comes too late.
fn save_order(
    kind: Kind,
    entries: Entries,
    refresh: RwSignal<u32>,
    task: Task,
    again: StoredValue<bool>,
) {
    if task.busy.get_untracked() {
        again.set_value(true);
        return;
    }
    let ids = entries.with_untracked(|all| {
        let mine = all.iter().flatten().filter(|one| !one.theirs);
        mine.map(|one| one.id).collect()
    });
    let saved = async move {
        let saved = api::order_files(kind.id(), ids).await;
        // What is shown goes back to how it is.
        if saved.is_err() {
            again.set_value(false);
            refresh.update(|count| *count += 1);
        }
        saved
    };
    task.run(saved, move |()| {
        if again.get_value() {
            again.set_value(false);
            // Once this one is no longer busy.
            leptos::task::spawn_local(async move {
                save_order(kind, entries, refresh, task, again);
            });
        }
    });
}

/// Previous, next, and the pages around this one.
#[component]
fn Pager(
    page: RwSignal<usize>,
    at: Memo<usize>,
    pages: Signal<usize>,
    label: &'static str,
) -> impl IntoView {
    // The first, the last, and those beside this one, with a gap for the rest.
    let numbers = move || {
        let (at, pages) = (at.get(), pages.get());
        let mut shown: Vec<Option<usize>> = Vec::new();
        for number in 0..pages {
            let near = number == 0 || number + 1 == pages || number.abs_diff(at) <= 1;
            if near || pages <= 7 {
                shown.push(Some(number));
            } else if shown.last().is_some_and(Option::is_some) {
                shown.push(None);
            }
        }
        shown
    };
    let number = move |number: Option<usize>| match number {
        None => view! { <span class="gap" aria-hidden="true">"…"</span> }.into_any(),
        Some(number) => {
            let current = move || at.get() == number;
            view! {
                <button
                    type="button"
                    class="quiet"
                    aria-current=move || current().then_some("page")
                    aria-label=format!("Page {}", number + 1)
                    on:click=move |_| page.set(number)
                >
                    {number + 1}
                </button>
            }
            .into_any()
        }
    };
    view! {
        <Show when=move || { pages.get() > 1 }>
            <nav class="page-turn" aria-label=label>
                <button
                    type="button"
                    class="quiet"
                    aria-label="Previous page"
                    disabled=move || at.get() == 0
                    on:click=move |_| page.set(at.get_untracked().saturating_sub(1))
                >
                    "‹"
                </button>
                {move || numbers().into_iter().map(number).collect_view()}
                <button
                    type="button"
                    class="quiet"
                    aria-label="Next page"
                    disabled=move || { at.get() + 1 >= pages.get() }
                    on:click=move |_| page.set(at.get_untracked() + 1)
                >
                    "›"
                </button>
            </nav>
        </Show>
    }
}

/// A file in the list. It follows the list, so a new version shows at once.
#[component]
fn Book(
    kind: Kind,
    id: Uuid,
    entries: Entries,
    packs: Entries,
    refresh: RwSignal<u32>,
    /// Whether their own files can be moved now: not while searching.
    movable: Signal<bool>,
    move_by: Callback<(Uuid, isize)>,
) -> impl IntoView {
    let entry = Memo::new(move |_| {
        entries.with(|all| all.as_ref()?.iter().find(|entry| entry.id == id).cloned())
    });
    let name = move || {
        entry.with(|entry| {
            entry
                .as_ref()
                .map(|entry| entry.name.clone())
                .unwrap_or_default()
        })
    };
    let Person(person) = expect_context();
    let admin = move || person.with(|me| me.as_ref().is_some_and(|me| me.admin));
    let public = move || entry.with(|entry| entry.as_ref().is_some_and(|entry| entry.public));
    let theirs = move || entry.with(|entry| entry.as_ref().is_some_and(|entry| entry.theirs));
    // Where it is among their own files, and how many there are.
    let place = Memo::new(move |_| {
        entries.with(|all| {
            let mine: Vec<Uuid> = all
                .iter()
                .flatten()
                .filter(|one| !one.theirs)
                .map(|one| one.id)
                .collect();
            Some((mine.iter().position(|one| *one == id)?, mine.len()))
        })
    });
    let first = move || place.get().is_none_or(|(at, _)| at == 0);
    let last = move || place.get().is_none_or(|(at, all)| at + 1 == all);
    let task = Task::new();
    let updating = RwSignal::new(false);
    let deleting = RwSignal::new(false);
    let publish = move |_| {
        let done = move |_: LibraryEntry| refresh.update(|count| *count += 1);
        task.run(api::make_public(kind.id(), id, !public()), done);
    };
    let remove = move |_| {
        let done = move |()| refresh.update(|count| *count += 1);
        match kind {
            Kind::Pack => task.run(api::remove_pack(id), done),
            Kind::Script => task.run(api::remove_script(id), done),
        }
    };
    let pack_name = move |id: Uuid| {
        packs.with(|packs| {
            let pack = packs.as_ref()?.iter().find(|pack| pack.id == id)?;
            Some(pack.name.clone())
        })
    };
    let details = move || {
        let entry = entry.get()?;
        let mut parts = Vec::new();
        if entry.public {
            parts.push("Public".into());
        }
        if kind == Kind::Script {
            parts.push(match entry.pack.and_then(pack_name) {
                Some(pack) => format!("For {pack}"),
                None => "Its rules pack is gone".into(),
            });
        }
        parts.push(format!("Added {}", api::date(&entry.added_at)));
        if let Some(at) = &entry.updated_at {
            parts.push(format!("new version {}", api::date(at)));
        }
        if entry.link.is_some() && !entry.theirs {
            parts.push("from a link".into());
        }
        Some(parts.join(" · "))
    };
    let path = kind.id();
    view! {
        <li class="book" class:open=move || updating.get() || deleting.get() class:public=public>
            <span class=move || format!("monogram {} hue-{}", path, hue(&name())) aria-hidden="true">
                {move || initials(&name())}
            </span>
            <span class="facts">
                <a class="title" href=format!("/library/{path}/{id}")>
                    {name}
                </a>
                <span class="note">{details}</span>
            </span>
            <span class="actions">
                <Show when=move || movable.get() && !theirs() && place.with(|place| place.is_some_and(|(_, all)| all > 1))>
                    <span class="moves">
                        <button
                            type="button"
                            class="quiet"
                            aria-label=move || format!("Move {} up", name())
                            title="Move up"
                            disabled=first
                            on:click=move |_| move_by.run((id, -1))
                        >
                            "↑"
                        </button>
                        <button
                            type="button"
                            class="quiet"
                            aria-label=move || format!("Move {} down", name())
                            title="Move down"
                            disabled=last
                            on:click=move |_| move_by.run((id, 1))
                        >
                            "↓"
                        </button>
                    </span>
                </Show>
                <Show when=move || admin() && (public() || !theirs())>
                    <button
                        type="button"
                        class="quiet"
                        aria-label=move || {
                            let now = if public() { "private" } else { "public" };
                            format!("Make {} {now}", name())
                        }
                        disabled=move || task.waits() aria-busy=move || task.busy.get().then_some("true")
                        on:click=publish
                    >
                        {move || if public() { "Make private" } else { "Make public" }}
                    </button>
                </Show>
                <Show when=move || !theirs()>
                <button
                    type="button"
                    class="quiet"
                    aria-expanded=move || updating.get().to_string()
                    aria-label=move || format!("Update {}", name())
                    on:click=move |_| {
                        deleting.set(false);
                        updating.update(|open| *open = !*open);
                    }
                >
                    "Update"
                </button>
                </Show>
                <a
                    class="button quiet"
                    href=format!("/api/{path}/{id}/file")
                    aria-label=move || format!("Download {}", name())
                >
                    "Download"
                </a>
                <Show when=move || !theirs()>
                <button
                    type="button"
                    class="danger"
                    aria-label=move || format!("Delete {}", name())
                    aria-expanded=move || deleting.get().to_string()
                    on:click=move |_| {
                        updating.set(false);
                        deleting.update(|open| *open = !*open);
                    }
                >
                    "Delete"
                </button>
                </Show>
            </span>
            <Show when=move || !deleting.get() && !updating.get()>
                <Trouble task/>
            </Show>
            <Show when=move || deleting.get()>
                <div class="confirm">
                    <p>
                        {move || format!("Delete “{}” for good? ", name())}
                        {(kind == Kind::Pack)
                            .then_some("Its scripts stay, but can't be played until they have a pack again. ")}
                        {move || public().then_some("It leaves the public files too. ")}
                        "Sessions that play with it keep their own copy."
                    </p>
                    <div class="actions">
                        <button
                            type="button"
                            class="danger solid"
                            aria-label=move || format!("Delete {} for good", name())
                            disabled=move || task.waits() aria-busy=move || task.busy.get().then_some("true")
                            on:click=remove
                        >
                            "Delete"
                        </button>
                        <button type="button" class="quiet" on:click=move |_| deleting.set(false)>
                            "Keep it"
                        </button>
                    </div>
                    <Trouble task/>
                </div>
            </Show>
            <Show when=move || updating.get()>
                <Update kind id entry packs refresh/>
            </Show>
        </li>
    }
}

/// A new version in the place of a file, which keeps its place and its scripts.
#[component]
fn Update(
    kind: Kind,
    id: Uuid,
    entry: Memo<Option<LibraryEntry>>,
    packs: Entries,
    refresh: RwSignal<u32>,
) -> impl IntoView {
    let chosen = RwSignal::new(entry.get_untracked().and_then(|entry| entry.pack));
    let pack = Memo::new(move |_| {
        packs.with(|packs| {
            let packs = packs.as_ref()?;
            let picked = packs.iter().find(|pack| Some(pack.id) == chosen.get());
            picked.or(packs.first()).map(|pack| pack.id)
        })
    });
    let link = entry.get_untracked().and_then(|entry| entry.link);
    let done = move |_: Imported| refresh.update(|count| *count += 1);
    view! {
        <div class="update">
            <p class="note">
                {match kind {
                    Kind::Pack => {
                        "Its scripts are read with the new version. Sessions that already play \
                         with it keep the version they have."
                    }
                    Kind::Script => {
                        "Sessions that already play with it keep the version they have."
                    }
                }}
            </p>
            {(kind == Kind::Script)
                .then(|| {
                    view! {
                        <label class="for-pack">
                            <span>"Rules pack to read it with"</span>
                            <Pick entries=packs value=pack pick=move |id| chosen.set(id)/>
                        </label>
                    }
                })}
            <Import kind pack done=done replaces=id link=link.unwrap_or_default()/>
        </div>
    }
}

/// Takes a file from this device, its text, or for a script a link to it.
/// With `replaces`, it is a new version of that file.
#[component]
pub fn Import(
    kind: Kind,
    /// Which pack a script is checked with.
    #[prop(into)]
    pack: Signal<Option<Uuid>>,
    #[prop(into)] done: Callback<Imported>,
    #[prop(optional)] replaces: Option<Uuid>,
    /// The link a script came from, to fetch again.
    #[prop(optional)]
    link: String,
) -> impl IntoView {
    let task = Task::new();
    let text = NodeRef::<Textarea>::new();
    let address = NodeRef::<Input>::new();
    let imported = RwSignal::new(None::<Imported>);
    let problems = move || {
        let problem = task.trouble.get();
        problem.map(|problem| problem.errors).unwrap_or_default()
    };
    // A file's text, or a script's link.
    let send = move |file: String, from_link: bool| {
        imported.set(None);
        let finish = move |new: Imported| {
            if let Some(text) = text.get_untracked() {
                text.set_value("");
            }
            imported.set(Some(new.clone()));
            done.run(new);
        };
        let (text, link) = if from_link {
            (String::new(), Some(file))
        } else {
            (file, None)
        };
        match (kind, pack.get_untracked(), replaces) {
            (Kind::Pack, _, None) => task.run(api::add_pack(text), finish),
            (Kind::Pack, _, Some(id)) => task.run(api::replace_pack(id, text), finish),
            (Kind::Script, Some(pack), Some(id)) => {
                task.run(api::replace_script(id, text, link, pack), finish);
            }
            (Kind::Script, Some(pack), None) => match link {
                Some(link) => task.run(api::add_linked_script(link, pack), finish),
                None => task.run(api::add_script(text, pack), finish),
            },
            (Kind::Script, None, _) => task.refuse("Choose a rules pack for this script."),
        }
    };
    let picked = move |event: leptos::ev::Event| {
        #[cfg(feature = "hydrate")]
        {
            use leptos::web_sys::HtmlInputElement;
            let field: HtmlInputElement = event_target(&event);
            let Some(file) = field.files().and_then(|files| files.get(0)) else {
                return;
            };
            leptos::task::spawn_local(async move {
                let text = wasm_bindgen_futures::JsFuture::from(file.text()).await;
                // So that picking the same file again, once it is fixed, counts.
                field.set_value("");
                match text.ok().and_then(|text| text.as_string()) {
                    Some(text) => send(text, false),
                    None => task.refuse("That file can't be read."),
                }
            });
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = (event, send);
    };
    let paste = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let text = text.get_untracked().map(|text| text.value());
        send(text.unwrap_or_default(), false);
    };
    let fetch = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let link = address.get_untracked().map(|field| field.value());
        send(link.unwrap_or_default().trim().to_string(), true);
    };
    let what = kind.one();
    let new = replaces.is_some();
    let pick_label = if new {
        "Choose the new version on this device".to_string()
    } else {
        format!("Import a {what} from this device")
    };
    let paste_label = if new {
        "Text of the new version".to_string()
    } else {
        format!("Text of the {what}")
    };
    let paste_button = if new {
        "Use this version".to_string()
    } else {
        format!("Import this {what}")
    };
    let link_button = if new {
        "Fetch it from the link"
    } else {
        "Import from the link"
    };
    let had_link = !link.is_empty();
    view! {
        <div class="import">
            <label class="file drop" class:waits=move || task.waits()>
                <span class="drop-title">{pick_label}</span>
                <span class="note">"or drop the file here"</span>
                <input
                    type="file"
                    accept=".json,application/json"
                    disabled=move || task.waits() aria-busy=move || task.busy.get().then_some("true")
                    on:change=picked
                />
            </label>
            {(kind == Kind::Script)
                .then(|| {
                    view! {
                        <form class="from-link" on:submit=fetch>
                            <label>
                                <span>"Or a link to its file"</span>
                                <input
                                    node_ref=address
                                    type="url"
                                    required
                                    placeholder="https://…/script.json"
                                    value=link.clone()
                                    spellcheck="false"
                                    autocomplete="off"
                                />
                            </label>
                            <button type="submit" disabled=move || task.waits() aria-busy=move || task.busy.get().then_some("true")>
                                {link_button}
                            </button>
                        </form>
                        {had_link
                            .then(|| {
                                view! {
                                    <p class="note">
                                        "This version came from that link. Fetch it again for the newest."
                                    </p>
                                }
                            })}
                    }
                })}
            <details>
                <summary>"Paste it as text instead"</summary>
                <form on:submit=paste>
                    <textarea
                        node_ref=text
                        rows="6"
                        required
                        spellcheck="false"
                        aria-label=paste_label
                    ></textarea>
                    <button type="submit" disabled=move || task.waits() aria-busy=move || task.busy.get().then_some("true")>
                        {paste_button}
                    </button>
                </form>
            </details>
            <Trouble task/>
            <ProblemList problems=Signal::derive(problems)/>
            <div role="status">
                {move || {
                    imported
                        .get()
                        .map(|imported| {
                            let notes = imported.unsupported;
                            let name = imported.entry.name;
                            let said = match (new, imported.unchanged) {
                                (false, _) => format!("Imported “{name}”."),
                                (true, false) => format!("“{name}” is the new version now."),
                                (true, true) => {
                                    format!("That is the version of “{name}” you have already.")
                                }
                            };
                            let broken = imported.broken;
                            view! {
                                <p>{said}</p>
                                {(!broken.is_empty())
                                    .then(|| {
                                        view! {
                                            <p class="warning">
                                                "These scripts for it can't be read with this version: "
                                                {broken.join(", ")} "."
                                            </p>
                                        }
                                    })}
                                {(!notes.is_empty())
                                    .then(|| {
                                        view! {
                                            <p>{crate::site_name()}" can't do these yet, and leaves them out:"</p>
                                            <ul>
                                                {notes
                                                    .into_iter()
                                                    .map(|note| view! { <li>{note}</li> })
                                                    .collect_view()}
                                            </ul>
                                        }
                                    })}
                            }
                        })
                }}
            </div>
        </div>
    }
}

/// Up to two letters that stand for a file, from the first words of its name.
fn initials(name: &str) -> String {
    let words = name.split(|letter: char| !letter.is_alphanumeric());
    let firsts = words.filter_map(|word| word.chars().next()).take(2);
    let letters: String = firsts.flat_map(char::to_uppercase).collect();
    if letters.is_empty() {
        "?".into()
    } else {
        letters
    }
}

/// One of eight colours, always the same for a name.
fn hue(name: &str) -> u32 {
    let mixed = name.bytes().fold(7_u32, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    mixed % 8
}

/// Everything wrong with a file, with where it is.
#[component]
pub fn ProblemList(#[prop(into)] problems: Signal<Vec<Problem>>) -> impl IntoView {
    view! {
        <ul class="problems">
            {move || {
                problems
                    .get()
                    .into_iter()
                    .map(|problem| {
                        let path = (!problem.path.is_empty())
                            .then(|| view! { <code>{problem.path}</code> " " });
                        view! { <li>{path} {problem.message}</li> }
                    })
                    .collect_view()
            }}
        </ul>
    }
}

/// One of the saved files.
#[component]
pub fn Pick(
    entries: RwSignal<Option<Vec<LibraryEntry>>>,
    #[prop(into)] value: Signal<Option<Uuid>>,
    #[prop(into)] pick: Callback<Option<Uuid>>,
) -> impl IntoView {
    view! {
        <select
            prop:value=move || {
                entries.track();
                value.get().map(|id| id.to_string()).unwrap_or_default()
            }
            on:change=move |event| pick.run(event_target_value(&event).parse().ok())
        >
            {move || {
                let option = |entry: LibraryEntry| {
                    let selected = value.get_untracked() == Some(entry.id);
                    view! {
                        <option value=entry.id.to_string() selected=selected>
                            {entry.name}
                        </option>
                    }
                };
                let (theirs, yours): (Vec<_>, Vec<_>) =
                    entries.get().unwrap_or_default().into_iter().partition(|entry| entry.theirs);
                // Grouped only when there are public files of others.
                if theirs.is_empty() {
                    yours.into_iter().map(option).collect_view().into_any()
                } else {
                    let yours = (!yours.is_empty()).then(|| {
                        view! { <optgroup label="Yours">{yours.into_iter().map(option).collect_view()}</optgroup> }
                    });
                    view! {
                        {yours}
                        <optgroup label="Public">{theirs.into_iter().map(option).collect_view()}</optgroup>
                    }
                    .into_any()
                }
            }}
        </select>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_stands_for_its_first_words() {
        assert_eq!(initials("Night at Gull Rock"), "NA");
        assert_eq!(initials("lighthouse"), "L");
        assert_eq!(initials("<img src=x>"), "IS");
        assert_eq!(initials("…"), "?");
        assert_eq!(hue("Lighthouse"), hue("Lighthouse"));
        assert!(hue("Lighthouse") < 8);
    }
}
