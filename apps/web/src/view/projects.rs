//! «Mis proyectos» (E2-2): `docs/mockups/mis-proyectos.html` with the
//! changes of D32.

use ceiba_ui::Msg;
use ceiba_ui::gateway::ProjectRole;
use ceiba_ui::screens::projects::{ListStatus, RoleFilter};
use leptos::prelude::*;

use super::dialogs::{CreateProjectDialog, JoinDialog};
use super::{NoticeBox, PlusIcon, TopBar, store};
use crate::{address, texts};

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

fn filter_label(filter: RoleFilter) -> &'static str {
    match filter {
        RoleFilter::All => "Todos",
        RoleFilter::Role(role) => texts::role(role),
    }
}

#[component]
pub fn ProjectsScreen() -> impl IntoView {
    let store = store();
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
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::JoinPressed)>
                    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                        <circle cx="5" cy="8" r="3"/><path d="M8 8h7M12.5 8v2.5M15 8v2"/>
                    </svg>
                    "Unirme con un código"
                </button>
                <button class="btn go" type="button" on:click=move |_| store.send(Msg::CreatePressed)>
                    <PlusIcon/>"Crear proyecto"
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
                        <h1>"Proyectos"</h1>
                        <p>"Los proyectos de " {organization} " en los que participas."</p>
                    </div>
                    {move || (content.get() != Content::Empty).then(actions)}
                </div>
                {move || match content.get() {
                    Content::Loading => view! {
                        <div class="tray loading" aria-busy="true">"Cargando tus proyectos…"</div>
                    }.into_any(),
                    Content::Failed => view! {
                        <div class="failed">
                            <NoticeBox
                                notice=texts::Notice {
                                    title: "No pudimos cargar tus proyectos.".to_owned(),
                                    detail: "Revisa tu conexión y vuelve a intentarlo.",
                                }
                                dot="dot signal"
                            />
                            <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                                "Reintentar"
                            </button>
                        </div>
                    }.into_any(),
                    Content::Empty => view! {
                        <div class="empty-state">
                            <p><b>"Todavía no estás en ningún proyecto."</b></p>
                            <p>"Crea uno o únete a uno con el código que te dio su admin."</p>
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
    let filters = move || store.list(|list| list.filters());
    let chosen = move || store.list(|list| Some(list.filter()));
    view! {
        <aside class="side">
            <h2 class="label" id="filters-title">"Mi papel"</h2>
            <div class="filters" role="group" aria-labelledby="filters-title">
                {move || filters().into_iter().map(|(filter, count)| view! {
                    <button
                        type="button"
                        class="filter"
                        aria-pressed=move || (chosen() == Some(filter)).to_string()
                        on:click=move |_| store.send(Msg::FilterChosen(filter))
                    >
                        <span>{filter_label(filter)}</span>
                        <span>{count}</span>
                    </button>
                }).collect_view()}
            </div>
            <div class="legend">
                {[ProjectRole::Admin, ProjectRole::Member, ProjectRole::ReadOnly].into_iter().map(|role| view! {
                    <span><i class=texts::role_dot(role)></i>{texts::role_legend(role)}</span>
                }).collect_view()}
            </div>
        </aside>
    }
}

#[component]
fn Table() -> impl IntoView {
    let store = store();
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
            <caption class="sr-only">"Tus proyectos en " {organization}</caption>
            <thead>
                <tr class="label">
                    <th scope="col">"Clave"</th>
                    <th scope="col">"Nombre"</th>
                    <th scope="col" class="role">"Tu papel"</th>
                    <th scope="col" class="end"><span class="sr-only">"Acciones"</span></th>
                </tr>
            </thead>
            <tbody>
                {move || rows().into_iter().map(|project| {
                    let id = project.id.clone();
                    let href = format!("/projects/{}", project.id.0);
                    let label = format!("Abrir {}", project.name);
                    view! {
                        <tr>
                            <th scope="row" class="key">{project.key}</th>
                            <td class="name">{project.name}</td>
                            <td class="role"><i class=texts::role_dot(project.role)></i>{texts::role(project.role)}</td>
                            <td class="end">
                                <a class="open" href=href aria-label=label on:click=move |ev: leptos::ev::MouseEvent| {
                                    if address::plain_click(&ev) {
                                        ev.prevent_default();
                                        store.send(Msg::OpenPressed(id.clone()));
                                    }
                                }>"Abrir"</a>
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
    let last = move || store.list(|list| list.last_opened().cloned());
    move || {
        last().map(|project| view! {
            <div class="last">
                <span><b>"Último abierto: "</b>{project.key} " · " {project.name}</span>
                <button class="open" type="button" on:click=move |_| store.send(Msg::BackToLastOpenedPressed)>
                    "Volver a él"
                </button>
            </div>
        })
    }
}
