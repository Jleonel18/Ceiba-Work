//! The views: they read the state of the `Store` and send it messages; they
//! decide nothing (D34).

mod dialogs;
mod login;
mod project;
mod projects;

use ceiba_ui::{Msg, Route, Screen};
use leptos::ev;
use leptos::prelude::*;

use crate::address;
use crate::store::Store;
use crate::texts::{self, Notice};

/// Which screen is up, to rebuild the page only when it changes and keep
/// the focus of a field while the person types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Starting,
    Login,
    Projects,
    Project,
    NotInOrganization,
}

#[component]
pub fn Root() -> impl IntoView {
    let store = Store::start();
    provide_context(store);
    // The back and forward buttons of the browser.
    let back = window_event_listener(ev::popstate, move |_| {
        store.send_from_history(Msg::Navigate(address::route(&address::current_path())));
    });
    on_cleanup(move || back.remove());
    // The language of the page, for screen readers and the spell checker.
    Effect::new(move |_| {
        let tag = store.with(|app| app.language().tag());
        if let Some(html) = document().document_element() {
            let _ = html.set_attribute("lang", tag);
        }
    });
    let kind = Memo::new(move |_| {
        store.with(|app| match app.screen() {
            Screen::Starting => Kind::Starting,
            Screen::Login(_) => Kind::Login,
            Screen::Projects(_) => Kind::Projects,
            Screen::Project(_) => Kind::Project,
            Screen::NotInOrganization { .. } => Kind::NotInOrganization,
        })
    });
    move || match kind.get() {
        Kind::Starting => view! { <div class="starting" aria-busy="true"></div> }.into_any(),
        Kind::Login => view! { <login::LoginScreen/> }.into_any(),
        Kind::Projects => view! { <projects::ProjectsScreen/> }.into_any(),
        Kind::Project => view! { <project::ProjectScreen/> }.into_any(),
        Kind::NotInOrganization => view! { <NotInOrganization/> }.into_any(),
    }
}

pub fn store() -> Store {
    expect_context::<Store>()
}

/// The brand: the power dot and the name.
#[component]
pub fn Brand() -> impl IntoView {
    view! {
        <a class="brand" href="/projects" on:click=move |ev: ev::MouseEvent| {
            if address::plain_click(&ev) {
                ev.prevent_default();
                store().send(Msg::Navigate(Route::Projects));
            }
        }>
            <span class="mark"><i></i></span>
            "Ceiba Work"
        </a>
    }
}

/// The control strip of the working screens.
#[component]
pub fn TopBar() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let username = move || {
        store
            .with(|app| app.session().map(|session| session.username.clone()))
            .unwrap_or_default()
    };
    let organization = move || {
        store
            .with(|app| {
                app.session()
                    .map(|session| session.organization.name.clone())
            })
            .unwrap_or_default()
    };
    let initials = move || {
        username()
            .split(['.', '_', '-', ' '])
            .filter_map(|part| part.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase()
    };
    view! {
        <header class="bar">
            <Brand/>
            <nav class="tabs" aria-label=move || t().sections>
                <a href="/projects" aria-current="page" on:click=move |ev: ev::MouseEvent| {
                    if address::plain_click(&ev) {
                        ev.prevent_default();
                        store.send(Msg::Navigate(Route::Projects));
                    }
                }>{move || t().projects}</a>
            </nav>
            <div class="user">
                <LanguageSwitch/>
                <div class="org">
                    <span class="label">{organization}</span>
                    <b>{username}</b>
                </div>
                <span class="av" aria-hidden="true">{initials}</span>
            </div>
        </header>
    }
}

/// The language selector: «ES · EN», the current one pressed (D35). Each
/// language is named in itself, whatever the interface is in.
#[component]
pub fn LanguageSwitch() -> impl IntoView {
    let store = store();
    let current = move || store.with(|app| app.language());
    view! {
        <div class="lang" role="group" aria-label=move || store.texts().language>
            {texts::LANGUAGES.into_iter().map(|(language, short, name)| view! {
                <button
                    type="button"
                    lang=language.tag()
                    aria-label=name
                    aria-pressed=move || (current() == language).to_string()
                    on:click=move |_| store.send(Msg::LanguageChosen(language))
                >
                    {short}
                </button>
            }).collect_view()}
        </div>
    }
}

/// A notice: an indicator dot and the sentence (DESIGN.md, «Aviso»). It
/// reads its words as the language changes.
#[component]
pub fn NoticeBox(
    notice: impl Fn() -> Notice + Copy + Send + Sync + 'static,
    dot: &'static str,
) -> impl IntoView {
    view! {
        <div class="notice" role="alert">
            <i class=dot></i>
            <span><b>{move || notice().title}</b>{move || notice().detail}</span>
        </div>
    }
}

/// The small turning stroke of a button that waits for an answer.
#[component]
pub fn Spinner() -> impl IntoView {
    view! {
        <svg class="spin" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <path d="M7 1.5a5.5 5.5 0 1 1-5.5 5.5"/>
        </svg>
    }
}

#[component]
pub fn PlusIcon() -> impl IntoView {
    view! {
        <svg width="14" height="14" viewBox="0 0 14 14" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <path d="M7 1v12M1 7h12"/>
        </svg>
    }
}

/// Signed in, but expelled from the only organization (D32).
#[component]
fn NotInOrganization() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let organization = move || {
        store.with(|app| match app.screen() {
            Screen::NotInOrganization { organization } => organization.clone(),
            _ => String::new(),
        })
    };
    view! {
        <main class="out">
            <Brand/>
            <section>
                <h1>{move || t().expelled.0} {organization} {move || t().expelled.1}</h1>
                <p>{move || t().expelled_detail}</p>
            </section>
            <LanguageSwitch/>
        </main>
    }
}
