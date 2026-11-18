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
    let t = move || store.texts();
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
            }>{move || t().back_to_projects}</a>
            {move || match view_state() {
                Some(ProjectView::Loaded(project)) => view! {
                    <p class="label">{project.key.clone()}</p>
                    <h1>{project.name.clone()}</h1>
                    <p class="role"><i class=texts::role_dot(project.role)></i>{move || t().role(project.role)}</p>
                }.into_any(),
                Some(ProjectView::NotFound) => view! {
                    <NoticeBox notice=move || t().project_not_found dot="dot ro"/>
                }.into_any(),
                Some(ProjectView::Failed(_)) => view! {
                    <div class="failed">
                        <NoticeBox notice=move || t().unexpected dot="dot signal"/>
                        <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                            {move || t().retry}
                        </button>
                    </div>
                }.into_any(),
                Some(ProjectView::Loading(_)) | None => view! {
                    <p class="loading" aria-busy="true">{move || t().opening_project}</p>
                }.into_any(),
            }}
        </main>
    }
}
