//! Sign in (E1-3), as approved in `docs/mockups/login.html` (D32).

use ceiba_ui::Msg;
use ceiba_ui::screens::login::{LoginField, LoginNotice};
use leptos::ev;
use leptos::prelude::*;

use super::{NoticeBox, Spinner, store};
use crate::texts;

#[component]
pub fn LoginScreen() -> impl IntoView {
    let store = store();
    let show_password = RwSignal::new(false);
    let host = store.with(|app| app.host().to_owned());
    let sending = move || store.login(|form| form.is_sending());
    let missing = move || store.login(|form| form.missing());
    let notice = move || {
        store.login(|form| form.notice()).map(|notice| {
            let dot = match notice {
                LoginNotice::SessionEnded => "dot ro",
                _ => "dot signal",
            };
            view! { <NoticeBox notice=texts::login_notice(notice) dot=dot/> }
        })
    };
    let submit = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        store.send(Msg::LogInPressed);
    };
    view! {
        <main class="login">
            <section class="visual">
                <img class="grille" src="/ceiba.svg" alt="Ilustración de una ceiba hecha de puntos"/>
                <div class="brand light"><span class="mark"><i></i></span>"Ceiba Work"</div>
                <div class="caption">
                    <p class="headline">"Menos menús. Más trabajo hecho."</p>
                    <p>"El gestor de proyectos de tu equipo, en tu propio servidor."</p>
                </div>
            </section>
            <section class="side">
                <div class="top">
                    <span>"¿Primera vez aquí?"</span>
                    // E1-2: the registration screen comes with its own mockup.
                    <a href="/register">"Registrarme con el código del equipo"</a>
                </div>
                <form on:submit=submit novalidate>
                    <h1>"Iniciar sesión"</h1>
                    <p class="sub">"Entra en " {host.clone()} " con tu nombre de usuario."</p>
                    <div class="field">
                        <label class="label" for="username">"Nombre de usuario"</label>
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
                                placeholder="por ejemplo, lucia.m"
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
                                <p class="err"><i class="dot sm signal"></i>"Escribe tu nombre de usuario."</p>
                            })}
                        </div>
                    </div>
                    <div class="field">
                        <label class="label" for="password">"Contraseña"</label>
                        <div class="input" class:invalid=move || missing() == Some(LoginField::Password)>
                            <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                                <rect x="4" y="9" width="12" height="8" rx="1.5"/>
                                <path d="M7 9V6.5a3 3 0 0 1 6 0V9"/>
                            </svg>
                            <input
                                id="password"
                                type=move || if show_password.get() { "text" } else { "password" }
                                autocomplete="current-password"
                                placeholder="Tu contraseña"
                                aria-invalid=move || (missing() == Some(LoginField::Password)).to_string()
                                aria-describedby="password-msg"
                                readonly=sending
                                prop:value=move || store.login(|form| form.password().to_owned())
                                on:input=move |ev| store.send(Msg::PasswordChanged(event_target_value(&ev)))
                            />
                            <button
                                type="button"
                                class="eye"
                                aria-label=move || if show_password.get() { "Ocultar contraseña" } else { "Mostrar contraseña" }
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
                                <p class="err"><i class="dot sm signal"></i>"Escribe tu contraseña."</p>
                            })}
                        </div>
                    </div>
                    <p class="hint"><i></i>"La sesión dura 30 días en este dispositivo."</p>
                    {notice}
                    <button class="btn go wide" type="submit" aria-disabled=move || sending().to_string()>
                        {move || if sending() {
                            view! { <Spinner/> "Entrando…" }.into_any()
                        } else {
                            view! {
                                "Entrar"
                                <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                                    <path d="M2 8h11M9 4l4 4-4 4"/>
                                </svg>
                            }.into_any()
                        }}
                    </button>
                    <div class="alt">
                        <span>
                            "¿Olvidaste tu contraseña? Pide a un admin un código de un solo uso. "
                            // E1-6: the screen to use the code comes with its own mockup.
                            <a href="/password-reset">"Usar un código"</a>
                        </span>
                    </div>
                </form>
                <div class="server"><span><i></i>{host}</span></div>
            </section>
        </main>
    }
}
