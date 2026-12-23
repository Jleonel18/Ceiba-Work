//! Connecting an AI assistant, in «Mi cuenta»: the personal tokens and how
//! to use a new one (E1-12, E14-7, D73).

use ceiba_ui::gateway::{AccessLevel, AccessTokenInfo, AccessTokenStatus};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::assistant::{AssistantNotice, TokenNameError};
use ceiba_ui::screens::organization::CopyTarget;
use ceiba_ui::{Msg, Route};
use leptos::ev;
use leptos::prelude::*;

use super::{FailureNotice, NoticeBox, Spinner, TextNotice, focus, store};
use crate::{address, time};

/// The way to that part of «Mi cuenta», from where the plugins are chosen.
#[component]
pub fn ConnectLink() -> impl IntoView {
    let store = store();
    view! {
        <a class="link-act" href=address::path(&Route::Account)
            on:click=move |ev: ev::MouseEvent| {
                if address::plain_click(&ev) {
                    ev.prevent_default();
                    store.send(Msg::ConnectAssistantPressed);
                }
            }>{move || store.texts().assistant.go}</a>
    }
}

/// Nothing at all without the plugin, unless there are tokens to revoke.
#[component]
pub fn Assistant() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().assistant;
    let shown = Memo::new(move |_| store.account(|page| page.assistant().is_shown()));
    Effect::new(move |_| {
        if shown.get() && store.account(|page| page.assistant().is_wanted()) {
            request_animation_frame(|| focus("#assistant-title"));
        }
    });
    let failed = Memo::new(move |_| {
        store.account(|page| matches!(page.assistant().tokens(), Loadable::Failed))
    });
    let may_create = Memo::new(move |_| store.account(|page| page.assistant().may_create()));
    let content = move || {
        if failed.get() {
            view! {
                <div class="failed">
                    <NoticeBox notice=move || t().load_failed dot="dot signal"/>
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                        {move || store.texts().retry}
                    </button>
                </div>
            }
            .into_any()
        } else {
            view! { <Tokens/> {move || may_create.get().then(|| view! { <NewToken/> })} }.into_any()
        }
    };
    move || {
        shown.get().then(|| {
            view! {
                <section class="section" aria-labelledby="assistant-title">
                    <div class="section-head">
                        <div><h2 id="assistant-title" tabindex="-1">{move || t().title}</h2><p>{move || t().help}</p></div>
                    </div>
                    <Created/>
                    {content}
                </section>
            }
        })
    }
}

/// The token just created, the only time it is seen, or what happened to
/// another.
#[component]
fn Created() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().assistant;
    let notice = move || {
        let notice = store.account(|page| page.assistant().notice().cloned());
        notice.map(|notice| match notice {
            AssistantNotice::Revoked(name) => {
                let detail = move || {
                    let (before, after) = t().revoked_detail;
                    format!("{before}{name}{after}")
                };
                view! { <TextNotice title=move || t().revoked_title.to_owned() detail=detail dot="dot ro"/> }
                    .into_any()
            }
            AssistantNotice::Failed(failure) => {
                view! { <FailureNotice failure=failure/> }.into_any()
            }
        })
    };
    let created = Memo::new(move |_| {
        store.account(|page| {
            let assistant = page.assistant();
            let token = assistant.created()?.token.clone();
            Some((token, assistant.address()?.to_owned(), assistant.command()?))
        })
    });
    let copied = move || store.account(|page| page.assistant().is_copied());
    let connect = move || {
        created.get().map(|(token, address, command)| {
            view! {
                <div class="codebox connect">
                    <NoticeBox notice=move || t().created dot="dot member"/>
                    <p>{move || t().command_help}</p>
                    <code class="command" tabindex="0">{command}</code>
                    <div class="row">
                        <button class="btn second small" type="button"
                            on:click=move |_| store.send(Msg::CopyPressed(CopyTarget::AssistantCommand))>
                            <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="4.5" y="4.5" width="8" height="8" rx="1.5"/><path d="M9.5 4.5V2.5a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2"/></svg>
                            {move || t().copy_command}
                        </button>
                        <span class="copied" role="status">
                            {move || copied().then(|| view! { <i class="dot sm member"></i>{store.texts().copied} })}
                        </span>
                    </div>
                    <p>
                        {move || t().replace_help.0}<code>"claude mcp remove ceiba"</code>{move || t().replace_help.1}
                    </p>
                    <p>{move || t().others}</p>
                    <dl>
                        <dt class="label">{move || t().address}</dt><dd><code>{address}</code></dd>
                        <dt class="label">{move || t().token_text}</dt><dd><code>{token}</code></dd>
                    </dl>
                </div>
            }
        })
    };
    view! {
        <div class="status" role="status">{notice}</div>
        {connect}
    }
}

#[component]
fn Tokens() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let language = move || store.with(|app| app.language());
    let tokens = Memo::new(move |_| {
        store.account(|page| match page.assistant().tokens() {
            Loadable::Loaded(loaded) => loaded.tokens.clone(),
            _ => Vec::new(),
        })
    });
    let row = move |token: AccessTokenInfo| {
        let active = token.status == AccessTokenStatus::Active;
        let id = token.id;
        let revoking = {
            let id = id.clone();
            move || store.account(|page| page.assistant().is_revoking(&id))
        };
        let expires = token.expires_at;
        let access = move || match token.access {
            AccessLevel::Read => t().assistant.reads,
            AccessLevel::Write => t().assistant.writes,
        };
        view! {
            <tr class:gone=!active>
                <th scope="row" class="first name">{token.name}<span class="narrow-role">{access}</span></th>
                <td class="when">{access}</td>
                <td class="when">{move || time::local(&expires, language(), false)}</td>
                <td class="state">
                    <i class=if active { "dot member" } else { "dot ro" }></i>
                    {move || match token.status {
                        AccessTokenStatus::Active => t().assistant.active,
                        AccessTokenStatus::PasswordChanged => t().assistant.password_changed,
                        AccessTokenStatus::Revoked => t().assistant.revoked,
                        AccessTokenStatus::Expired => t().assistant.expired,
                    }}
                </td>
                <td class="act">
                    {active.then(|| view! {
                        <button class="link-act" type="button" aria-disabled=move || revoking().to_string()
                            on:click=move |_| store.send(Msg::RevokeTokenPressed(id.clone()))>
                            {move || t().assistant.revoke}
                        </button>
                    })}
                </td>
            </tr>
        }
    };
    move || {
        let tokens = tokens.get();
        (!tokens.is_empty()).then(|| {
            view! {
                <table class="table tokens">
                    <thead><tr class="label">
                        <th scope="col" class="first">{move || t().assistant.token}</th>
                        <th scope="col" class="when">{move || t().assistant.can}</th>
                        <th scope="col" class="when">{move || t().expires}</th>
                        <th scope="col" class="state">{move || t().status}</th>
                        <th scope="col" class="act"><span class="sr-only">{move || t().actions}</span></th>
                    </tr></thead>
                    <tbody>{tokens.into_iter().map(row).collect_view()}</tbody>
                </table>
            }
        })
    }
}

#[component]
fn NewToken() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().assistant;
    let creating = move || store.account(|page| page.assistant().is_creating());
    let error = move || store.account(|page| page.assistant().name_error());
    let name = move || store.account(|page| page.assistant().name().to_owned());
    let choice = move |access: AccessLevel| {
        let words = move || match access {
            AccessLevel::Read => t().read,
            AccessLevel::Write => t().write,
        };
        view! {
            <label class="choice">
                <input type="radio" name="token-access"
                    prop:checked=move || store.account(|page| page.assistant().access()) == access
                    on:change=move |_| store.send(Msg::TokenAccessChosen(access))/>
                <span><b>{move || words().title}</b>{move || words().detail}</span>
            </label>
        }
    };
    view! {
        <form class="formcard" novalidate on:submit=move |ev: ev::SubmitEvent| {
            ev.prevent_default();
            store.send(Msg::CreateTokenPressed);
        }>
            <div class="field">
                <label class="label" for="token-name">{move || t().name}</label>
                <input class="input" id="token-name" type="text" autocomplete="off"
                    aria-invalid=move || error().is_some().to_string()
                    aria-describedby="token-name-msg"
                    readonly=creating
                    prop:value=name
                    on:input=move |ev| store.send(Msg::TokenNameTyped(event_target_value(&ev)))/>
                <div id="token-name-msg">
                    {move || match error() {
                        Some(error) => {
                            let text = match error {
                                TokenNameError::Missing => t().name_missing,
                                TokenNameError::Invalid => t().name_invalid,
                            };
                            view! { <p class="err"><i class="dot sm signal"></i>{text}</p> }.into_any()
                        }
                        None => view! { <p class="help">{t().name_help}</p> }.into_any(),
                    }}
                </div>
            </div>
            <fieldset class="field">
                <legend class="label">{move || t().access}</legend>
                <div class="choices">{choice(AccessLevel::Read)}{choice(AccessLevel::Write)}</div>
            </fieldset>
            <div class="foot">
                <button class="btn go" type="submit" aria-disabled=move || creating().to_string()>
                    {move || if creating() {
                        view! { <Spinner/> {t().creating} }.into_any()
                    } else {
                        t().create.into_any()
                    }}
                </button>
            </div>
        </form>
    }
}
