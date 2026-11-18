//! The screen of one project: for now its key and name; the board comes
//! with S4 (D32).

use ceiba_ui::screens::project::ProjectView;
use ceiba_ui::{Msg, Route, Screen};
use leptos::ev;
use leptos::prelude::*;

use super::{NoticeBox, TopBar, store};
use crate::{address, texts};

#[component]
pub fn ProjectScreen() -> impl IntoView {
    let store = store();
    let view_state = move || {
        store.with(|app| match app.screen() {
            Screen::Project(view) => Some(view.clone()),
            _ => None,
        })
    };
    view! {
        <TopBar/>
        <main class="project">
            <a class="back" href="/projects" on:click=move |ev: ev::MouseEvent| {
                if address::plain_click(&ev) {
                    ev.prevent_default();
                    store.send(Msg::Navigate(Route::Projects));
                }
            }>"← Mis proyectos"</a>
            {move || match view_state() {
                Some(ProjectView::Loaded(project)) => view! {
                    <p class="label">{project.key.clone()}</p>
                    <h1>{project.name.clone()}</h1>
                    <p class="role"><i class=texts::role_dot(project.role)></i>{texts::role(project.role)}</p>
                }.into_any(),
                Some(ProjectView::NotFound) => view! {
                    <NoticeBox
                        notice=texts::Notice {
                            title: "No encontramos este proyecto.".to_owned(),
                            detail: "Puede que no exista o que ya no seas miembro.",
                        }
                        dot="dot ro"
                    />
                }.into_any(),
                Some(ProjectView::Failed(_)) => view! {
                    <div class="failed">
                        <NoticeBox notice=texts::unexpected() dot="dot signal"/>
                        <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                            "Reintentar"
                        </button>
                    </div>
                }.into_any(),
                Some(ProjectView::Loading(_)) | None => view! {
                    <p class="loading" aria-busy="true">"Abriendo el proyecto…"</p>
                }.into_any(),
            }}
        </main>
    }
}
