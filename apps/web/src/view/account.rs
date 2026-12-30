//! «Mi cuenta» (E1-3, E1-4), as approved in `docs/mockups/mi-cuenta.html`
//! (D36), and «Desactivar mi cuenta» at its end (E1-10, D103).

use ceiba_ui::gateway::SessionStatus;
use ceiba_ui::screens::account::{
    Deactivation, DeactivationProblem, Loadable, PasswordField, PasswordNotice, SessionNotice,
};
use ceiba_ui::{Msg, Route};
use leptos::ev;
use leptos::prelude::*;

use super::assistant::Assistant;
use super::dialogs::{CloseButton, Modal};
use super::email::Emails;
use super::entry::go;
use super::organization::ConfirmFoot;
use super::{FailureNotice, NoticeBox, Spinner, TextNotice, TopBar, store};
use crate::time;

#[component]
pub fn AccountScreen() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let summary = move || {
        store.with(|app| {
            let Some(session) = app.session() else {
                return String::new();
            };
            let t = store.texts();
            let mut parts = vec![session.username.clone()];
            if let Some(email) = &session.email {
                parts.push(email.clone());
            }
            parts.push(format!(
                "{}{}{}",
                t.organization_role(session.organization.role),
                t.of,
                session.organization.name
            ));
            parts.join(" · ")
        })
    };
    view! {
        <TopBar/>
        <main class="wide-page">
            <div class="head">
                <div>
                    <h1>{move || t().my_account}</h1>
                    <p>{summary}</p>
                </div>
            </div>
            <Sessions/>
            <Emails/>
            <Assistant/>
            <Password/>
            <Deactivate/>
        </main>
    }
}

#[component]
fn Sessions() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let language = move || store.with(|app| app.language());
    let status = move || {
        store.account(|page| page.session_notice().cloned()).map(|notice| match notice {
            SessionNotice::Closed(device) => {
                let detail = move || {
                    let t = t();
                    let (before, after) = t.session_closed_detail;
                    let device = device.clone().unwrap_or_else(|| t.unnamed_device.to_owned());
                    format!("{before}{device}{after}")
                };
                view! {
                    <TextNotice title=move || t().session_closed_title.to_owned() detail=detail dot="dot ro"/>
                }
                .into_any()
            }
            SessionNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
        })
    };
    let content = move || {
        match store.account(|page| page.sessions().clone()) {
        Loadable::Loading => view! { <div class="tray loading" aria-busy="true">"…"</div> }.into_any(),
        Loadable::Failed => view! {
            <div class="failed">
                <NoticeBox notice=move || t().sessions_failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                    {move || t().retry}
                </button>
            </div>
        }
        .into_any(),
        Loadable::Loaded(sessions) => view! {
            <table class="table">
                <thead><tr class="label">
                    <th scope="col" class="first">{move || t().device}</th>
                    <th scope="col" class="when">{move || t().started}</th>
                    <th scope="col" class="when">{move || t().expires}</th>
                    <th scope="col" class="state">{move || t().status}</th>
                    <th scope="col" class="act"><span class="sr-only">{move || t().actions}</span></th>
                </tr></thead>
                <tbody>
                    {sessions.into_iter().map(|session| {
                        let id = session.id.clone();
                        let active = session.status == SessionStatus::Active;
                        let closable = active && !session.current;
                        let closing = {
                            let id = id.clone();
                            move || store.account(|page| page.closing() == Some(&id))
                        };
                        let device = session.device.clone();
                        let started = session.started_at.clone();
                        let expires = session.expires_at.clone();
                        view! {
                            <tr class:mine=session.current class:gone=!active>
                                <th scope="row" class="first name">
                                    {move || device.clone().unwrap_or_else(|| t().unnamed_device.to_owned())}
                                    {session.current.then(|| view! { <span class="you">{move || t().this_session}</span> })}
                                </th>
                                <td class="when">{move || time::local(&started, language(), true)}</td>
                                <td class="when">{move || time::local(&expires, language(), false)}</td>
                                <td class="state">
                                    <i class=if active { "dot member" } else { "dot ro" }></i>
                                    {move || t().session_status(session.status)}
                                </td>
                                <td class="act">
                                    {closable.then(|| view! {
                                        <button class="link-act" type="button" aria-disabled=move || closing().to_string()
                                            on:click=move |_| store.send(Msg::CloseSessionPressed(id.clone()))>
                                            {move || t().close_session}
                                        </button>
                                    })}
                                </td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
        }
        .into_any(),
    }
    };
    view! {
        <section class="section" aria-labelledby="sessions-title">
            <div class="section-head">
                <div><h2 id="sessions-title">{move || t().sessions}</h2><p>{move || t().sessions_help}</p></div>
            </div>
            <div class="status" role="status">{status}</div>
            {content}
        </section>
    }
}

/// A password with its label, the button that shows it and, under it, what
/// is wrong or a help.
#[component]
fn PasswordBox(
    id: &'static str,
    autocomplete: &'static str,
    label: impl Fn() -> &'static str + Send + Sync + 'static,
    value: impl Fn() -> String + Send + Sync + 'static,
    sending: impl Fn() -> bool + Send + Sync + 'static,
    /// What is wrong with it, if anything.
    problem: impl Fn() -> Option<&'static str> + Send + Sync + Copy + 'static,
    #[prop(optional)] help: Option<Signal<&'static str>>,
    typed: impl Fn(String) + 'static,
) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let show = RwSignal::new(false);
    view! {
        <div class="field">
            <label class="label" for=id>{label}</label>
            <div class="pw">
                <input
                    class="input"
                    id=id
                    type=move || if show.get() { "text" } else { "password" }
                    autocomplete=autocomplete
                    aria-invalid=move || problem().is_some().to_string()
                    aria-describedby=format!("{id}-msg")
                    readonly=sending
                    prop:value=value
                    on:input=move |ev| typed(event_target_value(&ev))
                />
                <button type="button" class="eye"
                    aria-label=move || if show.get() { t().hide_password } else { t().show_password }
                    aria-pressed=move || show.get().to_string()
                    on:click=move |_| show.update(|shown| *shown = !*shown)>
                    <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                        <path d="M1.5 10S4.5 4.5 10 4.5 18.5 10 18.5 10 15.5 15.5 10 15.5 1.5 10 1.5 10Z"/>
                        <circle cx="10" cy="10" r="2.5"/>
                    </svg>
                </button>
            </div>
            <div id=format!("{id}-msg")>
                {move || match problem() {
                    Some(text) => view! { <p class="err"><i class="dot sm signal"></i>{text}</p> }.into_any(),
                    None => help.map(|help| view! { <p class="help">{move || help.get()}</p> }).into_any(),
                }}
            </div>
        </div>
    }
}

#[component]
fn PasswordInput(field: PasswordField) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let problem = move || {
        if store.account(|page| page.missing()) == Some(field) {
            Some(match field {
                PasswordField::Current => t().current_missing,
                PasswordField::New => t().new_missing,
            })
        } else {
            store
                .account(|page| page.error(field).map(str::to_owned))
                .map(|code| t().field_error(&code))
        }
    };
    let sending = move || store.account(|page| page.is_sending());
    let typed = move |value| store.send(Msg::PasswordTyped(field, value));
    match field {
        PasswordField::Current => view! {
            <PasswordBox id="current" autocomplete="current-password"
                label=move || t().current_password
                value=move || store.account(|page| page.current_password().to_owned())
                sending=sending problem=problem typed=typed/>
        }
        .into_any(),
        PasswordField::New => view! {
            <PasswordBox id="new" autocomplete="new-password"
                label=move || t().new_password
                value=move || store.account(|page| page.new_password().to_owned())
                sending=sending problem=problem typed=typed
                help=Signal::derive(move || t().password_help)/>
        }
        .into_any(),
    }
}

#[component]
fn Password() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let sending = move || store.account(|page| page.is_sending());
    let notice = move || {
        store
            .account(|page| page.password_notice())
            .map(|notice| match notice {
                PasswordNotice::Changed => {
                    view! { <NoticeBox notice=move || t().password_changed dot="dot member"/> }
                        .into_any()
                }
                PasswordNotice::TooManyAttempts => {
                    view! { <NoticeBox notice=move || t().password_too_many_attempts dot="dot ro"/> }
                        .into_any()
                }
                PasswordNotice::Failed(failure) => {
                    view! { <FailureNotice failure=failure/> }.into_any()
                }
            })
    };
    view! {
        <section class="section" aria-labelledby="password-title">
            <div class="section-head">
                <div><h2 id="password-title">{move || t().password_section}</h2><p>{move || t().password_section_help}</p></div>
            </div>
            <form class="formcard" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::ChangePasswordPressed);
            }>
                {notice}
                <PasswordInput field=PasswordField::Current/>
                <PasswordInput field=PasswordField::New/>
                <div class="foot">
                    <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                        {move || if sending() {
                            view! { <Spinner/> {t().changing} }.into_any()
                        } else {
                            t().change_password.into_any()
                        }}
                    </button>
                </div>
            </form>
        </section>
    }
}

/// «Desactivar mi cuenta» (E1-10, D103). An owner sees what to do first in
/// the place of the button.
#[component]
fn Deactivate() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let owned =
        Memo::new(move |_| store.with(|app| app.transfer_before_deactivating().map(str::to_owned)));
    let open = Memo::new(move |_| store.account(|page| page.deactivation().is_some()));
    view! {
        <section class="section deactivate" aria-labelledby="deactivate-title">
            <div class="section-head">
                <div><h2 id="deactivate-title">{move || t().deactivation.title}</h2><p>{move || t().deactivation.help}</p></div>
                {move || owned.get().is_none().then(|| view! {
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::DeactivateAccountPressed)>
                        {move || t().deactivation.title}
                    </button>
                })}
            </div>
            <div class="status" role="status">
                {move || owned.get().map(|organization| {
                    let title = move || {
                        let (before, after) = t().deactivation.owner;
                        format!("{before}{organization}{after}")
                    };
                    view! {
                        <TextNotice title=title detail=move || t().deactivation.owner_detail.to_owned() dot="dot ro"/>
                        <a class="btn second" href="/organization" on:click=go(Route::Organization)>
                            {move || t().deactivation.go_to_organization}
                        </a>
                    }
                })}
            </div>
            {move || open.get().then(|| view! { <DeactivateDialog/> })}
        </section>
    }
}

#[component]
fn DeactivateDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let problem = move || store.account(|page| page.deactivation().and_then(Deactivation::problem));
    let sending =
        move || store.account(|page| page.deactivation().is_some_and(Deactivation::is_sending));
    let wrong = move || match problem()? {
        DeactivationProblem::PasswordMissing => Some(t().current_missing),
        DeactivationProblem::WrongPassword => Some(t().field_error("wrong_current_password")),
        _ => None,
    };
    let notice = move || match problem()? {
        DeactivationProblem::TooManyAttempts => Some(
            view! { <NoticeBox notice=move || t().deactivation.too_many_attempts dot="dot ro"/> }
                .into_any(),
        ),
        DeactivationProblem::Failed(failure) => {
            Some(view! { <FailureNotice failure=failure/> }.into_any())
        }
        _ => None,
    };
    view! {
        <Modal title_id="deactivation-title" help_id="deactivation-help">
            <form class="confirm" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::DialogConfirmed);
            }>
                <div class="dlg-head">
                    <div>
                        <h2 id="deactivation-title">{move || t().deactivation.title}</h2>
                        <p id="deactivation-help">{move || t().deactivation.window_help}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <ul class="consequences">
                        {move || t().deactivation.consequences.map(|line| view! { <li>{line}</li> }).collect_view()}
                    </ul>
                    {notice}
                    <PasswordBox id="deactivation-password" autocomplete="current-password"
                        label=move || t().current_password
                        value=move || store.account(|page| {
                            page.deactivation().map(|window| window.password().to_owned()).unwrap_or_default()
                        })
                        sending=sending problem=wrong
                        typed=move |value| store.send(Msg::DeactivationPasswordTyped(value))/>
                </div>
                <ConfirmFoot label=move || t().deactivation.title sending=sending/>
            </form>
        </Modal>
    }
}
