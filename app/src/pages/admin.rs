//! Looking after the server: an overview, the members and the settings, each
//! at an address of its own.

use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::components::Outlet;
use leptos_router::hooks::{use_location, use_navigate, use_params_map, use_query_map};
use lots_types::{
    ErrorCode, MEMBERS_PER_PAGE, Member, MemberDetails, Members, MethodKind, Overview, UpdateMember,
};

use super::{ForMembers, Loading, Task, Trouble, typed};
use crate::{Person, api};

const MEMBERS: &str = "/admin/members";

/// Where the list of members was last looked at, to go back to it.
#[derive(Clone, Copy)]
struct LastList(RwSignal<String>);

/// The frame around every admin page.
#[component]
pub fn AdminFrame() -> impl IntoView {
    view! {
        <ForMembers>
            <AdminOnly/>
        </ForMembers>
    }
}

#[component]
fn AdminOnly() -> impl IntoView {
    let Person(person) = expect_context();
    let admin = Memo::new(move |_| person.with(|me| me.as_ref().is_some_and(|me| me.admin)));
    provide_context(LastList(RwSignal::new(MEMBERS.into())));
    #[cfg(feature = "ssr")]
    if !admin.get_untracked()
        && let Some(response) = use_context::<leptos_axum::ResponseOptions>()
    {
        response.set_status(axum::http::StatusCode::FORBIDDEN);
    }
    view! {
        <Title text=crate::titled("Admin")/>
        <Show
            when=move || admin.get()
            fallback=|| {
                view! {
                    <section class="card">
                        <h1>"Only for admins"</h1>
                        <p>"Ask an admin of this server if you need something changed."</p>
                    </section>
                }
            }
        >
            <div class="admin">
                <nav class="tabs" aria-label="Admin">
                    <Tab href="/admin" text="Overview"/>
                    <Tab href=MEMBERS text="Members"/>
                    <Tab href="/admin/settings" text="Settings"/>
                </nav>
                <div class="pane">
                    <Outlet/>
                </div>
            </div>
        </Show>
    }
}

#[component]
fn Tab(href: &'static str, text: &'static str) -> impl IntoView {
    let path = use_location().pathname;
    // A member's own page belongs to the list.
    let here = move || {
        path.with(|path| path == href || (href == MEMBERS && path.starts_with("/admin/members/")))
    };
    view! { <a href=href aria-current=move || here().then_some("page")>{text}</a> }
}

/// A task for an admin page. Someone who has stopped being an admin finds out
/// on their next request.
fn admin_task() -> Task {
    let task = Task::new();
    Effect::new(move |_| {
        let refused = task
            .trouble
            .with(|problem| problem.as_ref().map(|p| p.code) == Some(ErrorCode::NotAdmin));
        if refused {
            api::reload();
        }
    });
    task
}

#[component]
pub fn OverviewPage() -> impl IntoView {
    let task = admin_task();
    let overview = RwSignal::new(None::<Overview>);
    Effect::new(move |_| task.run(api::overview(), move |now| overview.set(Some(now))));
    let count = move |of: fn(&Overview) -> i64| {
        move || overview.with(|now| now.as_ref().map_or("–".into(), |now| of(now).to_string()))
    };
    let sign_ups = move || {
        overview.with(|now| match now.as_ref().map(|now| now.sign_ups_open) {
            None => "–",
            Some(true) => "Open",
            Some(false) => "Paused",
        })
    };
    view! {
        <h1>"Overview"</h1>
        <Trouble task/>
        <ul class="figures">
            <li>
                <a href=MEMBERS>
                    <strong>{count(|now| now.members)}</strong>
                    "Members"
                </a>
            </li>
            <li>
                <div>
                    <strong>{count(|now| now.joined_this_week)}</strong>
                    "Joined in the last 7 days"
                </div>
            </li>
            <li>
                <a href="/admin/members?show=admins">
                    <strong>{count(|now| now.admins)}</strong>
                    "Admins"
                </a>
            </li>
            <li>
                <a href="/admin/members?show=blocked">
                    <strong>{count(|now| now.blocked)}</strong>
                    "Blocked"
                </a>
            </li>
            <li>
                <a href="/admin/settings">
                    <strong>{sign_ups}</strong>
                    "New sign-ups"
                </a>
            </li>
        </ul>
    }
}

/// What the list of members shows. It is all in the address, so reloading,
/// going back and sharing a link keep it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Asked {
    search: String,
    /// Empty for everyone.
    show: String,
    page: i64,
}

impl Asked {
    fn query(&self) -> String {
        let mut parts = Vec::new();
        if !self.search.is_empty() {
            parts.push(format!("search={}", api::encode(&self.search)));
        }
        if !self.show.is_empty() {
            parts.push(format!("show={}", self.show));
        }
        if self.page > 1 {
            parts.push(format!("page={}", self.page));
        }
        parts.join("&")
    }

    fn address(&self) -> String {
        let query = self.query();
        if query.is_empty() {
            MEMBERS.into()
        } else {
            format!("{MEMBERS}?{query}")
        }
    }

    fn page(&self, page: i64) -> String {
        Self {
            page,
            ..self.clone()
        }
        .address()
    }
}

#[component]
pub fn MembersPage() -> impl IntoView {
    let LastList(last_list) = expect_context();
    let query = use_query_map();
    let asked = Memo::new(move |_| {
        query.with(|query| Asked {
            search: query.get("search").unwrap_or_default(),
            show: query
                .get("show")
                .filter(|show| matches!(show.as_str(), "admins" | "blocked"))
                .unwrap_or_default(),
            page: query
                .get("page")
                .and_then(|page| page.parse::<u32>().ok())
                .map_or(1, |page| i64::from(page.max(1))),
        })
    });
    let task = admin_task();
    let found = RwSignal::new(None::<Members>);
    let field = NodeRef::new();
    Effect::new(move |before: Option<String>| {
        let asked = asked.get();
        last_list.set(asked.address());
        // Someone may have started typing already.
        if before.is_some_and(|before| before != asked.search)
            && let Some(field) = field.get_untracked()
        {
            let field: leptos::web_sys::HtmlInputElement = field;
            field.set_value(&asked.search);
        }
        task.run_latest(api::find_members(asked.query()), move |members| {
            found.set(Some(members));
        });
        asked.search
    });
    let navigate = use_navigate();
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        let to = Asked {
            search: typed(field).trim().into(),
            show: asked.get_untracked().show,
            page: 1,
        };
        navigate(&to.address(), Default::default());
    };
    let filter = move |show: &'static str, text: &'static str| {
        let to = move || {
            asked.with(|asked| {
                Asked {
                    show: show.into(),
                    page: 1,
                    ..asked.clone()
                }
                .address()
            })
        };
        let here = move || asked.with(|asked| asked.show == show).then_some("true");
        view! { <a href=to aria-current=here>{text}</a> }
    };
    let total = move || found.with(|found| found.as_ref().map(|found| found.total));
    let summary = move || {
        let (total, page) = (total()?, asked.with(|asked| asked.page));
        let first = (page - 1) * MEMBERS_PER_PAGE + 1;
        let last = total.min(page * MEMBERS_PER_PAGE);
        Some(match total {
            0 => "Nobody matches.".into(),
            _ if first > total => "There are no more members.".into(),
            _ => format!("{first}–{last} of {total}"),
        })
    };
    let pages = move || total().map_or(1, |total| ((total - 1) / MEMBERS_PER_PAGE + 1).max(1));
    let earlier = move || {
        asked.with(|asked| (asked.page > 1).then(|| asked.page((asked.page - 1).min(pages()))))
    };
    let later =
        move || asked.with(|asked| (asked.page < pages()).then(|| asked.page(asked.page + 1)));
    let step = |to: Option<String>, text: &'static str| {
        to.map(|to| view! { <a class="button quiet" href=to>{text}</a> })
    };
    view! {
        <Title text=crate::titled("Members · Admin")/>
        <h1>"Members"</h1>
        <div class="tools">
            <form on:submit=submit role="search" novalidate>
                <label for="search">"Find by display name or ID"</label>
                <input
                    id="search"
                    name="search"
                    type="search"
                    value=asked.get_untracked().search
                    node_ref=field
                />
                <button type="submit" disabled=move || !task.ready()>"Find"</button>
            </form>
            <nav class="choices" aria-label="Show">
                {filter("", "Everyone")}
                {filter("admins", "Admins")}
                {filter("blocked", "Blocked")}
            </nav>
        </div>
        <Trouble task/>
        <div class="panel" aria-busy=move || task.busy.get().to_string()>
            <table>
                <thead>
                    <tr>
                        <th scope="col">"Name"</th>
                        <th scope="col">"Status"</th>
                        <th scope="col">"Joined"</th>
                        <th scope="col">"ID"</th>
                    </tr>
                </thead>
                <tbody>
                    <For
                        each=move || found.get().map(|found| found.members).unwrap_or_default()
                        key=|member| (member.id, member.admin, member.blocked)
                        children=|member| view! { <Row member/> }
                    />
                </tbody>
            </table>
        </div>
        <Show when=move || found.with(Option::is_none)>
            <Loading task what="Finding members…"/>
        </Show>
        <div class="pager">
            <p role="status">{summary}</p>
            <nav aria-label="Pages">
                {move || step(earlier(), "Previous")} {move || step(later(), "Next")}
            </nav>
        </div>
    }
}

#[component]
fn Row(member: Member) -> impl IntoView {
    view! {
        <tr>
            <td>
                <a href=format!("{MEMBERS}/{}", member.id)>{name(&member)}</a>
            </td>
            <td><Status member=member.clone()/></td>
            <td class="date">{api::date(&member.joined_at)}</td>
            <td class="id">{member.id.to_string()}</td>
        </tr>
    }
}

#[component]
fn Status(member: Member) -> impl IntoView {
    let (class, text) = match member {
        Member { blocked: true, .. } => ("badge bad", "Blocked"),
        Member { admin: true, .. } => ("badge good", "Admin"),
        Member { guest: true, .. } => ("badge", "Guest"),
        _ => ("badge", "Member"),
    };
    view! { <span class=class>{text}</span> }
}

#[component]
pub fn MemberPage() -> impl IntoView {
    let Person(person) = expect_context();
    let LastList(last_list) = expect_context();
    let own = person.with_untracked(|me| me.as_ref().map(|me| me.id));
    let params = use_params_map();
    let loading = admin_task();
    let shown = RwSignal::new(None::<MemberDetails>);
    Effect::new(move |_| {
        shown.set(None);
        match params.with(|params| params.get("id").and_then(|id| id.parse().ok())) {
            Some(id) => loading.run_latest(api::member(id), move |now| shown.set(Some(now))),
            None => loading.refuse("There is no member with this ID."),
        }
    });

    let task = admin_task();
    let news = RwSignal::new(None::<String>);
    let change = move |what: UpdateMember, done: &'static str| {
        let Some(id) = shown.with_untracked(|shown| shown.as_ref().map(|shown| shown.member.id))
        else {
            return;
        };
        news.set(None);
        let request = async move {
            api::change_member(id, what).await?;
            api::member(id).await
        };
        task.run(request, move |now| {
            news.set(Some(format!("{} {done}.", name(&now.member))));
            if Some(id) == own {
                // They may have just stopped being an admin.
                person.update(|me| {
                    if let Some(me) = me {
                        me.admin = now.member.admin;
                    }
                });
            }
            shown.set(Some(now));
        });
    };
    let sign_out = move |_| {
        let Some(id) = shown.with_untracked(|shown| shown.as_ref().map(|shown| shown.member.id))
        else {
            return;
        };
        news.set(None);
        let request = async move {
            api::sign_out_member(id).await?;
            api::member(id).await
        };
        task.run(request, move |now| {
            news.set(Some(format!(
                "{} is signed out everywhere.",
                name(&now.member)
            )));
            shown.set(Some(now));
        });
    };
    let block = |blocked| UpdateMember {
        blocked: Some(blocked),
        admin: None,
    };
    let admin = |admin| UpdateMember {
        blocked: None,
        admin: Some(admin),
    };

    let character = move |member: &Member| {
        let (text, what, done) = if member.admin {
            ("Remove as admin", admin(false), "is no longer an admin")
        } else {
            ("Make admin", admin(true), "is now an admin")
        };
        view! {
            <section class="card" aria-labelledby="admin-title">
                <h2 id="admin-title">"Admin"</h2>
                <button
                    class="quiet"
                    disabled=move || task.waits()
                    on:click=move |_| change(what.clone(), done)
                >
                    {text}
                </button>
            </section>
        }
    };
    let access = move |now: &MemberDetails| {
        let nowhere = now.devices == 0;
        let button = if now.member.guest {
            // Signing one out would delete them later, and restoring one lets
            // nobody back in.
            (!now.member.blocked)
                .then(|| {
                    view! {
                        <button
                            class="danger"
                            disabled=move || task.waits()
                            on:click=move |_| change(block(true), "is blocked and signed out")
                        >
                            "Block"
                        </button>
                    }
                })
                .into_any()
        } else if now.member.blocked {
            view! {
                <button
                    class="quiet"
                    disabled=move || task.waits()
                    on:click=move |_| change(block(false), "can sign in again")
                >
                    "Restore"
                </button>
            }
            .into_any()
        } else {
            view! {
                <button
                    class="quiet"
                    disabled=move || task.waits() || nowhere
                    on:click=sign_out
                >
                    "Sign out everywhere"
                </button>
                <button
                    class="danger"
                    disabled=move || task.waits()
                    on:click=move |_| change(block(true), "is blocked and signed out everywhere")
                >
                    "Block"
                </button>
            }
            .into_any()
        };
        let about = match (now.member.guest, now.member.blocked) {
            (false, true) => "Blocked. They can't sign in, or sign up again the same way.",
            (false, false) => {
                "Blocking signs them out everywhere and keeps them out until an admin restores them."
            }
            (true, true) => "Blocked. This guest is deleted within a day.",
            (true, false) => {
                "Blocking signs this guest out and deletes them within a day. They can come back \
                 as another guest, unless sign-ups are paused."
            }
        };
        view! {
            <section class="card" aria-labelledby="access-title">
                <h2 id="access-title">"Access"</h2>
                <p>{about}</p>
                <div class="actions">{button}</div>
            </section>
        }
    };
    let page = move |now: MemberDetails| {
        let is_own = Some(now.member.id) == own;
        let methods: Vec<_> = now
            .methods
            .iter()
            .map(|kind| match kind {
                MethodKind::Discord => "Discord",
                MethodKind::Email => "Email",
            })
            .collect();
        let seen = now
            .last_seen_at
            .as_deref()
            .map_or("Not signed in anywhere".into(), api::date);
        view! {
            <h1>
                {name(&now.member)} " " <Status member=now.member.clone()/>
            </h1>
            <p role="status">{move || news.get()}</p>
            <Trouble task/>
            <div class="cards">
                <section class="card" aria-labelledby="about-title">
                    <h2 id="about-title">"About"</h2>
                    <dl>
                        <dt>"ID"</dt>
                        <dd class="id">{now.member.id.to_string()}</dd>
                        <dt>"Joined"</dt>
                        <dd>{api::date(&now.member.joined_at)}</dd>
                        <dt>"Last seen"</dt>
                        <dd>{seen}</dd>
                        <dt>"Signs in with"</dt>
                        <dd>
                            {if now.member.guest {
                                "Nothing, as a guest".into()
                            } else {
                                methods.join(", ")
                            }}
                        </dd>
                        <dt>"Signed-in devices"</dt>
                        <dd>{now.devices}</dd>
                    </dl>
                </section>
                {(!now.member.blocked && !now.member.guest).then(|| character(&now.member))}
                {if is_own {
                    view! {
                        <section class="card">
                            <h2>"This is you"</h2>
                            <p>
                                "Manage your own devices and sign-in methods on "
                                <a href="/account">"your account page"</a> "."
                            </p>
                        </section>
                    }
                        .into_any()
                } else {
                    access(&now).into_any()
                }}
            </div>
        }
    };
    view! {
        <Title text=crate::titled("Member · Admin")/>
        <p class="back"><a href=move || last_list.get()>"← Back to members"</a></p>
        <Trouble task=loading/>
        <Show when=move || shown.with(Option::is_none)>
            <Loading task=loading what="Loading the member…"/>
        </Show>
        {move || shown.get().map(page)}
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let task = admin_task();
    let open = RwSignal::new(None::<bool>);
    Effect::new(move |_| {
        task.run(api::server_settings(), move |now| {
            open.set(Some(now.sign_ups_open));
        });
    });
    let change = move |_| {
        if let Some(now) = open.get_untracked() {
            task.run(api::open_sign_ups(!now), move |now| {
                open.set(Some(now.sign_ups_open));
            });
        }
    };
    view! {
        <Title text=crate::titled("Settings · Admin")/>
        <h1>"Settings"</h1>
        <div class="cards">
            <section class="card" aria-labelledby="sign-ups-title">
                <h2 id="sign-ups-title">"New sign-ups"</h2>
                <Show when=move || open.get().is_none()>
                    <Loading task what="Loading the settings…"/>
                </Show>
                <p role="status">
                    {move || match open.get() {
                        None => "",
                        Some(true) => "Open. Anyone can create an account.",
                        Some(false) => "Paused. Only people who already have an account can sign in.",
                    }}
                </p>
                <button
                    class="quiet"
                    disabled=move || task.waits() || open.get().is_none()
                    on:click=change
                >
                    {move || {
                        if open.get() == Some(false) { "Open sign-ups" } else { "Pause sign-ups" }
                    }}
                </button>
                <Trouble task/>
            </section>
        </div>
    }
}

fn name(member: &Member) -> String {
    member
        .display_name
        .clone()
        .unwrap_or_else(|| "No name yet".into())
}

#[cfg(test)]
mod tests {
    use super::Asked;

    #[test]
    fn the_address_holds_what_was_asked() {
        let mut asked = Asked {
            page: 1,
            ..Asked::default()
        };
        assert_eq!(asked.address(), "/admin/members");
        asked.search = "a&b c".into();
        asked.show = "admins".into();
        assert_eq!(
            asked.page(3),
            "/admin/members?search=a%26b%20c&show=admins&page=3"
        );
    }
}
