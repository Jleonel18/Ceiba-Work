//! The section «Proyectos» of «Organización» (E3-4, D104): every project of
//! the organization, and how to become an admin of any of them.

use ceiba_ui::gateway::{AccountId, OrganizationProject, ProjectRole};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::administration::{AdministrationNotice, NamedProject};
use ceiba_ui::screens::organization::OrganizationDialog;
use ceiba_ui::{Msg, Screen};
use leptos::ev;
use leptos::prelude::*;

use super::dialogs::{CloseButton, Modal};
use super::organization::ConfirmFoot;
use super::{FailureNotice, NoticeBox, TextNotice, focus, store};
use crate::address;
use crate::texts::AdministrationTexts;

fn texts() -> &'static AdministrationTexts {
    &store().texts().administration
}

/// Nothing for those who do not administer the organization.
#[component]
pub fn OrganizationProjects() -> impl IntoView {
    let store = store();
    let shown =
        Memo::new(move |_| store.organization(|page| page.projects().is_some().then_some(())));
    move || shown.get().map(|()| view! { <Section/> })
}

#[component]
fn Section() -> impl IntoView {
    let store = store();
    // Built again only when they change, so its buttons keep the focus.
    let projects = Memo::new(move |_| {
        store.organization(|page| page.projects().map(|section| section.projects().clone()))
    });
    let notice = Memo::new(move |_| {
        store.organization(|page| {
            page.projects()
                .and_then(|section| section.notice().cloned())
        })
    });
    // «Administrar» gives way to «Abrir»: the focus follows it.
    Effect::new(move |_| {
        projects.track();
        let Some(AdministrationNotice::Administers(project)) = notice.get_untracked() else {
            return;
        };
        request_animation_frame(move || {
            let lost = document()
                .active_element()
                .is_none_or(|element| element.tag_name().eq_ignore_ascii_case("body"));
            if lost {
                focus(&format!("a[data-project=\"{}\"]", project.id.0));
            }
        });
    });
    view! {
        <section class="org-projects" aria-labelledby="org-projects-title">
            <div class="section-head">
                <div>
                    <h2 id="org-projects-title">{move || texts().title}</h2>
                    <p>{move || texts().lead}</p>
                </div>
            </div>
            <div class="status" role="status">
                {move || notice.get().map(|notice| view! { <Said notice=notice/> })}
            </div>
            {move || match projects.get() {
                None | Some(Loadable::Loading) => {
                    view! { <div class="tray loading" aria-busy="true">"…"</div> }.into_any()
                }
                Some(Loadable::Failed) => view! {
                    <div class="failed">
                        <NoticeBox notice=move || texts().load_failed dot="dot signal"/>
                        <button class="btn second" type="button"
                            on:click=move |_| store.send(Msg::RetryOrganizationProjectsPressed)>
                            {move || store.texts().retry}
                        </button>
                    </div>
                }
                .into_any(),
                Some(Loadable::Loaded(projects)) if projects.is_empty() => {
                    view! { <div class="tray loading">{move || texts().none}</div> }.into_any()
                }
                Some(Loadable::Loaded(projects)) => view! { <Table projects=projects/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Table(projects: Vec<OrganizationProject>) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    view! {
        <table class="table">
            <thead><tr class="label">
                <th scope="col">{move || t().key}</th>
                <th scope="col">{move || t().name}</th>
                <th scope="col" class="org-count wide-only">{move || texts().members}</th>
                <th scope="col" class="org-admins wide-only">{move || texts().admins}</th>
                <th scope="col" class="act"><span class="sr-only">{move || t().actions}</span></th>
            </tr></thead>
            <tbody>
                {projects.into_iter().map(|project| view! { <Row project=project/> }).collect_view()}
            </tbody>
        </table>
    }
}

/// The names of the admins, taken from the people of the page.
fn names(admins: &[AccountId]) -> String {
    store().organization(|page| {
        let people = page.members().loaded().map(Vec::as_slice);
        let mut names: Vec<&str> = admins
            .iter()
            .filter_map(|admin| {
                people?
                    .iter()
                    .find(|member| member.account_id == *admin)
                    .map(|member| member.username.as_str())
            })
            .collect();
        names.sort_unstable();
        // The people are still on their way, or could not be loaded.
        if names.len() < admins.len() {
            names.push("…");
        }
        names.join(", ")
    })
}

#[component]
fn Row(project: OrganizationProject) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let OrganizationProject {
        id,
        key,
        name,
        members,
        admins,
        role,
    } = project;
    let admins = StoredValue::new(admins);
    let who = move || {
        admins.with_value(|admins| {
            if admins.is_empty() {
                view! { <i class="dot signal"></i>{texts().no_admin} }.into_any()
            } else {
                names(admins).into_any()
            }
        })
    };
    let action = if role == Some(ProjectRole::Admin) {
        let name = name.clone();
        let label = move || format!("{}{name}", t().open_named);
        let href = format!("/projects/{}", id.0);
        let mark = id.0.clone();
        view! {
            <a class="open" href=href aria-label=label data-project=mark
                on:click=move |ev: ev::MouseEvent| {
                    if address::plain_click(&ev) {
                        ev.prevent_default();
                        store.send(Msg::OpenPressed(id.clone()));
                    }
                }>{move || t().open}</a>
        }
        .into_any()
    } else {
        let name = name.clone();
        let label = move || format!("{} {name}", texts().administer);
        view! {
            <button class="link-act" type="button" aria-label=label
                on:click=move |_| store.send(Msg::AdministerProjectPressed(id.clone()))>
                {move || texts().administer}
            </button>
        }
        .into_any()
    };
    view! {
        <tr>
            <th scope="row" class="key">{key}</th>
            <td class="name">{name}<span class="narrow-role">{who}</span></td>
            <td class="org-count wide-only">{members}</td>
            <td class="org-admins wide-only">{who}</td>
            <td class="act">{action}</td>
        </tr>
    }
}

#[component]
fn Said(notice: AdministrationNotice) -> impl IntoView {
    let store = store();
    match notice {
        AdministrationNotice::Administers(NamedProject { name, .. }) => {
            let title = move || {
                let (before, after) = texts().administers;
                format!("{before}{name}{after}")
            };
            view! { <TextNotice title=title detail=move || texts().administers_detail.to_owned() dot="dot member"/> }
                .into_any()
        }
        AdministrationNotice::NotFound(NamedProject { name, .. }) => {
            let title = move || {
                let (before, after) = texts().not_found;
                format!("{before}{name}{after}")
            };
            view! { <TextNotice title=title detail=move || texts().not_found_detail.to_owned() dot="dot signal"/> }
                .into_any()
        }
        AdministrationNotice::ChangedMeanwhile => {
            view! { <NoticeBox notice=move || store.texts().changed_meanwhile dot="dot signal"/> }
                .into_any()
        }
        AdministrationNotice::Failed(failure) => {
            view! { <FailureNotice failure=failure/> }.into_any()
        }
    }
}

/// Becoming an admin is confirmed: the members of the project will see it.
#[component]
pub fn AdministerDialog(name: String) -> impl IntoView {
    let store = store();
    let title = move || format!("{}{name}", texts().dialog_title);
    let sending = move || {
        store.with(|app| match app.screen() {
            Screen::Organization(page) => page.dialog().is_some_and(OrganizationDialog::is_sending),
            _ => false,
        })
    };
    let confirm = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        store.send(Msg::DialogConfirmed);
    };
    view! {
        <Modal title_id="org-title" help_id="org-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div><h2 id="org-title">{title}</h2></div>
                    <CloseButton/>
                </div>
                <div class="dlg-body"><p class="lead" id="org-help">{move || texts().dialog_lead}</p></div>
                <ConfirmFoot label=move || texts().administer sending=sending/>
            </form>
        </Modal>
    }
}
