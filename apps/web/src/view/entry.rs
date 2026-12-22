//! The entry screens besides signing in (D36), with the split layout of
//! the login: `docs/mockups/fundar-organizacion.html`, `registro.html` and
//! `codigo-un-solo-uso.html`.

use ceiba_ui::gateway::WorkspaceUse;
use ceiba_ui::screens::entry::{EntryField, EntryKind, EntryNotice};
use ceiba_ui::{Msg, Route};
use leptos::ev;
use leptos::prelude::*;

use super::ceiba::Ceiba;
use super::{FailureNotice, LanguageSwitch, LeftSessionNotice, NoticeBox, Spinner, store};
use crate::address;
use crate::texts::{Notice, Texts};

const ARROW: &str = "M2 8h11M9 4l4 4-4 4";

/// The stroke icon in front of a field.
fn icon(field: EntryField) -> &'static str {
    match field {
        EntryField::OrganizationName => "M3 17V7l7-4 7 4v10M8 17v-5h4v5",
        EntryField::TeamCode | EntryField::ResetCode => {
            "M10 10h8M15.5 10v3M18 10v2.5M6.5 13.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z"
        }
        EntryField::Username => {
            "M10 10.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7ZM3.5 17c1.2-3 3.6-4.5 6.5-4.5s5.3 1.5 6.5 4.5"
        }
        EntryField::Email => {
            "M4 4.5h12a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1-1.5 1.5H4A1.5 1.5 0 0 1 2.5 14V6A1.5 1.5 0 0 1 4 4.5ZM3 5.5l7 5 7-5"
        }
        EntryField::Password => {
            "M5.5 9h9A1.5 1.5 0 0 1 16 10.5v5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 4 15.5v-5A1.5 1.5 0 0 1 5.5 9ZM7 9V6.5a3 3 0 0 1 6 0V9"
        }
    }
}

fn label(t: &Texts, kind: EntryKind, field: EntryField) -> &'static str {
    match field {
        EntryField::OrganizationName => t.organization_name,
        EntryField::TeamCode => t.team_code,
        EntryField::ResetCode => t.reset_code,
        EntryField::Username => t.username,
        EntryField::Email => t.email,
        EntryField::Password if kind == EntryKind::PasswordReset => t.new_password,
        EntryField::Password => t.password,
    }
}

fn placeholder(t: &Texts, field: EntryField) -> &'static str {
    match field {
        EntryField::OrganizationName => t.organization_placeholder,
        EntryField::TeamCode => "XXXX-XXXX-XXXX",
        EntryField::ResetCode => t.reset_code_placeholder,
        EntryField::Username => t.username_placeholder,
        EntryField::Email => t.email_placeholder,
        EntryField::Password => t.choose_password,
    }
}

fn missing(t: &Texts, field: EntryField) -> &'static str {
    match field {
        EntryField::OrganizationName => t.organization_missing,
        EntryField::TeamCode => t.team_code_missing,
        EntryField::ResetCode => t.reset_code_missing,
        EntryField::Username => t.entry_username_missing,
        EntryField::Email => t.email_missing,
        EntryField::Password => t.entry_password_missing,
    }
}

fn help(t: &Texts, field: EntryField) -> Option<&'static str> {
    match field {
        EntryField::TeamCode => Some(t.code_help),
        EntryField::ResetCode => Some(t.reset_code_help),
        EntryField::Username => Some(t.username_help),
        EntryField::Password => Some(t.password_help),
        EntryField::OrganizationName | EntryField::Email => None,
    }
}

fn notice(t: &Texts, notice: EntryNotice) -> Notice {
    match notice {
        EntryNotice::AlreadyFounded => t.already_founded,
        EntryNotice::WrongTeamCode => t.wrong_team_code,
        EntryNotice::InvalidResetCode => t.invalid_reset_code,
        EntryNotice::Failed(failure) => t.failure(failure),
    }
}

/// The id of a field's input, for its label and its message.
fn id(field: EntryField) -> &'static str {
    match field {
        EntryField::OrganizationName => "organization",
        EntryField::TeamCode => "team-code",
        EntryField::ResetCode => "reset-code",
        EntryField::Username => "username",
        EntryField::Email => "email",
        EntryField::Password => "password",
    }
}

#[component]
fn Field(kind: EntryKind, field: EntryField) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let show = RwSignal::new(false);
    let sending = move || store.entry(|form| form.is_sending());
    let is_missing = move || store.entry(|form| form.missing()) == Some(field);
    let error = move || store.entry(|form| form.error(field).map(str::to_owned));
    let invalid = move || is_missing() || error().is_some();
    let code = matches!(field, EntryField::TeamCode | EntryField::ResetCode);
    let kind_of_input = move || match field {
        EntryField::Password if !show.get() => "password",
        EntryField::Email => "email",
        _ => "text",
    };
    let autocomplete = match (field, kind) {
        (EntryField::OrganizationName, _) => "organization",
        (EntryField::Username, _) => "username",
        (EntryField::Email, _) => "email",
        (EntryField::Password, _) => "new-password",
        (EntryField::ResetCode, _) => "one-time-code",
        (EntryField::TeamCode, _) => "off",
    };
    let msg_id = format!("{}-msg", id(field));
    view! {
        <div class="field">
            <label class="label" for=id(field)>{move || label(t(), kind, field)}</label>
            <div class="input" class:code=code class:invalid=invalid>
                <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                    <path d=icon(field)/>
                </svg>
                <input
                    id=id(field)
                    type=kind_of_input
                    autocomplete=autocomplete
                    autocapitalize=if field == EntryField::OrganizationName { "words" } else { "none" }
                    spellcheck="false"
                    placeholder=move || placeholder(t(), field)
                    aria-invalid=move || invalid().to_string()
                    aria-describedby=msg_id.clone()
                    readonly=sending
                    prop:value=move || store.entry(|form| form.value(field).to_owned())
                    on:input=move |ev| store.send(Msg::EntryChanged(field, event_target_value(&ev)))
                />
                {(field == EntryField::Password).then(|| view! {
                    <button
                        type="button"
                        class="eye"
                        aria-label=move || if show.get() { t().hide_password } else { t().show_password }
                        aria-pressed=move || show.get().to_string()
                        on:click=move |_| show.update(|shown| *shown = !*shown)
                    >
                        <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                            <path d="M1.5 10S4.5 4.5 10 4.5 18.5 10 18.5 10 15.5 15.5 10 15.5 1.5 10 1.5 10Z"/>
                            <circle cx="10" cy="10" r="2.5"/>
                        </svg>
                    </button>
                })}
            </div>
            <div id=msg_id>
                {move || if is_missing() {
                    view! { <p class="err"><i class="dot sm signal"></i>{missing(t(), field)}</p> }.into_any()
                } else if let Some(code) = error() {
                    view! { <p class="err"><i class="dot sm signal"></i>{t().field_error(&code)}</p> }.into_any()
                } else {
                    help(t(), field).map(|text| view! { <p class="help">{text}</p> }).into_any()
                }}
            </div>
        </div>
    }
}

/// A link to another route of the entry, handled without reloading.
pub fn go(route: Route) -> impl Fn(ev::MouseEvent) + Clone + 'static {
    move |ev: ev::MouseEvent| {
        if address::plain_click(&ev) {
            ev.prevent_default();
            store().send(Msg::Navigate(route.clone()));
        }
    }
}

#[component]
pub fn EntryScreen() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let host = store.with(|app| app.host().to_owned());
    // The screen is rebuilt when the kind changes (see `Root`).
    let kind = store
        .entry(|form| Some(form.kind()))
        .unwrap_or(EntryKind::Setup);
    // Who answered that it is only for them has no team to invite.
    let alone = store.peek(|app| app.setup_use()) == Some(WorkspaceUse::Personal);
    let sending = move || store.entry(|form| form.is_sending());
    // Only a change of `done` rebuilds the form: a keystroke must keep
    // the focus and the shown password where they are.
    let done = Memo::new(move |_| store.entry(|form| form.is_done()));
    let submit = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        store.send(Msg::EntrySubmitted);
    };
    let top = match kind {
        EntryKind::Setup | EntryKind::Workspace => (move || {
            store
                .with(|app| app.can_go_back())
                .then(|| view! { <BackButton/> })
        })
        .into_any(),
        EntryKind::Register => view! {
            <span>{move || t().have_account}</span>
            <a href="/login" on:click=go(Route::Login)>{move || t().sign_in_title}</a>
        }
        .into_any(),
        EntryKind::PasswordReset => view! {
            <a class="back" href="/login" on:click=go(Route::Login)>{move || t().back_to_sign_in}</a>
        }
        .into_any(),
    };
    let heading = move || match kind {
        EntryKind::Setup => t().setup_title,
        EntryKind::Workspace => t().workspace_title,
        EntryKind::Register => t().register_title,
        EntryKind::PasswordReset => t().reset_title,
    };
    let sub = {
        let host = host.clone();
        move || match kind {
            EntryKind::Setup => {
                let (before, after) = t().setup_sub;
                view! { {before} <b>{host.clone()}</b> {after} }.into_any()
            }
            EntryKind::Workspace => t().workspace_sub.into_any(),
            EntryKind::Register => {
                let (before, after) = t().register_sub;
                view! { {before} <b>{host.clone()}</b> {after} }.into_any()
            }
            EntryKind::PasswordReset => t().reset_sub.into_any(),
        }
    };
    let button = move || {
        let t = t();
        let (idle, busy) = match kind {
            EntryKind::Setup => (t.create_organization, t.creating),
            EntryKind::Workspace => (t.start, t.starting),
            EntryKind::Register => (t.create_account, t.creating_account),
            EntryKind::PasswordReset => (t.save_password, t.saving),
        };
        if sending() {
            view! { <Spinner/> {busy} }.into_any()
        } else if kind == EntryKind::PasswordReset {
            idle.into_any()
        } else {
            view! {
                {idle}
                <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d=ARROW/></svg>
            }
            .into_any()
        }
    };
    let notice = move || {
        store.entry(|form| form.notice()).map(|which| match which {
            EntryNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
            _ => {
                view! { <NoticeBox notice=move || notice(t(), which) dot="dot signal"/> }.into_any()
            }
        })
    };
    view! {
        <Split top=top>
                {move || if done.get() {
                    view! {
                        <div class="form">
                            <h1>{move || t().reset_done.title}</h1>
                            <p class="sub">{move || t().reset_done.detail}</p>
                            <a class="btn go wide" href="/login" on:click=go(Route::Login)>
                                {move || t().sign_in_title}
                                <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d=ARROW/></svg>
                            </a>
                        </div>
                    }
                    .into_any()
                } else {
                    view! {
                        <form on:submit=submit novalidate>
                            <h1>{heading}</h1>
                            <p class="sub">{sub.clone()}</p>
                            {kind.fields().iter().map(|field| view! { <Field kind=kind field=*field/> }).collect_view()}
                            {(kind == EntryKind::Setup && !alone).then(|| view! {
                                <p class="owner-note"><i class="dot sm admin"></i><span>{move || t().owner_note}</span></p>
                            })}
                            {notice}
                            <LeftSessionNotice/>
                            <button class="btn go wide" type="submit" aria-disabled=move || sending().to_string()>
                                {button}
                            </button>
                        </form>
                    }
                    .into_any()
                }}
        </Split>
    }
}

/// The two halves of every entry screen: the illustration, and what the
/// person answers or fills in.
#[component]
pub fn Split(
    /// What goes above, at the right.
    top: AnyView,
    children: Children,
) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let host = store.peek(|app| app.host().to_owned());
    view! {
        <main class="login">
            <section class="visual">
                <Ceiba/>
                <div class="brand light"><span class="mark"><i></i></span>"Ceiba Work"</div>
                <div class="caption">
                    <p class="headline">{move || t().headline}</p>
                    <p>{move || t().tagline}</p>
                </div>
            </section>
            <section class="side">
                <div class="top">
                    <span class="brand narrow"><span class="mark"><i></i></span>"Ceiba Work"</span>
                    {top}
                </div>
                {children()}
                <div class="server"><span><i></i>{host}</span><LanguageSwitch/></div>
            </section>
        </main>
    }
}

/// «Atrás», in the questions and in the form after them.
#[component]
pub fn BackButton() -> impl IntoView {
    let store = store();
    view! {
        <button class="back" type="button" on:click=move |_| store.send(Msg::SetupBackPressed)>
            {move || store.texts().plugins.back}
        </button>
    }
}
