//! «Mi cuenta» (E1-3, E1-4), as approved in `docs/mockups/mi-cuenta.html`
//! (D36).

use ceiba_ui::Msg;
use ceiba_ui::gateway::SessionStatus;
use ceiba_ui::screens::account::{Loadable, PasswordField, PasswordNotice, SessionNotice};
use leptos::ev;
use leptos::prelude::*;

use super::assistant::Assistant;
use super::email::Emails;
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

#[component]
fn PasswordInput(field: PasswordField) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let show = RwSignal::new(false);
    let (id, autocomplete) = match field {
        PasswordField::Current => ("current", "current-password"),
        PasswordField::New => ("new", "new-password"),
    };
    let missing = move || store.account(|page| page.missing()) == Some(field);
    let error = move || store.account(|page| page.error(field).map(str::to_owned));
    let invalid = move || missing() || error().is_some();
    let sending = move || store.account(|page| page.is_sending());
    let value = move || {
        store.account(|page| match field {
            PasswordField::Current => page.current_password().to_owned(),
            PasswordField::New => page.new_password().to_owned(),
        })
    };
    view! {
        <div class="field">
            <label class="label" for=id>{move || match field {
                PasswordField::Current => t().current_password,
                PasswordField::New => t().new_password,
            }}</label>
            <div class="pw">
                <input
                    class="input"
                    id=id
                    type=move || if show.get() { "text" } else { "password" }
                    autocomplete=autocomplete
                    aria-invalid=move || invalid().to_string()
                    aria-describedby=format!("{id}-msg")
                    readonly=sending
                    prop:value=value
                    on:input=move |ev| store.send(Msg::PasswordTyped(field, event_target_value(&ev)))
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
                {move || if missing() {
                    let text = match field {
                        PasswordField::Current => t().current_missing,
                        PasswordField::New => t().new_missing,
                    };
                    view! { <p class="err"><i class="dot sm signal"></i>{text}</p> }.into_any()
                } else if let Some(code) = error() {
                    view! { <p class="err"><i class="dot sm signal"></i>{t().field_error(&code)}</p> }.into_any()
                } else {
                    (field == PasswordField::New).then(|| view! { <p class="help">{t().password_help}</p> }).into_any()
                }}
            </div>
        </div>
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
