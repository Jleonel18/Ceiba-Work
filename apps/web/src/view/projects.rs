//! «Mis proyectos» (E2-2): `docs/mockups/mis-proyectos.html` with the
//! changes of D32.

use ceiba_ui::Msg;
use ceiba_ui::gateway::ProjectRole;
use ceiba_ui::screens::projects::{ListStatus, RoleFilter};
use leptos::prelude::*;

use super::dialogs::{CreateProjectDialog, JoinDialog};
use super::ownership::OwnershipStatus;
use super::{NoticeBox, PlusIcon, TopBar, store};
use crate::address;
use crate::texts::{self, Texts};

/// What the main column shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Content {
    #[default]
    Loading,
    Failed,
    Empty,
    Table,
}

/// Which dialog is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    None,
    Join,
    Create,
}

fn filter_label(texts: &Texts, filter: RoleFilter) -> &'static str {
    match filter {
        RoleFilter::All => texts.all,
        RoleFilter::Role(role) => texts.role(role),
    }
}

#[component]
pub fn ProjectsScreen() -> impl IntoView {
    let store = store();
    // Read as it changes: the mode may arrive after the screen (D63).
    let local = move || store.with(|app| app.is_local());
    let t = move || store.texts();
    let organization = move || {
        store
            .with(|app| {
                app.session()
                    .map(|session| session.organization.name.clone())
            })
            .unwrap_or_default()
    };
    let content = Memo::new(move |_| {
        store.list(|list| match list.status() {
            ListStatus::Loading => Content::Loading,
            ListStatus::Failed => Content::Failed,
            ListStatus::Loaded(_) if list.is_empty_state() => Content::Empty,
            ListStatus::Loaded(_) => Content::Table,
        })
    });
    let open = Memo::new(move |_| {
        store.with(|app| {
            if app.join_dialog().is_some() {
                Open::Join
            } else if app.create_dialog().is_some() {
                Open::Create
            } else {
                Open::None
            }
        })
    });
    let actions = move || {
        view! {
            <div class="actions">
                {move || (!local()).then(|| view! {
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::JoinPressed)>
                        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                            <circle cx="5" cy="8" r="3"/><path d="M8 8h7M12.5 8v2.5M15 8v2"/>
                        </svg>
                        {move || t().join_with_code}
                    </button>
                })}
                <button class="btn go" type="button" on:click=move |_| store.send(Msg::CreatePressed)>
                    <PlusIcon/>{move || t().create_project}
                </button>
            </div>
        }
    };
    view! {
        <TopBar/>
        <div class="page" class:alone=move || content.get() == Content::Empty>
            {move || (content.get() != Content::Empty).then(|| view! { <Rail/> })}
            <main>
                <div class="head">
                    <div>
                        <h1>{move || t().projects}</h1>
                        <p>{move || t().projects_of.0} {organization} {move || t().projects_of.1}</p>
                    </div>
                    {move || (content.get() != Content::Empty).then(actions)}
                </div>
                <OwnershipStatus offered=false/>
                {move || match content.get() {
                    Content::Loading => view! {
                        <div class="tray loading" aria-busy="true">{move || t().loading_projects}</div>
                    }.into_any(),
                    Content::Failed => view! {
                        <div class="failed">
                            <NoticeBox notice=move || t().projects_failed dot="dot signal"/>
                            <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                                {move || t().retry}
                            </button>
                        </div>
                    }.into_any(),
                    Content::Empty => view! {
                        <div class="empty-state">
                            <p><b>{move || if local() { t().no_projects_local.title } else { t().no_projects.title }}</b></p>
                            <p>{move || if local() { t().no_projects_local.detail } else { t().no_projects.detail }}</p>
                            {actions()}
                        </div>
                    }.into_any(),
                    Content::Table => view! { <Table/> <LastOpened/> }.into_any(),
                }}
            </main>
        </div>
        {move || match open.get() {
            Open::None => ().into_any(),
            Open::Join => view! { <JoinDialog/> }.into_any(),
            Open::Create => view! { <CreateProjectDialog/> }.into_any(),
        }}
    }
}

/// The filters by one's role, with their legend.
#[component]
fn Rail() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let filters = move || store.list(|list| list.filters());
    let chosen = move || store.list(|list| Some(list.filter()));
    view! {
        <aside class="side">
            <h2 class="label" id="filters-title">{move || t().my_role}</h2>
            <div class="filters" role="group" aria-labelledby="filters-title">
                {move || filters().into_iter().map(|(filter, count)| view! {
                    <button
                        type="button"
                        class="filter"
                        aria-pressed=move || (chosen() == Some(filter)).to_string()
                        on:click=move |_| store.send(Msg::FilterChosen(filter))
                    >
                        <span>{move || filter_label(t(), filter)}</span>
                        <span>{count}</span>
                    </button>
                }).collect_view()}
            </div>
            <div class="legend">
                {[ProjectRole::Admin, ProjectRole::Member, ProjectRole::ReadOnly].into_iter().map(|role| view! {
                    <span><i class=texts::role_dot(role)></i>{move || t().role_legend(role)}</span>
                }).collect_view()}
            </div>
        </aside>
    }
}

#[component]
fn Table() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let rows = move || store.list(|list| list.visible().into_iter().cloned().collect::<Vec<_>>());
    let organization = move || {
        store
            .with(|app| {
                app.session()
                    .map(|session| session.organization.name.clone())
            })
            .unwrap_or_default()
    };
    view! {
        <table class="table">
            <caption class="sr-only">{move || t().projects_in} {organization}</caption>
            <thead>
                <tr class="label">
                    <th scope="col">{move || t().key}</th>
                    <th scope="col">{move || t().name}</th>
                    <th scope="col" class="role">{move || t().your_role}</th>
                    <th scope="col" class="end"><span class="sr-only">{move || t().actions}</span></th>
                </tr>
            </thead>
            <tbody>
                {move || rows().into_iter().map(|project| {
                    let id = project.id.clone();
                    let href = format!("/projects/{}", project.id.0);
                    let name = project.name.clone();
                    let label = move || format!("{}{name}", t().open_named);
                    let role = project.role;
                    view! {
                        <tr>
                            <th scope="row" class="key">{project.key}</th>
                            <td class="name">{project.name}</td>
                            <td class="role"><i class=texts::role_dot(role)></i>{move || t().role(role)}</td>
                            <td class="end">
                                <a class="open" href=href aria-label=label on:click=move |ev: leptos::ev::MouseEvent| {
                                    if address::plain_click(&ev) {
                                        ev.prevent_default();
                                        store.send(Msg::OpenPressed(id.clone()));
                                    }
                                }>{move || t().open}</a>
                            </td>
                        </tr>
                    }
                }).collect_view()}
            </tbody>
        </table>
    }
}

/// «Último abierto», remembered by this browser (D32).
#[component]
fn LastOpened() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let last = move || store.list(|list| list.last_opened().cloned());
    move || {
        last().map(|project| view! {
            <div class="last">
                <span><b>{move || t().last_opened}</b>{project.key} " · " {project.name}</span>
                <button class="open" type="button" on:click=move |_| store.send(Msg::BackToLastOpenedPressed)>
                    {move || t().back_to_it}
                </button>
            </div>
        })
    }
}
