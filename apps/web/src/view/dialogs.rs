//! The dialogs of «Mis proyectos», as approved in
//! `docs/mockups/unirse-con-codigo.html` (E3-5) and
//! `docs/mockups/crear-proyecto.html` (E2-1) (D32).

use ceiba_ui::Msg;
use ceiba_ui::gateway::ProjectTemplate;
use ceiba_ui::screens::create::{CreateNotice, KeyError, NAME_MAX_LENGTH, NameError};
use ceiba_ui::screens::found_organization::FoundOrganizationNotice;
use ceiba_ui::screens::join::JoinNotice;
use ceiba_ui::screens::join_organization::JoinOrganizationNotice;
use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::{FailureNotice, NoticeBox, PlusIcon, Spinner, store};

/// The templates offered, in order (E2-7).
const TEMPLATES: [ProjectTemplate; 3] = [
    ProjectTemplate::Scrum,
    ProjectTemplate::Kanban,
    ProjectTemplate::BugTracking,
];

/// The mark of the element that opened the dialog.
const OPENER: &str = "data-dialog-opener";

/// A modal `<dialog>`: opened with `showModal()`, so the page behind is
/// inert and Escape closes it; the focus goes back to what opened it.
#[component]
pub fn Modal(
    title_id: &'static str,
    help_id: &'static str,
    /// A class for the dialog, such as the side panel of an issue (E4-2).
    #[prop(optional)]
    class: Option<&'static str>,
    /// What closing it sends; `Msg::DialogClosed` by default.
    #[prop(optional)]
    close: Option<Msg>,
    children: Children,
) -> impl IntoView {
    let store = store();
    let closed = close.clone();
    let dialog = NodeRef::<html::Dialog>::new();
    // The element that opened the dialog gets a mark, so the cleanup can
    // find it again: browser objects cannot be kept across it.
    if let Some(opener) = document().active_element() {
        let _ = opener.set_attribute(OPENER, "");
    }
    Effect::new(move |_| {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
        }
    });
    on_cleanup(|| {
        // Close it first: while a modal dialog is open the page behind is
        // inert and nothing there can take the focus.
        if let Some(open) = document().query_selector("dialog[open]").ok().flatten()
            && let Ok(open) = open.dyn_into::<web_sys::HtmlDialogElement>()
        {
            open.close();
        }
        let opener = document()
            .query_selector(&format!("[{OPENER}]"))
            .ok()
            .flatten();
        if let Some(opener) = opener {
            let _ = opener.remove_attribute(OPENER);
            if let Ok(opener) = opener.dyn_into::<web_sys::HtmlElement>() {
                let _ = opener.focus();
            }
        }
    });
    view! {
        <dialog
            node_ref=dialog
            class=class
            aria-labelledby=title_id
            aria-describedby=help_id
            on:cancel=move |ev: ev::Event| {
                // Escape: the state decides, so a request on its way keeps
                // its dialog.
                ev.prevent_default();
                store.send(closed.clone().unwrap_or(Msg::DialogClosed));
            }
        >
            {children()}
        </dialog>
    }
}

#[component]
pub fn CloseButton(#[prop(optional)] close: Option<Msg>) -> impl IntoView {
    let store = store();
    let closed = close.clone();
    view! {
        <button class="x" type="button" aria-label=move || store.texts().close on:click=move |_| store.send(closed.clone().unwrap_or(Msg::DialogClosed))>
            <svg width="14" height="14" viewBox="0 0 14 14" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                <path d="m2 2 10 10M12 2 2 12"/>
            </svg>
        </button>
    }
}

/// Found one's own organization (E18-1).
#[component]
pub fn FoundOrganizationDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let sending = move || store.found_organization(|dialog| dialog.is_sending());
    let name_error = move || store.found_organization(|dialog| dialog.name_error());
    let notice = move || {
        store
            .found_organization(|dialog| dialog.notice())
            .map(|notice| {
                if let FoundOrganizationNotice::Failed(failure) = notice {
                    return view! { <FailureNotice failure=failure/> }.into_any();
                }
                view! {
                    <NoticeBox notice=move || t().found_organization_notice(notice) dot="dot signal"/>
                }
                .into_any()
            })
    };
    view! {
        <Modal title_id="found-org-title" help_id="found-org-help" close=Msg::FoundOrganizationClosed>
            <form class="join" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::FoundOrganizationSubmitted);
            }>
                <div class="dlg-head">
                    <div>
                        <h2 id="found-org-title">{move || t().found_organization.title}</h2>
                        <p id="found-org-help">{move || t().found_organization.help}</p>
                    </div>
                    <CloseButton close=Msg::FoundOrganizationClosed/>
                </div>
                <div class="dlg-body">
                    <div class="field">
                        <label class="label" for="org-name">{move || t().organization_name}</label>
                        <input
                            id="org-name"
                            class="input"
                            autocomplete="organization"
                            autocapitalize="words"
                            placeholder=move || t().organization_placeholder
                            autofocus
                            aria-invalid=move || name_error().is_some().to_string()
                            aria-describedby="org-name-msg found-org-warns"
                            readonly=sending
                            prop:value=move || store.found_organization(|dialog| dialog.name().to_owned())
                            on:input=move |ev| store.send(Msg::FoundOrganizationNameChanged(event_target_value(&ev)))
                        />
                        <div id="org-name-msg">
                            {move || name_error().map(|error| {
                                let message = match error {
                                    NameError::Missing => t().organization_missing,
                                    NameError::TooLong => t().organization_name_too_long,
                                };
                                view! { <p class="err"><i class="dot sm signal"></i>{message}</p> }
                            })}
                        </div>
                    </div>
                    <ul id="found-org-warns" class="consequences">
                        <li>{move || t().found_organization.no_reset}</li>
                        <li>{move || t().found_organization.no_deactivation}</li>
                        <li>{move || t().found_organization.no_deletion}</li>
                    </ul>
                    {notice}
                </div>
                <div class="dlg-foot">
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::FoundOrganizationClosed)>{move || t().cancel}</button>
                    <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                        {move || if sending() {
                            view! { <Spinner/> {t().creating} }.into_any()
                        } else {
                            t().found_organization.create.into_any()
                        }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

/// Join another organization with its team code (E18-2).
#[component]
pub fn JoinOrganizationDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let sending = move || store.join_organization(|dialog| dialog.is_sending());
    let missing = move || store.join_organization(|dialog| dialog.is_missing());
    let second = move || store.with(|app| app.joins_a_second_organization());
    let invalid = move || {
        missing()
            || matches!(
                store.join_organization(|dialog| dialog.notice()),
                Some(JoinOrganizationNotice::WrongCode | JoinOrganizationNotice::Expelled)
            )
    };
    let notice = move || {
        store
            .join_organization(|dialog| dialog.notice())
            .map(|notice| {
                if let JoinOrganizationNotice::Failed(failure) = notice {
                    return view! { <FailureNotice failure=failure/> }.into_any();
                }
                let dot = match notice {
                    JoinOrganizationNotice::AlreadyMember => "dot member",
                    _ => "dot signal",
                };
                view! {
                    <NoticeBox notice=move || t().join_organization_notice(notice) dot=dot/>
                }
                .into_any()
            })
    };
    view! {
        <Modal title_id="join-org-title" help_id="join-org-help" close=Msg::JoinOrganizationClosed>
            <form class="join" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::JoinOrganizationSubmitted);
            }>
                <div class="dlg-head">
                    <div>
                        <h2 id="join-org-title">{move || t().join_organization.title}</h2>
                        <p id="join-org-help">{move || t().join_organization.help}</p>
                    </div>
                    <CloseButton close=Msg::JoinOrganizationClosed/>
                </div>
                <div class="dlg-body">
                    <div class="field">
                        <label class="label" for="org-code">{move || t().join_organization.code}</label>
                        <input
                            id="org-code"
                            class="input code"
                            autocomplete="off"
                            autocapitalize="characters"
                            spellcheck="false"
                            placeholder="XXXX-XXXX-XXXX"
                            autofocus
                            aria-invalid=move || invalid().to_string()
                            aria-describedby="org-code-msg join-org-warns"
                            readonly=sending
                            prop:value=move || store.join_organization(|dialog| dialog.code().to_owned())
                            on:input=move |ev| store.send(Msg::JoinOrganizationCodeChanged(event_target_value(&ev)))
                        />
                        <div id="org-code-msg">
                            {move || if missing() {
                                view! { <p class="err"><i class="dot sm signal"></i>{t().team_code_missing}</p> }.into_any()
                            } else {
                                view! { <p class="help">{t().code_help}</p> }.into_any()
                            }}
                        </div>
                    </div>
                    <ul id="join-org-warns" class="consequences">
                        <li>{move || t().join_organization.who_sees}</li>
                        {move || second().then(|| view! { <li>{t().join_organization.no_reset}</li> })}
                    </ul>
                    {notice}
                </div>
                <div class="dlg-foot">
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::JoinOrganizationClosed)>{move || t().cancel}</button>
                    <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                        {move || if sending() {
                            view! { <Spinner/> {t().joining} }.into_any()
                        } else {
                            t().join.into_any()
                        }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

/// Join a project with its code (E3-5).
#[component]
pub fn JoinDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let sending = move || store.join(|dialog| dialog.is_sending());
    let missing = move || store.join(|dialog| dialog.is_missing());
    let invalid = move || {
        missing()
            || matches!(
                store.join(|dialog| dialog.notice()),
                Some(JoinNotice::WrongCode | JoinNotice::Removed)
            )
    };
    let notice = move || {
        store.join(|dialog| dialog.notice()).map(|notice| {
            if let JoinNotice::Failed(failure) = notice {
                return view! { <FailureNotice failure=failure/> }.into_any();
            }
            let dot = match notice {
                JoinNotice::AlreadyMember => "dot member",
                _ => "dot signal",
            };
            view! { <NoticeBox notice=move || t().join_notice(notice) dot=dot/> }.into_any()
        })
    };
    view! {
        <Modal title_id="join-title" help_id="join-help">
            <form class="join" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::JoinSubmitted);
            }>
                <div class="dlg-head">
                    <div>
                        <h2 id="join-title">{move || t().join_title}</h2>
                        <p id="join-help">{move || t().join_help}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <div class="field">
                        <label class="label" for="code">{move || t().project_code}</label>
                        <input
                            id="code"
                            class="input code"
                            autocomplete="off"
                            autocapitalize="characters"
                            spellcheck="false"
                            placeholder="XXXX-XXXX-XXXX"
                            autofocus
                            aria-invalid=move || invalid().to_string()
                            aria-describedby="code-msg"
                            readonly=sending
                            prop:value=move || store.join(|dialog| dialog.code().to_owned())
                            on:input=move |ev| store.send(Msg::JoinCodeChanged(event_target_value(&ev)))
                        />
                        <div id="code-msg">
                            {move || if missing() {
                                view! { <p class="err"><i class="dot sm signal"></i>{t().code_missing}</p> }.into_any()
                            } else {
                                view! { <p class="help">{t().code_help}</p> }.into_any()
                            }}
                        </div>
                    </div>
                    {notice}
                </div>
                <div class="dlg-foot">
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::DialogClosed)>{move || t().cancel}</button>
                    <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                        {move || if sending() {
                            view! { <Spinner/> {t().joining} }.into_any()
                        } else {
                            t().join.into_any()
                        }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

/// Create a project (E2-1).
#[component]
pub fn CreateProjectDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let organization = move || {
        store
            .with(|app| {
                app.session()
                    .map(|session| session.organization.name.clone())
            })
            .unwrap_or_default()
    };
    let sending = move || store.create(|dialog| dialog.is_sending());
    let name_error = move || store.create(|dialog| dialog.name_error());
    let key_error = move || store.create(|dialog| dialog.key_error().cloned());
    let over = move || store.create(|dialog| dialog.name_over_limit());
    let count = move || {
        format!(
            "{} / {NAME_MAX_LENGTH}",
            store.create(|dialog| dialog.name_length())
        )
    };
    let template = move || store.create(|dialog| Some(dialog.template()));
    view! {
        <Modal title_id="create-title" help_id="create-help">
            <form class="create" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::CreateSubmitted);
            }>
                <div class="dlg-head">
                    <div>
                        <h2 id="create-title">{move || t().create_project}</h2>
                        <p id="create-help">
                            {move || t().created_in.0} {organization} {move || t().created_in.1}
                            <i class="dot sm admin inline"></i>{move || t().created_in.2}
                        </p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <div class="field">
                        <div class="top">
                            <label class="label" for="name">{move || t().name}</label>
                            <span class="count" class:over=over aria-live="polite">{count}</span>
                        </div>
                        <input
                            id="name"
                            class="input"
                            autocomplete="off"
                            autofocus
                            aria-invalid=move || name_error().is_some().to_string()
                            aria-describedby="name-msg"
                            readonly=sending
                            prop:value=move || store.create(|dialog| dialog.name().to_owned())
                            on:input=move |ev| store.send(Msg::CreateNameChanged(event_target_value(&ev)))
                        />
                        <div id="name-msg">
                            {move || name_error().map(|error: NameError| view! {
                                <p class="err"><i class="dot sm signal"></i>{t().name_error(error)}</p>
                            })}
                        </div>
                    </div>
                    <div class="field">
                        <label class="label" for="key">{move || t().key}</label>
                        <input
                            id="key"
                            class="input keyin"
                            autocomplete="off"
                            autocapitalize="characters"
                            spellcheck="false"
                            aria-invalid=move || key_error().is_some().to_string()
                            aria-describedby="key-msg"
                            readonly=sending
                            prop:value=move || store.create(|dialog| dialog.key().to_owned())
                            on:input=move |ev| store.send(Msg::CreateKeyChanged(event_target_value(&ev)))
                        />
                        <div id="key-msg">
                            {move || match key_error() {
                                Some(error) => {
                                    let error: KeyError = error;
                                    view! {
                                        <p class="err"><i class="dot sm signal"></i>{t().key_error(&error, &organization())}</p>
                                    }.into_any()
                                }
                                None => view! {
                                    <p class="help">
                                        {t().key_help.0} {organization} {t().key_help.1}
                                    </p>
                                }.into_any(),
                            }}
                        </div>
                    </div>
                    <fieldset class="field" disabled=sending>
                        <legend class="label">{move || t().template}</legend>
                        <div class="choices">
                            {TEMPLATES
                                .into_iter()
                                .map(|option| view! {
                                    <label class="choice">
                                        <input
                                            type="radio"
                                            name="template"
                                            prop:checked=move || template() == Some(option)
                                            on:change=move |_| store.send(Msg::CreateTemplateChosen(option))
                                        />
                                        <span>
                                            <b>{move || t().template_name(option)}</b>
                                            {move || t().template_help(option)}
                                        </span>
                                    </label>
                                })
                                .collect_view()}
                        </div>
                    </fieldset>
                    {move || store.create(|dialog| dialog.notice()).map(|notice| match notice {
                        CreateNotice::Failed(failure) => view! { <FailureNotice failure=failure/> },
                    })}
                </div>
                <div class="dlg-foot">
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::DialogClosed)>{move || t().cancel}</button>
                    <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                        {move || if sending() {
                            view! { <Spinner/> {t().creating} }.into_any()
                        } else {
                            view! { <PlusIcon/> {t().create_project} }.into_any()
                        }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}
