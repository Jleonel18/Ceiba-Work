//! The page of one project: its header and tabs (D39). «Tablero» is its
//! board (E5-1, `docs/mockups/proyecto-flujo.html`, in `board.rs`); «Backlog»
//! its sprints and backlog in order (E6-4, D57, in `backlog.rs`); «Sprints»
//! its planned iterations (E6-1); «Versiones», what it delivers (E7-1, in
//! `versions.rs`); and «Miembros», its members (E3-1, E3-2),
//! with its code for the admin (E3-5), as approved in
//! `docs/mockups/proyecto-miembros.html` (D36).

use ceiba_ui::gateway::{AccountId, ProjectRole, ProjectRules};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::organization::CopyTarget;
use ceiba_ui::screens::project::{
    DescriptionError, DetailsNotice, ProjectDialog, ProjectForm, ProjectMember, ProjectNotice,
    ProjectRule, ProjectTab, ProjectView,
};
use ceiba_ui::{Msg, Route, Screen};
use leptos::ev;
use leptos::prelude::*;

use super::activity::ActivityTab;
use super::ai::AiTab;
use super::backlog::BacklogTab;
use super::board::BoardTab;
use super::dialogs::{CloseButton, Modal};
use super::github::GitHubTab;
use super::list::ListTabView;
use super::organization::{CodeBox, ConfirmFoot};
use super::project_plugins::ProjectPluginsTab;
use super::reports::ReportsTab;
use super::sprints::SprintsTab;
use super::timeline::TimelineTab;
use super::versions::VersionsTab;
use super::{FailureNotice, NoticeBox, PlusIcon, TextNotice, TopBar, store};
use crate::{address, texts};

const ROLES: [ProjectRole; 3] = [
    ProjectRole::Admin,
    ProjectRole::Member,
    ProjectRole::ReadOnly,
];

fn role_value(role: ProjectRole) -> &'static str {
    match role {
        ProjectRole::Admin => "admin",
        ProjectRole::Member => "member",
        ProjectRole::ReadOnly => "read_only",
    }
}

fn role_of_value(value: &str) -> Option<ProjectRole> {
    ROLES.into_iter().find(|role| role_value(*role) == value)
}

#[component]
pub fn ProjectScreen() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Loading,
        Loaded,
        NotFound,
        Failed,
    }
    let state = Memo::new(move |_| {
        store.with(|app| match app.screen() {
            Screen::Project(ProjectView::Loaded(_)) => State::Loaded,
            Screen::Project(ProjectView::NotFound) => State::NotFound,
            Screen::Project(ProjectView::Failed(_)) => State::Failed,
            _ => State::Loading,
        })
    });
    let back = view! {
        <a class="back" href="/projects" on:click=move |ev: ev::MouseEvent| {
            if address::plain_click(&ev) {
                ev.prevent_default();
                store.send(Msg::Navigate(Route::Projects));
            }
        }>{move || t().back_to_projects}</a>
    };
    view! {
        <TopBar/>
        {move || match state.get() {
            State::Loaded => view! { <Loaded/> }.into_any(),
            State::NotFound => view! {
                <main class="project">
                    {back.clone()}
                    <NoticeBox notice=move || t().project_not_found dot="dot ro"/>
                </main>
            }
            .into_any(),
            State::Failed => view! {
                <main class="project">
                    {back.clone()}
                    <div class="failed">
                        <NoticeBox notice=move || t().unexpected dot="dot signal"/>
                        <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                            {move || t().retry}
                        </button>
                    </div>
                </main>
            }
            .into_any(),
            State::Loading => view! {
                <main class="project">
                    {back.clone()}
                    <p class="loading" aria-busy="true">{move || t().opening_project}</p>
                </main>
            }
            .into_any(),
        }}
    }
}

#[component]
fn Loaded() -> impl IntoView {
    let store = store();
    let tab = Memo::new(move |_| store.project(|page| Some(page.tab())));
    move || match tab.get() {
        Some(ProjectTab::Members) => view! { <MembersTab/> }.into_any(),
        Some(ProjectTab::Backlog) => view! {
            <main class="board-page">
                <ProjectHead/>
                <BacklogTab/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::List) => view! {
            <main class="board-page">
                <ProjectHead/>
                <ListTabView/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::Timeline) => view! {
            <main class="board-page">
                <ProjectHead/>
                <TimelineTab/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::Reports) => view! {
            <main class="board-page">
                <ProjectHead/>
                <ReportsTab/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::Activity) => view! {
            <main class="board-page">
                <ProjectHead/>
                <ActivityTab/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::GitHub) => view! {
            <main class="board-page">
                <ProjectHead/>
                <GitHubTab/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::Plugins) => view! {
            <main class="board-page">
                <ProjectHead/>
                <ProjectPluginsTab/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::Ai) => view! {
            <main class="board-page">
                <ProjectHead/>
                <AiTab/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::Sprints) => view! {
            <main class="board-page">
                <ProjectHead/>
                <SprintsTab/>
            </main>
        }
        .into_any(),
        Some(ProjectTab::Versions) => view! {
            <main class="board-page">
                <ProjectHead/>
                <VersionsTab/>
            </main>
        }
        .into_any(),
        _ => view! {
            <main class="board-page">
                <ProjectHead/>
                <BoardTab/>
            </main>
        }
        .into_any(),
    }
}

/// The header of a project and its tabs, links to their own addresses
/// (`/projects/{id}` and `/projects/{id}/members`, D39).
#[component]
fn ProjectHead() -> impl IntoView {
    let store = store();
    // Read as it changes: the mode may arrive after the screen (D63).
    let local = move || store.with(|app| app.is_local());
    let t = move || store.texts();
    let project = move || store.project(|page| Some(page.project().clone()));
    let name = move || project().map(|project| project.name).unwrap_or_default();
    let key = move || project().map(|project| project.key).unwrap_or_default();
    let my_role = move || {
        project()
            .map(|project| project.role)
            .unwrap_or(ProjectRole::ReadOnly)
    };
    let template = move || {
        project()
            .and_then(|project| project.template)
            .map(|template| t().template_name(template))
    };
    let tab = move || store.project(|page| Some(page.tab()));
    let github = Memo::new(move |_| store.project(|page| page.shows_github()));
    let ai = Memo::new(move |_| store.project(|page| page.shows_ai()));
    let plugins = Memo::new(move |_| store.project(|page| page.shows_plugins()));
    let sprints = Memo::new(move |_| store.project(|page| page.shows_sprints()));
    let link = move |which: ProjectTab| {
        let id = project()
            .map(|project| project.id)
            .unwrap_or(ceiba_ui::gateway::ProjectId(String::new()));
        match which {
            ProjectTab::Board => Route::Project(id),
            ProjectTab::Backlog => Route::ProjectBacklog(id),
            ProjectTab::List => Route::ProjectListView(id),
            ProjectTab::Timeline => Route::ProjectTimeline(id),
            ProjectTab::Sprints => Route::ProjectSprints(id),
            ProjectTab::Versions => Route::ProjectVersions(id),
            ProjectTab::Members => Route::ProjectMembers(id),
            ProjectTab::Activity => Route::ProjectActivity(id),
            ProjectTab::Reports => Route::ProjectReports(id),
            ProjectTab::GitHub => Route::ProjectGitHub(id),
            ProjectTab::Ai => Route::ProjectAi(id),
            ProjectTab::Plugins => Route::ProjectPlugins(id),
        }
    };
    let tab_link = move |which: ProjectTab, label: fn(&texts::Texts) -> &'static str| {
        view! {
            <a href=move || address::path(&link(which))
                aria-current=move || (tab() == Some(which)).then_some("page")
                on:click=move |ev: ev::MouseEvent| {
                    if address::plain_click(&ev) {
                        ev.prevent_default();
                        store.send(Msg::Navigate(link(which)));
                    }
                }>{move || label(t())}</a>
        }
    };
    view! {
        <div class="proj-head">
            <a class="back" href="/projects" on:click=move |ev: ev::MouseEvent| {
                if address::plain_click(&ev) {
                    ev.prevent_default();
                    store.send(Msg::Navigate(Route::Projects));
                }
            }>{move || t().back_to_projects}</a>
            <h1>{name}</h1>
            <p class="meta">
                <span class="key">{key}</span>
                {move || template().map(|template| view! { <span>{template}</span> })}
                <span><i class=move || texts::role_dot(my_role())></i>{move || t().role(my_role())}</span>
            </p>
            {move || project().and_then(|project| project.description).map(|text| view! { <p class="about">{text}</p> })}
            {move || store.project(|page| page.manages()).then(|| view! {
                <p class="proj-acts">
                    <button class="link-act" type="button" on:click=move |_| store.send(Msg::EditProjectPressed)>{t().edit_project}</button>
                    <button class="link-act" type="button" on:click=move |_| store.send(Msg::ProjectRulesPressed)>{t().project_rules}</button>
                    <button class="link-act" type="button" on:click=move |_| store.send(Msg::DeleteProjectPressed)>{t().delete_project}</button>
                </p>
            })}
            <nav class="ptabs" aria-label=move || t().board.tabs_label>
                {tab_link(ProjectTab::Board, |t| t.board.tab_board)}
                {tab_link(ProjectTab::Backlog, |t| t.backlog.tab)}
                {tab_link(ProjectTab::List, |t| t.list.tab)}
                {move || sprints.get().then(|| tab_link(ProjectTab::Sprints, |t| t.sprints.tab))}
                {tab_link(ProjectTab::Versions, |t| t.versions.tab)}
                {tab_link(ProjectTab::Timeline, |t| t.timeline.tab)}
                {tab_link(ProjectTab::Reports, |t| t.reports.tab)}
                {tab_link(ProjectTab::Activity, |t| t.activity.tab)}
                {move || (!local()).then(|| tab_link(ProjectTab::Members, |t| t.board.tab_members))}
                {move || github.get().then(|| tab_link(ProjectTab::GitHub, |t| t.github.tab))}
                {move || ai.get().then(|| tab_link(ProjectTab::Ai, |t| t.ai.tab))}
                {move || plugins.get().then(|| tab_link(ProjectTab::Plugins, |t| t.plugins.title))}
            </nav>
        </div>
        <Dialog/>
    }
}

#[component]
fn MembersTab() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let manages = move || store.project(|page| page.manages());
    let count = move || {
        store
            .project(|page| page.members().loaded().map(Vec::len))
            .map(|count| {
                let (before, after) = t().members_count;
                format!("{before}{count}{after}")
            })
    };
    let notice = move || {
        store.project(|page| page.notice().cloned()).map(|notice| match notice {
            ProjectNotice::Removed(username) => {
                let title = move || {
                    let (before, after) = t().member_removed;
                    format!("{before}{username}{after}")
                };
                view! { <TextNotice title=title detail=move || t().removed_detail.to_owned() dot="dot ro"/> }.into_any()
            }
            ProjectNotice::LastAdmin => view! { <NoticeBox notice=move || t().last_admin dot="dot signal"/> }.into_any(),
            ProjectNotice::ChangedMeanwhile => view! { <NoticeBox notice=move || t().changed_meanwhile dot="dot signal"/> }.into_any(),
            ProjectNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
        })
    };
    let members = move || {
        match store.project(|page| page.members().clone()) {
        Loadable::Loading => view! { <div class="tray loading" aria-busy="true">"…"</div> }.into_any(),
        Loadable::Failed => view! {
            <div class="failed">
                <NoticeBox notice=move || t().project_members_failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>{move || t().retry}</button>
            </div>
        }
        .into_any(),
        Loadable::Loaded(members) => view! {
            <table class="table stack">
                <thead><tr class="label">
                    <th scope="col" class="first">{move || t().username}</th>
                    <th scope="col" class="role">{move || t().role_in_project}</th>
                    {move || manages().then(|| view! { <th scope="col" class="act"><span class="sr-only">{t().actions}</span></th> })}
                </tr></thead>
                <tbody>
                    {members.into_iter().map(|member| view! { <MemberRow member=member/> }).collect_view()}
                </tbody>
            </table>
        }
        .into_any(),
    }
    };
    view! {
        <div class="page two">
            <aside class="side">
                {move || manages().then(|| view! {
                    <CodeBox
                        title=move || t().project_code
                        code=move || store.project(|page| page.code().map(str::to_owned))
                        help=move || {
                            let (before, after) = t().project_code_help;
                            format!("{before}{}{after}", store.organization_name())
                        }
                        copied=move || store.project(|page| page.copied()) == Some(CopyTarget::ProjectCode)
                        failed=move || store.project(|page| page.code_failed())
                        target=CopyTarget::ProjectCode
                        regenerate=Msg::RegenerateProjectCodePressed
                    />
                })}
                <div class="block">
                    <h2 class="label">{move || t().roles}</h2>
                    <div class="legend plain">
                        <span><i class="dot admin"></i>{move || t().legend_admin_short}</span>
                        <span><i class="dot member"></i>{move || t().legend_member_short}</span>
                        <span><i class="dot ro"></i>{move || t().legend_read_only_short}</span>
                    </div>
                </div>
            </aside>
            <main>
                <ProjectHead/>
                <section class="section">
                    <div class="section-head">
                        <div><h2>{move || t().members}</h2><p>{count}</p></div>
                        {move || manages().then(|| view! {
                            <button class="btn go" type="button" on:click=move |_| store.send(Msg::AddMemberPressed)>
                                <PlusIcon/>{t().add_member}
                            </button>
                        })}
                    </div>
                    <div class="status" role="status">{notice}</div>
                    {members}
                </section>
            </main>
        </div>
    }
}

#[component]
fn MemberRow(member: ProjectMember) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let manages = move || store.project(|page| page.manages());
    // Whose row it is does not change while the row is on screen.
    let mine = store.peek(|app| {
        app.session()
            .is_some_and(|session| session.account_id == member.account_id)
    });
    let account = member.account_id.clone();
    let saving = {
        let account = account.clone();
        move || store.project(|page| page.saving() == Some(&account))
    };
    let role = member.role;
    let username = member.username.clone();
    let cell = move || {
        if manages() {
            let account = account.clone();
            let label = {
                let username = username.clone();
                move || {
                    let (before, after) = t().role_of;
                    format!("{before}{username}{after}")
                }
            };
            view! {
                <span class="rolepick">
                    <i class=texts::role_dot(role)></i>
                    <select class="select" aria-label=label aria-busy={
                        let saving = saving.clone();
                        move || saving().to_string()
                    } disabled=move || store.project(|page| page.is_saving())
                        on:change=move |ev| {
                            if let Some(role) = role_of_value(&event_target_value(&ev)) {
                                store.send(Msg::RoleChosen(account.clone(), role));
                            }
                        }>
                        {ROLES.into_iter().map(|option| view! {
                            <option value=role_value(option) selected=option == role>{move || t().role(option)}</option>
                        }).collect_view()}
                    </select>
                </span>
            }
            .into_any()
        } else {
            view! { <i class=texts::role_dot(role)></i>{move || t().role(role)} }.into_any()
        }
    };
    let remove: AccountId = member.account_id.clone();
    view! {
        <tr class:mine=mine>
            <th scope="row" class="first name">
                {member.username.clone()}
                {mine.then(|| view! { <span class="you">{move || t().you}</span> })}
            </th>
            <td class="role">{cell}</td>
            {move || manages().then(|| {
                let remove = remove.clone();
                view! {
                    <td class="act">
                        <button class="link-act" type="button" on:click=move |_| store.send(Msg::RemoveMemberPressed(remove.clone()))>
                            {move || if mine { t().leave } else { t().remove }}
                        </button>
                    </td>
                }
            })}
        </tr>
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Open {
    #[default]
    None,
    Add,
    Remove(String),
    Regenerate,
    Edit,
    Rules,
    Delete,
}

#[component]
fn Dialog() -> impl IntoView {
    let store = store();
    let open = Memo::new(move |_| {
        store.project(|page| match page.dialog() {
            Some(ProjectDialog::Add { .. }) => Open::Add,
            Some(ProjectDialog::Remove { username, .. }) => Open::Remove(username.clone()),
            Some(ProjectDialog::RegenerateCode { .. }) => Open::Regenerate,
            Some(ProjectDialog::Edit(_)) => Open::Edit,
            Some(ProjectDialog::Rules(_)) => Open::Rules,
            Some(ProjectDialog::Delete { .. }) => Open::Delete,
            None => Open::None,
        })
    });
    move || match open.get() {
        Open::None => ().into_any(),
        Open::Add => view! { <AddDialog/> }.into_any(),
        Open::Remove(username) => view! { <RemoveDialog username=username/> }.into_any(),
        Open::Regenerate => view! { <RegenerateDialog/> }.into_any(),
        Open::Edit => view! { <EditDialog/> }.into_any(),
        Open::Rules => view! { <RulesDialog/> }.into_any(),
        Open::Delete => view! { <DeleteDialog/> }.into_any(),
    }
}

fn dialog_sending() -> bool {
    store().project(|page| page.dialog().is_some_and(ProjectDialog::is_sending))
}

fn confirm(ev: ev::SubmitEvent) {
    ev.prevent_default();
    store().send(Msg::DialogConfirmed);
}

fn project_name() -> String {
    store().project(|page| page.project().name.clone())
}

#[component]
fn AddDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let state = move || {
        store.project(|page| match page.dialog() {
            Some(ProjectDialog::Add {
                candidates,
                chosen,
                role,
                ..
            }) => Some((candidates.clone(), chosen.clone(), *role)),
            _ => None,
        })
    };
    let candidates = move || {
        state()
            .map(|(candidates, _, _)| candidates)
            .unwrap_or_default()
    };
    let chosen = move || state().and_then(|(_, chosen, _)| chosen);
    let role = move || state().map(|(_, _, role)| role);
    let description = move |role: ProjectRole| match role {
        ProjectRole::Admin => t().admin_description,
        ProjectRole::Member => t().member_description,
        ProjectRole::ReadOnly => t().read_only_description,
    };
    let body = move || {
        if candidates().is_empty() {
            return view! {
                <TextNotice
                    title=move || t().everyone_here.to_owned()
                    detail=move || {
                        let (before, after) = t().everyone_here_detail;
                        format!("{before}{}{after}", store.organization_name())
                    }
                    dot="dot member"/>
            }
            .into_any();
        }
        view! {
            <div class="field">
                <label class="label" for="person">{move || t().person}</label>
                <select class="select full" id="person" on:change=move |ev| {
                    store.send(Msg::CandidateChosen(AccountId(event_target_value(&ev))));
                }>
                    {candidates().into_iter().map(|candidate| {
                        let selected = Some(&candidate.account_id) == chosen().as_ref();
                        view! { <option value=candidate.account_id.0.clone() selected=selected>{candidate.username}</option> }
                    }).collect_view()}
                </select>
            </div>
            <fieldset class="field">
                <legend class="label">{move || t().role}</legend>
                <div class="choices">
                    {ROLES.into_iter().map(|option| view! {
                        <label class="choice">
                            <input type="radio" name="role" checked=move || role() == Some(option)
                                on:change=move |_| store.send(Msg::NewMemberRoleChosen(option))/>
                            <span>
                                <b><i class=texts::role_dot(option)></i>{move || t().role(option)}</b>
                                {move || description(option)}
                            </span>
                        </label>
                    }).collect_view()}
                </div>
            </fieldset>
        }
        .into_any()
    };
    let foot = move || {
        if candidates().is_empty() {
            view! {
                <div class="dlg-foot">
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::DialogClosed)>{move || t().close}</button>
                </div>
            }
            .into_any()
        } else {
            view! { <ConfirmFoot label=move || t().add sending=dialog_sending/> }.into_any()
        }
    };
    view! {
        <Modal title_id="project-title" help_id="project-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div>
                        <h2 id="project-title">{move || format!("{}{}", t().add_title, project_name())}</h2>
                        <p id="project-help">{move || {
                            let (before, after) = t().add_help;
                            format!("{before}{}{after}", store.organization_name())
                        }}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">{body}</div>
                {foot}
            </form>
        </Modal>
    }
}

#[component]
fn RemoveDialog(username: String) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let title = move || {
        let (before, between) = t().remove_title;
        format!("{before}{username}{between}{}", project_name())
    };
    view! {
        <Modal title_id="project-title" help_id="project-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div><h2 id="project-title">{title}</h2><p id="project-help">{move || t().remove_help}</p></div>
                    <CloseButton/>
                </div>
                <div class="dlg-body"><p class="lead">{move || {
                    let (before, after) = t().remove_lead;
                    format!("{before}{}{after}", store.organization_name())
                }}</p></div>
                <ConfirmFoot label=move || t().remove sending=dialog_sending/>
            </form>
        </Modal>
    }
}

#[component]
fn RegenerateDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    view! {
        <Modal title_id="project-title" help_id="project-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div><h2 id="project-title">{move || t().regenerate_project_title}</h2><p id="project-help">{move || t().code_stops}</p></div>
                    <CloseButton/>
                </div>
                <div class="dlg-body"><p class="lead">{move || t().regenerate_project_lead}</p></div>
                <ConfirmFoot label=move || t().regenerate sending=dialog_sending/>
            </form>
        </Modal>
    }
}

/// Change the name, the key and the description of the project (E2-4, D68).
#[component]
fn EditDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let form = move || {
        store.project(|page| match page.dialog() {
            Some(ProjectDialog::Edit(form)) => Some(form.clone()),
            _ => None,
        })
    };
    let text = move |read: fn(&ProjectForm) -> &str| {
        form()
            .map(|form| read(&form).to_owned())
            .unwrap_or_default()
    };
    let name_error = move || form().and_then(|form| form.name_error());
    let key_error = move || form().and_then(|form| form.key_error().cloned());
    let description_error = move || form().and_then(|form| form.description_error());
    let notice = move || {
        form()
            .and_then(|form| form.notice())
            .map(|notice| view! { <DetailsSaid notice=notice/> })
    };
    view! {
        <Modal title_id="project-title" help_id="project-help">
            <form class="edit-project" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div>
                        <h2 id="project-title">{move || t().edit_project}</h2>
                        <p id="project-help">{move || t().edit_project_help}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <div class="field">
                        <label class="label" for="project-name">{move || t().name}</label>
                        <input id="project-name" class="input" autocomplete="off" autofocus
                            aria-invalid=move || name_error().is_some().to_string()
                            aria-describedby="project-name-msg"
                            readonly=dialog_sending
                            prop:value=move || text(ProjectForm::name)
                            on:input=move |ev| store.send(Msg::ProjectNameTyped(event_target_value(&ev)))/>
                        <div id="project-name-msg">
                            {move || name_error().map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{t().name_error(error)}</p>
                            })}
                        </div>
                    </div>
                    <div class="field">
                        <label class="label" for="project-key">{move || t().key}</label>
                        <input id="project-key" class="input keyin" autocomplete="off"
                            autocapitalize="characters" spellcheck="false"
                            aria-invalid=move || key_error().is_some().to_string()
                            aria-describedby="project-key-msg"
                            readonly=dialog_sending
                            prop:value=move || text(ProjectForm::key)
                            on:input=move |ev| store.send(Msg::ProjectKeyTyped(event_target_value(&ev)))/>
                        <div id="project-key-msg">
                            {move || key_error().map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>
                                    {t().key_error(&error, &store.organization_name())}
                                </p>
                            })}
                        </div>
                    </div>
                    <div class="field">
                        <label class="label" for="project-description">{move || t().project_description}</label>
                        <textarea id="project-description" class="input area" rows="4"
                            aria-invalid=move || description_error().is_some().to_string()
                            aria-describedby="project-description-msg"
                            readonly=dialog_sending
                            prop:value=move || text(ProjectForm::description)
                            on:input=move |ev| store.send(Msg::ProjectDescriptionTyped(event_target_value(&ev)))></textarea>
                        <div id="project-description-msg">
                            {move || description_error().map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{match error {
                                    DescriptionError::TooLong => t().project_description_too_long,
                                    DescriptionError::InvalidCharacter => t().project_description_invalid_character,
                                }}</p>
                            })}
                        </div>
                    </div>
                    <div role="status">{notice}</div>
                </div>
                <ConfirmFoot label=move || t().save_project sending=dialog_sending/>
            </form>
        </Modal>
    }
}

/// What an answer said that belongs to no field, in the dialogs that change
/// the project.
#[component]
fn DetailsSaid(notice: DetailsNotice) -> impl IntoView {
    let store = store();
    match notice {
        DetailsNotice::ChangedMeanwhile => view! {
            <NoticeBox notice=move || store.texts().project_changed_meanwhile dot="dot signal"/>
        }
        .into_any(),
        DetailsNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
    }
}

/// Decide the rules of the project (E2-6, D86).
#[component]
fn RulesDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let form = move || {
        store.project(|page| match page.dialog() {
            Some(ProjectDialog::Rules(form)) => Some(form.clone()),
            _ => None,
        })
    };
    let rule = move |index: usize, rule: ProjectRule, read: fn(ProjectRules) -> bool| {
        let checked = move || form().is_some_and(|form| read(form.rules()));
        view! {
            <li>
                <label class="plugin">
                    <input type="checkbox" autofocus={index == 0} disabled=dialog_sending
                        prop:checked=checked
                        on:change=move |_| store.send(Msg::ProjectRuleToggled(rule))/>
                    <span>
                        <b>{move || t().project_rule_names[index].0}</b>
                        <span class="what">{move || t().project_rule_names[index].1}</span>
                    </span>
                </label>
            </li>
        }
    };
    let notice = move || {
        form()
            .and_then(|form| form.notice())
            .map(|notice| view! { <DetailsSaid notice=notice/> })
    };
    view! {
        <Modal title_id="project-title" help_id="project-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div>
                        <h2 id="project-title">{move || t().project_rules}</h2>
                        <p id="project-help">{move || t().project_rules_help}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <ul class="plugins">
                        {rule(0, ProjectRule::ParallelSprints, |rules| rules.parallel_sprints)}
                        {rule(1, ProjectRule::DeleteWithSubtasks, |rules| rules.delete_with_subtasks)}
                        {rule(2, ProjectRule::ReleaseWithOpenIssues, |rules| rules.release_with_open_issues)}
                    </ul>
                    <div role="status">{notice}</div>
                </div>
                <ConfirmFoot label=move || t().save_rules sending=dialog_sending/>
            </form>
        </Modal>
    }
}

/// Delete the project, after typing its key (E2-3, D68).
#[component]
fn DeleteDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let state = move || {
        store.project(|page| match page.dialog() {
            Some(ProjectDialog::Delete {
                typed,
                mismatch,
                failure,
                ..
            }) => Some((typed.clone(), *mismatch, *failure)),
            _ => None,
        })
    };
    let mismatch = move || state().is_some_and(|(_, mismatch, _)| mismatch);
    view! {
        <Modal title_id="project-title" help_id="project-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div>
                        <h2 id="project-title">{move || {
                            let (before, after) = t().delete_project_title;
                            format!("{before}{}{after}", project_name())
                        }}</h2>
                        <p id="project-help">{move || t().delete_project_help}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <p class="lead">{move || t().delete_project_lead}</p>
                    <div class="field">
                        <label class="label" for="deleted-key">{move || {
                            let (before, after) = t().delete_project_type;
                            let key = store.project(|page| page.project().key.clone());
                            format!("{before}{key}{after}")
                        }}</label>
                        <input id="deleted-key" class="input keyin" autocomplete="off"
                            autocapitalize="characters" spellcheck="false" autofocus
                            aria-invalid=move || mismatch().to_string()
                            aria-describedby="deleted-key-msg"
                            readonly=dialog_sending
                            prop:value=move || state().map(|(typed, _, _)| typed).unwrap_or_default()
                            on:input=move |ev| store.send(Msg::DeletedKeyTyped(event_target_value(&ev)))/>
                        <div id="deleted-key-msg">
                            {move || mismatch().then(|| view! {
                                <p class="err"><i class="dot sm signal"></i>{t().delete_project_mismatch}</p>
                            })}
                        </div>
                    </div>
                    <div role="status">
                        {move || state().and_then(|(_, _, failure)| failure).map(|failure| view! {
                            <FailureNotice failure=failure/>
                        })}
                    </div>
                </div>
                <ConfirmFoot label=move || t().delete_project sending=dialog_sending/>
            </form>
        </Modal>
    }
}
