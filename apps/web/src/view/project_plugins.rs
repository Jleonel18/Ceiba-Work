//! The plugins a project uses, for its admins (E11-3, D80).

use ceiba_ui::gateway::ProjectId;
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::{Msg, Route};
use leptos::ev;
use leptos::prelude::*;

use super::assistant::ConnectLink;
use super::github::KeptRepositories;
use super::{FailureNotice, NoticeBox, store};
use crate::address;

/// The tab of the project where a plugin is set up.
fn own_tab(id: &str, project: ProjectId) -> Option<Route> {
    match id {
        "github" => Some(Route::ProjectGitHub(project)),
        "ai" => Some(Route::ProjectAi(project)),
        _ => None,
    }
}

#[component]
fn Row(id: String) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().plugins;
    let id = StoredValue::new(id);
    let words = move || t().plugin(&id.read_value());
    let name = move || words().map_or_else(|| id.get_value(), |words| words.title.to_owned());
    let on = Memo::new(move |_| store.project(|page| page.plugins().is_on(&id.read_value())));
    let saving = move || store.project(|page| page.plugins().is_saving());
    let failure =
        Memo::new(move |_| store.project(|page| page.plugins().failure(&id.read_value())));
    let configure = Memo::new(move |_| {
        store.project(|page| {
            let id = id.read_value();
            let configurable = page.is_configurable(&id);
            configurable
                .then(|| own_tab(&id, page.project().id.clone()))
                .flatten()
        })
    });
    let link = move || {
        configure.get().map(|route| {
            let path = address::path(&route);
            view! {
                <a class="link-act" href=path aria-label=move || format!("{}: {}", t().configure, name())
                    on:click=move |ev: ev::MouseEvent| {
                        if address::plain_click(&ev) {
                            ev.prevent_default();
                            store.send(Msg::Navigate(route.clone()));
                        }
                    }>{move || t().configure}</a>
            }
        })
    };
    let connects = Memo::new(move |_| {
        store.project(|page| *id.read_value() == "mcp" && page.is_configurable("mcp"))
    });
    view! {
        <li>
            <span><b>{name}</b><span class="what">{move || words().map(|words| words.detail)}</span></span>
            {link}
            {move || connects.get().then(|| view! { <ConnectLink/> })}
            <button class="switch" type="button" role="switch" aria-label=name
                aria-checked=move || on.get().to_string() aria-disabled=move || saving().to_string()
                on:click=move |_| store.send(Msg::ProjectPluginToggled(id.get_value()))><i></i></button>
            <div class="status" role="status">
                {move || failure.get().map(|failure| view! { <FailureNotice failure=failure/> })}
            </div>
            {(*id.read_value() == "github").then(|| view! { <KeptRepositories/> })}
        </li>
    }
}

#[component]
pub fn ProjectPluginsTab() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().plugins;
    // Only which they are: a switch that changes keeps its row, and focus.
    let state = Memo::new(move |_| {
        store.project(|page| match page.plugins().state() {
            Loadable::Loading => None,
            Loadable::Failed => Some(Err(())),
            Loadable::Loaded(list) => {
                let ids = list.iter().map(|one| one.id.clone());
                Some(Ok(ids.collect::<Vec<_>>()))
            }
        })
    });
    let content = move || {
        match state.get() {
        None => view! { <div class="tray loading" aria-busy="true">"…"</div> }.into_any(),
        Some(Err(())) => view! {
            <div class="failed">
                <NoticeBox notice=move || t().project_load_failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                    {move || store.texts().retry}
                </button>
            </div>
        }
        .into_any(),
        Some(Ok(ids)) => view! {
            <ul role="list">
                {ids.into_iter().map(|id| view! { <Row id=id/> }).collect_view()}
            </ul>
        }
        .into_any(),
    }
    };
    view! {
        <section class="section project-plugins" aria-labelledby="project-plugins-title">
            <div class="section-head">
                <div>
                    <h2 id="project-plugins-title">{move || t().title}</h2>
                    <p>{move || t().project_help}</p>
                </div>
            </div>
            {content}
        </section>
    }
}
