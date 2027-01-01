//! The views: they read the state of the `Store` and send it messages; they
//! decide nothing (D34).

mod account;
mod activity;
mod administration;
mod ai;
mod assistant;
mod attachments;
mod backlog;
mod bell;
mod board;
mod bulk;
mod ceiba;
mod csv;
mod dialogs;
mod email;
mod entry;
mod github;
mod list;
mod login;
mod organization;
mod ownership;
mod plugins;
mod project;
mod project_plugins;
mod projects;
mod reports;
mod sprints;
mod timeline;
mod versions;

use ceiba_ui::app::DepartureKind;
use ceiba_ui::gateway::{Failure, MyOrganization};
use ceiba_ui::screens::organization::CopyTarget;
use ceiba_ui::{Msg, Route, Screen};
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::address;
use crate::store::Store;
use crate::texts::{self, Notice};

/// Which screen is up, to rebuild the page only when it changes and keep
/// the focus of a field while the person types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Starting,
    Login,
    Entry(ceiba_ui::screens::entry::EntryKind),
    Account,
    Organization,
    Questions,
    Plugins,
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
            Screen::Entry(form) => Kind::Entry(form.kind()),
            Screen::Account(_) => Kind::Account,
            Screen::Organization(_) => Kind::Organization,
            Screen::Questions(_) => Kind::Questions,
            Screen::Plugins(_) => Kind::Plugins,
            Screen::Projects(_) => Kind::Projects,
            Screen::Project(_) => Kind::Project,
            Screen::NotInOrganization { .. } => Kind::NotInOrganization,
        })
    });
    let screen = move || match kind.get() {
        Kind::Starting => view! { <div class="starting" aria-busy="true"></div> }.into_any(),
        Kind::Login => view! { <login::LoginScreen/> }.into_any(),
        Kind::Entry(_) => view! { <entry::EntryScreen/> }.into_any(),
        Kind::Account => view! { <account::AccountScreen/> }.into_any(),
        Kind::Organization => view! { <organization::OrganizationScreen/> }.into_any(),
        Kind::Questions => view! { <plugins::QuestionsScreen/> }.into_any(),
        Kind::Plugins => view! { <plugins::PluginsScreen/> }.into_any(),
        Kind::Projects => view! { <projects::ProjectsScreen/> }.into_any(),
        Kind::Project => view! { <project::ProjectScreen/> }.into_any(),
        Kind::NotInOrganization => view! { <NotInOrganization/> }.into_any(),
    };
    let joining = Memo::new(move |_| store.with(|app| app.join_organization().is_some()));
    let founding = Memo::new(move |_| store.with(|app| app.found_organization().is_some()));
    view! {
        {screen}
        {move || joining.get().then(|| view! { <dialogs::JoinOrganizationDialog/> })}
        {move || founding.get().then(|| view! { <dialogs::FoundOrganizationDialog/> })}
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
            <span class="word">"Ceiba Work"</span>
        </a>
    }
}

/// The control strip of the working screens: the brand, the tabs, the
/// language and the person's menu (D36).
#[component]
pub fn TopBar() -> impl IntoView {
    let store = store();
    // Read as it changes: the mode may arrive after the screen (D63).
    let local = move || store.with(|app| app.is_local());
    let t = move || store.texts();
    let open = RwSignal::new(false);
    let username = move || {
        store
            .with(|app| app.session().map(|session| session.username.clone()))
            .unwrap_or_default()
    };
    let email = move || {
        store
            .with(|app| app.session().and_then(|session| session.email.clone()))
            .unwrap_or_default()
    };
    let organization = move || store.organization_name();
    // Each one with whether it is open (E18-3).
    let organizations = move || -> Vec<(MyOrganization, bool)> {
        store.with(|app| {
            app.session().map_or_else(Vec::new, |session| {
                let mine = session.organizations().into_iter();
                mine.map(|one| (one.clone(), one.id == session.organization.id))
                    .collect()
            })
        })
    };
    let several = Memo::new(move |_| organizations().len() > 1);
    let several = move || several.get();
    // Unread ones in another organization (E9-3): the bell has those of this.
    let elsewhere = Memo::new(move |_| store.with(|app| app.has_unread_elsewhere()));
    let initials = move || {
        username()
            .split(['.', '_', '-', ' '])
            .filter_map(|part| part.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase()
    };
    let on_organization = move || store.with(|app| matches!(app.screen(), Screen::Organization(_)));
    let on_plugins = move || store.with(|app| matches!(app.screen(), Screen::Plugins(_)));
    let manages = move || {
        store.with(|app| {
            app.session()
                .is_some_and(|session| session.organization.role.manages_plugins())
        })
    };
    let on_projects =
        move || store.with(|app| matches!(app.screen(), Screen::Projects(_) | Screen::Project(_)));
    let tab = move |route: Route| {
        move |ev: ev::MouseEvent| {
            if address::plain_click(&ev) {
                ev.prevent_default();
                store.send(Msg::Navigate(route.clone()));
            }
        }
    };
    // The menu closes with Escape, the focus back on its button, or with a
    // click anywhere else.
    let escape = window_event_listener(ev::keydown, move |ev: ev::KeyboardEvent| {
        if ev.key() == "Escape" && open.get_untracked() {
            open.set(false);
            focus(".who");
        }
    });
    let outside = window_event_listener(ev::click, move |_| open.set(false));
    on_cleanup(move || {
        escape.remove();
        outside.remove();
    });
    view! {
        <header class="bar">
            <Brand/>
            <nav class="tabs" aria-label=move || t().sections>
                <a href="/projects" aria-current=move || on_projects().then_some("page") on:click=tab(Route::Projects)>
                    {move || t().projects}
                </a>
                {move || (!local()).then(|| view! {
                    <a href="/organization" aria-current=move || on_organization().then_some("page") on:click=tab(Route::Organization)>
                        {move || t().organization}
                    </a>
                })}
                {move || manages().then(|| view! {
                    <a href="/plugins" aria-current=move || on_plugins().then_some("page") on:click=tab(Route::Plugins)>
                        {move || t().plugins.title}
                    </a>
                })}
            </nav>
            <div class="user">
                <bell::BellButton/>
                <LanguageSwitch/>
                <button
                    class="who"
                    type="button"
                    aria-haspopup="menu"
                    aria-label=move || if elsewhere.get() {
                        format!("{}: {}", t().person_menu, t().bell.elsewhere)
                    } else {
                        t().person_menu.to_owned()
                    }
                    aria-expanded=move || open.get().to_string()
                    on:click=move |ev: ev::MouseEvent| {
                        ev.stop_propagation();
                        open.update(|open| *open = !*open);
                        if open.get_untracked() {
                            store.send(Msg::PersonMenuOpened);
                            focus_first_item(".menu.person");
                        }
                    }
                >
                    <span class="org">
                        <span class="label">{organization}</span>
                        <b>{username}</b>
                    </span>
                    <span class="av" aria-hidden="true">
                        {initials}
                        {move || elsewhere.get().then(|| view! { <i class="elsewhere"></i> })}
                    </span>
                    <svg class="chev" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="m3 4.5 3 3 3-3"/></svg>
                </button>
            </div>
            {move || open.get().then(|| view! {
                <div class="menu person" role="menu"
                    on:click=move |ev: ev::MouseEvent| ev.stop_propagation()
                    on:keydown=move |ev: ev::KeyboardEvent| menu_keys(&ev, ".menu.person")>
                    <div class="menu-head"><b>{username}</b><span>{email}</span></div>
                    {move || (!local()).then(|| view! {
                        <a role="menuitem" href="/account" on:click=move |ev: ev::MouseEvent| {
                            if address::plain_click(&ev) {
                                ev.prevent_default();
                                open.set(false);
                                store.send(Msg::Navigate(Route::Account));
                            }
                        }>
                            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><circle cx="8" cy="5.5" r="3"/><path d="M2.5 14c1-2.6 3-3.9 5.5-3.9s4.5 1.3 5.5 3.9"/></svg>
                            {move || t().my_account}
                        </a>
                    })}
                    {move || several().then(|| view! {
                        <div class="orgs" role="group" aria-labelledby="menu-orgs">
                            <div class="menu-label" id="menu-orgs">{move || t().organizations}</div>
                            <For each=organizations key=|one| format!("{one:?}") let(one)>
                                <OrganizationOption one open/>
                            </For>
                        </div>
                        <hr/>
                    })}
                    {move || (!local()).then(|| view! {
                        <button role="menuitem" type="button" on:click=move |_| {
                            open.set(false);
                            // The option goes with the menu: the window gives
                            // the focus back to the button that opened it.
                            focus(".who");
                            store.send(Msg::JoinOrganizationPressed);
                        }>
                            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M2.5 13.5v-11h6v11M8.5 6.5h5v7M1.5 13.5h13M5 5.5h1M5 8.5h1"/></svg>
                            {move || t().join_organization.title}
                        </button>
                    })}
                    {move || store.with(|app| app.offers_founding()).then(|| view! {
                        <button role="menuitem" type="button" on:click=move |_| {
                            open.set(false);
                            focus(".who");
                            store.send(Msg::FoundOrganizationPressed);
                        }>
                            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M8 3v10M3 8h10"/></svg>
                            {move || t().found_organization.title}
                        </button>
                    })}
                    <div class="lang-row"><span>{move || t().language}</span><LanguageSwitch/></div>
                    {move || (!local()).then(|| view! { <hr/> })}
                    {move || (!local()).then(|| view! {
                        <button role="menuitem" type="button" on:click=move |_| {
                            open.set(false);
                            store.send(Msg::LogOutPressed);
                        }>
                            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M6 2.5H3.5v11H6M10 5l3 3-3 3M13 8H6"/></svg>
                            {move || t().sign_out}
                        </button>
                    })}
                </div>
            })}
        </header>
        {move || store.with(|app| app.answers_not_saved()).then(|| view! {
            <div class="signout-failed">
                <NoticeBox notice=move || t().plugins.answers_not_saved dot="dot signal"/>
            </div>
        })}
        {move || store.with(|app| app.no_longer_in().cloned()).map(|departure| {
            let expelled = departure.kind == DepartureKind::Expelled;
            view! {
                <div class="signout-failed" role="status">
                    <div class="notice">
                        <i class=if expelled { "dot signal" } else { "dot member" }></i>
                        <span>
                            <b>{move || t().departed(&departure)}</b>
                            {move || if expelled {
                                t().expelled_detail
                            } else {
                                t().leave_organization.left_detail
                            }}
                        </span>
                    </div>
                </div>
            }
        })}
        {move || store.with(|app| app.just_founded().map(str::to_owned)).map(|organization| view! {
            <div class="signout-failed" role="status">
                <div class="notice">
                    <i class="dot member"></i>
                    <span>
                        <b>{move || t().found_organization.founded.0} {organization.clone()} {move || t().found_organization.founded.1}</b>
                        {move || t().found_organization.founded_detail}
                        <div class="notice-acts">
                            <a class="btn second" href="/organization" on:click=tab(Route::Organization)>
                                {move || t().found_organization.see_code}
                            </a>
                        </div>
                    </span>
                </div>
            </div>
        })}
        {move || store.with(|app| app.sign_out_failed()).then(|| view! {
            <div class="signout-failed">
                <NoticeBox notice=move || t().sign_out_failed dot="dot signal"/>
            </div>
        })}
    }
}

/// An organization of the person's menu, with their role in it and how many
/// notifications they have unread there (E9-3); the one open is checked
/// (E18-3).
#[component]
fn OrganizationOption(one: (MyOrganization, bool), open: RwSignal<bool>) -> impl IntoView {
    let store = store();
    let (organization, current) = one;
    let MyOrganization { id, name, role, .. } = organization;
    let counted = id.clone();
    let unread = Memo::new(move |_| store.with(|app| app.unread_in(&counted)));
    view! {
        <button
            role="menuitemradio"
            type="button"
            aria-checked=current.to_string()
            on:click=move |_| {
                open.set(false);
                store.send(Msg::OrganizationChosen(id.clone()));
                // Another page may be drawn, with its own bar.
                request_animation_frame(|| focus(".who"));
            }
        >
            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                {current.then(|| view! { <path d="m3 8.5 3.2 3.2L13 4.8"/> })}
            </svg>
            <span class="name" title=name.clone()>{name.clone()}</span>
            {move || (unread.get() > 0).then(|| view! {
                <span class="unread">
                    {unread.get()}
                    <span class="sr-only">" " {move || store.texts().bell.unread}</span>
                </span>
            })}
            <span class="tag">{move || store.texts().organization_role(role)}</span>
        </button>
    }
}

/// Focuses the first element that matches `selector`, if any.
pub fn focus(selector: &str) {
    if let Some(element) = document().query_selector(selector).ok().flatten()
        && let Ok(element) = element.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = element.focus();
    }
}

/// Once a menu is drawn, its first option takes the focus (the ARIA
/// menu-button pattern).
pub fn focus_first_item(menu: &'static str) {
    request_animation_frame(move || focus(&format!("{menu} [role^=menuitem]")));
}

/// The arrows, Home and End move the focus between the options of a menu.
pub fn menu_keys(ev: &ev::KeyboardEvent, menu: &str) {
    let key = ev.key();
    if !matches!(key.as_str(), "ArrowDown" | "ArrowUp" | "Home" | "End") {
        return;
    }
    ev.prevent_default();
    let Ok(items) = document().query_selector_all(&format!("{menu} [role^=menuitem]")) else {
        return;
    };
    let items: Vec<web_sys::HtmlElement> = (0..items.length())
        .filter_map(|index| items.item(index))
        .filter_map(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        .collect();
    if items.is_empty() {
        return;
    }
    let active = document().active_element();
    let current = items.iter().position(|item| {
        active
            .as_ref()
            .is_some_and(|active| active.is_same_node(Some(item)))
    });
    let last = items.len() - 1;
    let next = match (key.as_str(), current) {
        ("Home", _) | ("ArrowDown", None) => 0,
        ("End", _) | (_, None) => last,
        ("ArrowDown", Some(index)) => {
            if index == last {
                0
            } else {
                index + 1
            }
        }
        (_, Some(index)) => {
            if index == 0 {
                last
            } else {
                index - 1
            }
        }
    };
    let _ = items[next].focus();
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

/// The notice of a failure a screen has no words of its own for, by its
/// kind (E19-3). A failure of the system says nothing internal and carries,
/// under its sentence, the identifier of the request as the code to report
/// it, with a button to copy it.
#[component]
pub fn FailureNotice(failure: Failure) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let notice = move || t().failure(failure);
    let code = match failure {
        Failure::System {
            request_id: Some(id),
            ..
        } => Some(view! {
            <span class="failure-code">
                {move || t().failures.code}": "<code>{id.to_string()}</code>
                <button class="btn second small" type="button"
                    on:click=move |_| store.send(Msg::CopyPressed(CopyTarget::FailureCode(id)))>
                    {move || t().copy_code}
                </button>
                <span class="copied" role="status">
                    {move || store
                        .with(|app| app.failure_code_copied(id))
                        .then(|| view! { <i class="dot sm member"></i>{t().copied} })}
                </span>
            </span>
        }),
        _ => None,
    };
    // Every failure is an error but a limit (DESIGN.md: signal red is for
    // errors); a change by someone else is red, as on every other screen.
    let dot = match failure {
        Failure::Busy => "dot ro",
        _ => "dot signal",
    };
    view! {
        <div class="notice" role="alert">
            <i class=dot></i>
            <span><b>{move || notice().title}</b>{move || notice().detail}{code}</span>
        </div>
    }
}

/// On the sign-in screens, when the session a sign-in left open could not
/// be closed: it says so and «Reintentar» closes it again (E1-3).
#[component]
pub fn LeftSessionNotice() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    move || {
        store
            .with(|app| app.sign_out_failed() && app.session().is_none())
            .then(|| view! {
                <div class="left-session">
                    <NoticeBox notice=move || t().sign_out_failed dot="dot signal"/>
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::LogOutPressed)>
                        {move || t().retry}
                    </button>
                </div>
            })
    }
}

/// A notice whose words carry a value (a person, a device): the title and
/// the detail are worked out each time the language changes.
#[component]
pub fn TextNotice(
    title: impl Fn() -> String + Send + Sync + 'static,
    detail: impl Fn() -> String + Send + Sync + 'static,
    dot: &'static str,
) -> impl IntoView {
    view! {
        <div class="notice" role="alert">
            <i class=dot></i>
            <span><b>{title}</b>{detail}</span>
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

/// Signed in, but out of the only organization: expelled (D32) or gone on
/// their own (E18-9).
#[component]
fn NotInOrganization() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let departure = Memo::new(move |_| {
        store.with(|app| match app.screen() {
            Screen::NotInOrganization { departure } => departure.clone(),
            _ => None,
        })
    });
    let title = move || match departure.get() {
        Some(departure) => t().departed(&departure),
        None => t().leave_organization.none.to_owned(),
    };
    let detail = move || match departure.get().map(|departure| departure.kind) {
        Some(DepartureKind::Expelled) => t().expelled_detail,
        Some(DepartureKind::Left) => t().leave_organization.left_alone_detail,
        None => t().leave_organization.none_detail,
    };
    view! {
        <main class="out">
            <Brand/>
            <section>
                <h1>{title}</h1>
                <p>{detail}</p>
                <div>
                    <button class="btn go" type="button" on:click=move |_| store.send(Msg::JoinOrganizationPressed)>
                        {move || t().join_organization.title}
                    </button>
                    {move || store.with(|app| app.offers_founding()).then(|| view! {
                        <button class="btn second" type="button" on:click=move |_| store.send(Msg::FoundOrganizationPressed)>
                            {move || t().found_organization.title}
                        </button>
                    })}
                </div>
            </section>
            <LanguageSwitch/>
        </main>
    }
}
