//! What arrives by email, in «Mi cuenta» (E15-3, D75).

use ceiba_ui::gateway::EmailSettings;
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::email::EmailNotice;
use ceiba_ui::{Language, Msg};
use leptos::prelude::*;

use super::{FailureNotice, NoticeBox, store};

/// Nothing at all without the plugin.
#[component]
pub fn Emails() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().emails;
    let shown = Memo::new(move |_| store.account(|page| page.emails().is_shown()));
    let failed = Memo::new(move |_| {
        store.account(|page| matches!(page.emails().settings(), Loadable::Failed))
    });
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
            view! { <Choices/> }.into_any()
        }
    };
    move || {
        shown.get().then(|| {
            view! {
                <section class="section" aria-labelledby="emails-title">
                    <div class="section-head">
                        <div><h2 id="emails-title">{move || t().title}</h2><p>{move || t().help}</p></div>
                    </div>
                    {content}
                </section>
            }
        })
    }
}

#[component]
fn Choices() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().emails;
    let of = move |read: fn(&EmailSettings) -> bool| {
        store.account(|page| page.emails().settings().loaded().is_some_and(read))
    };
    let address = Memo::new(move |_| {
        store.account(|page| page.emails().settings().loaded()?.address.clone())
    });
    let saving = move || store.account(|page| page.emails().is_saving());
    let notice = Memo::new(move |_| store.account(|page| page.emails().notice()));
    // Only what stands in the way now: without an address, whether the
    // server can send matters little.
    let missing = Memo::new(
        move |_| match (address.get(), of(|settings| settings.can_send)) {
            (None, _) => Some(false),
            (Some(_), false) => Some(true),
            (Some(_), true) => None,
        },
    );
    let language = move |language: Language, name: &'static str| {
        view! {
            <label class="choice">
                <input type="radio" name="email-language"
                    prop:checked=move || store.account(|page| {
                        page.emails().settings().loaded().map(|settings| settings.language)
                    }) == Some(language)
                    on:change=move |_| store.send(Msg::EmailLanguageChosen(language))/>
                <span><b lang=language.tag()>{name}</b></span>
            </label>
        }
    };
    view! {
        <div class="status" role="status">
            {move || match notice.get() {
                Some(EmailNotice::Failed(failure)) => {
                    view! { <FailureNotice failure=failure/> }.into_any()
                }
                _ => ().into_any(),
            }}
        </div>
        {move || missing.get().map(|server| view! {
            <NoticeBox notice=move || if server { t().cannot_send } else { t().no_address } dot="dot ro"/>
        })}
        <div class="formcard emails">
            <div class="field">
                <label class="plugin">
                    <input type="checkbox" name="emails-wanted"
                        prop:checked=move || of(|settings| settings.wanted)
                            on:change=move |ev| store.send(Msg::EmailsWanted(event_target_checked(&ev)))/>
                    <span>
                        <b>{move || {
                            let (before, after) = t().wanted;
                            format!("{before}{}{after}", address.get().unwrap_or_else(|| "—".to_owned()))
                        }}</b>
                        <span class="what">{move || t().wanted_detail}</span>
                    </span>
                </label>
            </div>
            {move || of(|settings| settings.wanted).then(|| view! {
                <fieldset class="field">
                    <legend class="label">{move || t().language}</legend>
                    <div class="choices pair">
                        {language(Language::Spanish, "Español")}
                        {language(Language::English, "English")}
                    </div>
                </fieldset>
            })}
            <p class="help" role="status">
                {move || if saving() {
                    t().saving
                } else if notice.get() == Some(EmailNotice::Saved) {
                    t().saved
                } else {
                    ""
                }}
            </p>
        </div>
    }
}
