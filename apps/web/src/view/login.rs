//! Sign in (E1-3), as approved in `docs/mockups/login.html` (D32).

use ceiba_ui::screens::login::{LoginField, LoginNotice};
use ceiba_ui::{Msg, Route};
use leptos::ev;
use leptos::prelude::*;

use super::ceiba::Ceiba;
use super::entry::go;
use super::{FailureNotice, LanguageSwitch, LeftSessionNotice, NoticeBox, Spinner, store};

#[component]
pub fn LoginScreen() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let show_password = RwSignal::new(false);
    let host = store.with(|app| app.host().to_owned());
    let sending = move || store.login(|form| form.is_sending());
    let missing = move || store.login(|form| form.missing());
    let notice = move || {
        store.login(|form| form.notice()).map(|notice| {
            if let LoginNotice::Failed(failure) = notice {
                return view! { <FailureNotice failure=failure/> }.into_any();
            }
            let dot = match notice {
                LoginNotice::SessionEnded
                | LoginNotice::AccountDeactivated
                | LoginNotice::Deactivated => "dot ro",
                _ => "dot signal",
            };
            view! { <NoticeBox notice=move || t().login_notice(notice) dot=dot/> }.into_any()
        })
    };
    let submit = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        store.send(Msg::LogInPressed);
    };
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
                    <span>{move || t().first_time}</span>
                    <a href="/register" on:click=go(Route::Register)>{move || t().register}</a>
                </div>
                <form on:submit=submit novalidate>
                    <h1>{move || t().sign_in_title}</h1>
                    <p class="sub">{move || t().sign_in_to.0} {host.clone()} {move || t().sign_in_to.1}</p>
                    <div class="field">
                        <label class="label" for="username">{move || t().username}</label>
                        <div class="input" class:invalid=move || missing() == Some(LoginField::Username)>
                            <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                                <circle cx="10" cy="7" r="3.5"/>
                                <path d="M3.5 17c1.2-3 3.6-4.5 6.5-4.5s5.3 1.5 6.5 4.5"/>
                            </svg>
                            <input
                                id="username"
                                autocomplete="username"
                                autocapitalize="none"
                                spellcheck="false"
                                placeholder=move || t().username_placeholder
                                autofocus
                                aria-invalid=move || (missing() == Some(LoginField::Username)).to_string()
                                aria-describedby="username-msg"
                                readonly=sending
                                prop:value=move || store.login(|form| form.username().to_owned())
                                on:input=move |ev| store.send(Msg::UsernameChanged(event_target_value(&ev)))
                            />
                        </div>
                        <div id="username-msg">
                            {move || (missing() == Some(LoginField::Username)).then(|| view! {
                                <p class="err"><i class="dot sm signal"></i>{t().username_missing}</p>
                            })}
                        </div>
                    </div>
                    <div class="field">
                        <label class="label" for="password">{move || t().password}</label>
                        <div class="input" class:invalid=move || missing() == Some(LoginField::Password)>
                            <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                                <rect x="4" y="9" width="12" height="8" rx="1.5"/>
                                <path d="M7 9V6.5a3 3 0 0 1 6 0V9"/>
                            </svg>
                            <input
                                id="password"
                                type=move || if show_password.get() { "text" } else { "password" }
                                autocomplete="current-password"
                                placeholder=move || t().password_placeholder
                                aria-invalid=move || (missing() == Some(LoginField::Password)).to_string()
                                aria-describedby="password-msg"
                                readonly=sending
                                prop:value=move || store.login(|form| form.password().to_owned())
                                on:input=move |ev| store.send(Msg::PasswordChanged(event_target_value(&ev)))
                            />
                            <button
                                type="button"
                                class="eye"
                                aria-label=move || if show_password.get() { t().hide_password } else { t().show_password }
                                aria-pressed=move || show_password.get().to_string()
                                on:click=move |_| show_password.update(|shown| *shown = !*shown)
                            >
                                <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                                    <path d="M1.5 10S4.5 4.5 10 4.5 18.5 10 18.5 10 15.5 15.5 10 15.5 1.5 10 1.5 10Z"/>
                                    <circle cx="10" cy="10" r="2.5"/>
                                </svg>
                            </button>
                        </div>
                        <div id="password-msg">
                            {move || (missing() == Some(LoginField::Password)).then(|| view! {
                                <p class="err"><i class="dot sm signal"></i>{t().password_missing}</p>
                            })}
                        </div>
                    </div>
                    <p class="hint"><i></i>{move || t().session_lasts}</p>
                    {notice}
                    {move || store.login(|form| form.offers_reactivation()).then(|| view! {
                        <button class="btn go wide reactivate" type="button" on:click=move |_| store.send(Msg::ReactivatePressed)>
                            {move || t().reactivate}
                        </button>
                    })}
                    <LeftSessionNotice/>
                    // The main action is reactivating while it is offered (E1-10).
                    <button class="btn wide" type="submit" aria-disabled=move || sending().to_string()
                        class:go=move || !store.login(|form| form.offers_reactivation())
                        class:second=move || store.login(|form| form.offers_reactivation())>
                        {move || if sending() {
                            view! { <Spinner/> {t().entering} }.into_any()
                        } else {
                            view! {
                                {t().enter}
                                <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                                    <path d="M2 8h11M9 4l4 4-4 4"/>
                                </svg>
                            }.into_any()
                        }}
                    </button>
                    <div class="alt">
                        <span>
                            {move || t().forgot_password}
                            <a href="/password-reset" on:click=go(Route::PasswordReset)>{move || t().use_code}</a>
                        </span>
                    </div>
                </form>
                <div class="server"><span><i></i>{host}</span><LanguageSwitch/></div>
            </section>
        </main>
    }
}
