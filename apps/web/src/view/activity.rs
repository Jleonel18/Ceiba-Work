//! The activity of a project (E10-2, D96): what happened in it by days, the
//! newest first. What happened to an issue is told in the words of its
//! history, and leads to its panel.

use ceiba_ui::gateway::{AccountId, ActivityEntry, BoardMode, Happened, ProjectId};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::activity::ActivityNotice;
use ceiba_ui::{Msg, Route};
use leptos::ev;
use leptos::prelude::*;

use super::board::{IssuePanelDialog, history_sentence, sprint_text};
use super::{NoticeBox, store};
use crate::address;
use crate::texts::Texts;
use crate::time;

/// Who did what, in one sentence. `person` names a person; `issue`, `sprint`
/// and `version` the ones a change of an issue mentions.
fn sentence(
    entry: &ActivityEntry,
    key: &str,
    t: &Texts,
    person: &impl Fn(&AccountId) -> String,
    issue: &impl Fn(&str) -> Option<String>,
    sprint: &impl Fn(&str) -> Option<String>,
    version: &impl Fn(&str) -> Option<String>,
) -> String {
    let a = &t.activity;
    let who = person(&entry.actor);
    let did = |what: &str, name: &str| format!("{who} {what} {name}");
    // Someone who joined with the code, or who left (D26).
    let oneself = |account: &AccountId| *account == entry.actor;
    match &entry.what {
        Happened::ToIssue { change, .. } => {
            history_sentence(change, &t.board, person, issue, sprint, version)
        }
        Happened::IssueDeleted { number, title } => {
            did(a.issue_deleted, &format!("{key}-{number} · {title}"))
        }
        Happened::SprintCreated(name) => did(a.sprint_created, name),
        Happened::SprintEdited(name) => did(a.sprint_edited, name),
        Happened::SprintStarted(name) => did(a.sprint_started, name),
        Happened::SprintClosed(name) => did(a.sprint_closed, name),
        Happened::VersionCreated(name) => did(a.version_created, name),
        Happened::VersionEdited(name) => did(a.version_edited, name),
        Happened::VersionReleased(name) => did(a.version_released, name),
        Happened::StatusAdded(name) => did(a.status_added, name),
        Happened::StatusRenamed { from, to } => {
            format!("{who} {} {from} → {to}", a.status_renamed)
        }
        Happened::StatusRegrouped(name, group) => {
            format!(
                "{who} {} {name} → {}",
                a.status_regrouped,
                t.board.group(*group)
            )
        }
        Happened::StatusRemoved(name) => did(a.status_removed, name),
        Happened::ProjectCreated => format!("{who} {}", a.project_created),
        Happened::ProjectEdited => format!("{who} {}", a.project_edited),
        Happened::ProjectRulesChanged => format!("{who} {}", a.rules_changed),
        Happened::BoardModeChanged(mode) => format!(
            "{who} {}",
            match mode {
                BoardMode::Kanban => a.board_continuous,
                BoardMode::Sprint => a.board_by_sprints,
            }
        ),
        Happened::MemberAdded(account, role) if oneself(account) => {
            did(a.member_joined, t.role(*role))
        }
        Happened::MemberAdded(account, role) => format!(
            "{who} {} {} {} {}",
            a.member_added,
            person(account),
            a.member_added_as,
            t.role(*role)
        ),
        Happened::MemberRoleChanged(account, role) => format!(
            "{who} {} {} → {}",
            a.role_changed,
            person(account),
            t.role(*role)
        ),
        Happened::MemberRemoved(account) if oneself(account) => format!("{who} {}", a.member_left),
        Happened::MemberRemoved(account) => {
            let (before, after) = a.member_removed;
            format!("{who} {before} {} {after}", person(account))
        }
    }
}

/// The entries under the day each one happened, as `day` writes it, in the
/// order they came.
fn by_day(
    entries: Vec<ActivityEntry>,
    day: impl Fn(&str) -> String,
) -> Vec<(String, Vec<ActivityEntry>)> {
    let mut days: Vec<(String, Vec<ActivityEntry>)> = Vec::new();
    for entry in entries {
        let on = day(&entry.occurred_at);
        match days.last_mut() {
            Some((last, entries)) if *last == on => entries.push(entry),
            _ => days.push((on, vec![entry])),
        }
    }
    days
}

#[component]
fn Entry(entry: ActivityEntry) -> impl IntoView {
    let store = store();
    let language = move || store.with(|app| app.language());
    let at = entry.occurred_at.clone();
    let clock = move || time::clock(&at, language());
    let link = match &entry.what {
        Happened::ToIssue { issue, number, .. } => Some((issue.clone(), *number)),
        _ => None,
    };
    let said = {
        let entry = entry.clone();
        move || {
            let t = store.texts();
            store.project(|page| {
                let person = |account: &AccountId| {
                    page.person_name(account)
                        .unwrap_or(t.board.unknown_account)
                        .to_owned()
                };
                let issue = |id: &str| {
                    let issue = page.board().issues().iter().find(|one| one.id.0 == id)?;
                    Some(format!("{} · {}", issue.key, issue.title))
                };
                let sprint = |id: &str| sprint_text(page.sprint_label(id), &t.board);
                let version = |id: &str| page.versions().find(id).map(|one| one.name.clone());
                let key = &page.project().key;
                sentence(&entry, key, t, &person, &issue, &sprint, &version)
            })
        }
    };
    view! {
        <li>
            <time datetime=entry.occurred_at>{clock}</time>
            <div>
                <p>{said}</p>
                {link.map(|(issue, number)| {
                    let found = issue.clone();
                    let route = {
                        let issue = issue.clone();
                        move || {
                            let project = store.project(|page| page.project().id.0.clone());
                            Route::Issue(ProjectId(project), issue.clone())
                        }
                    };
                    // Its title as it is now, once the issues are read.
                    let name = move || store.project(|page| {
                        let title = page.board().issues().iter()
                            .find(|one| one.id == found)
                            .map(|one| format!(" · {}", one.title))
                            .unwrap_or_default();
                        format!("{}-{number}{title}", page.project().key)
                    });
                    view! {
                        <a href=move || address::path(&route()) on:click=move |ev: ev::MouseEvent| {
                            if address::plain_click(&ev) {
                                ev.prevent_default();
                                store.send(Msg::IssueOpened(issue.clone()));
                            }
                        }>{name}</a>
                    }
                })}
            </div>
        </li>
    }
}

#[component]
pub fn ActivityTab() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let language = move || store.with(|app| app.language());
    let entries = Memo::new(move |_| store.project(|page| page.activity().entries().clone()));
    let notice = Memo::new(move |_| store.project(|page| page.activity().notice()));
    let more = Memo::new(move |_| {
        store.project(|page| {
            let activity = page.activity();
            (activity.has_more(), activity.is_loading_more())
        })
    });
    let panel = Memo::new(move |_| store.project(|page| page.board().panel().is_some()));
    let retry = move || {
        view! {
            <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryActivityPressed)>
                {move || t().retry}
            </button>
        }
    };
    let list = move || match entries.get() {
        Loadable::Loading => {
            view! { <p class="loading" aria-busy="true">{move || t().activity.loading}</p> }
                .into_any()
        }
        Loadable::Failed => view! {
            <div class="failed">
                <NoticeBox notice=move || t().activity.failed dot="dot signal"/>
                {retry()}
            </div>
        }
        .into_any(),
        Loadable::Loaded(entries) if entries.is_empty() => {
            view! { <p class="help">{move || t().activity.empty}</p> }.into_any()
        }
        Loadable::Loaded(entries) => by_day(entries, |at| time::local(at, language(), false))
            .into_iter()
            .map(|(day, entries)| {
                view! {
                    <h3>{day}</h3>
                    <ol class="activity-list">
                        {entries.into_iter().map(|entry| view! { <Entry entry/> }).collect_view()}
                    </ol>
                }
            })
            .collect_view()
            .into_any(),
    };
    view! {
        <section class="section activity">
            <div class="section-head"><h2>{move || t().activity.tab}</h2></div>
            <div class="status" role="status">
                {move || (notice.get() == Some(ActivityNotice::Stale)).then(|| view! {
                    <div class="notice-row">
                        <NoticeBox notice=move || t().activity.stale dot="dot signal"/>
                        {retry()}
                    </div>
                })}
            </div>
            {list}
            <div class="status" role="status">
                {move || (notice.get() == Some(ActivityNotice::MoreFailed)).then(|| view! {
                    <NoticeBox notice=move || t().activity.failed dot="dot signal"/>
                })}
            </div>
            {move || more.get().0.then(|| view! {
                <button class="btn second" type="button" disabled=move || more.get().1
                    on:click=move |_| store.send(Msg::LoadMoreActivityPressed)>
                    {move || t().activity.more}
                </button>
            })}
        </section>
        {move || panel.get().then(|| view! { <IssuePanelDialog/> })}
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_ui::Language;
    use ceiba_ui::gateway::{
        IssueHistoryEntry, IssueHistoryKind, IssueId, ProjectRole, StatusGroup,
    };

    use super::*;
    use crate::texts;

    fn happened(actor: &str, what: Happened) -> ActivityEntry {
        ActivityEntry {
            id: "event".to_owned(),
            actor: AccountId(actor.to_owned()),
            occurred_at: "2026-12-29T10:00:00Z".to_owned(),
            what,
        }
    }

    fn said(language: Language, what: Happened) -> String {
        let name = |account: &AccountId| account.0.clone();
        let none = |_: &str| None;
        sentence(
            &happened("ana", what),
            "PC",
            texts::of(language),
            &name,
            &none,
            &none,
            &none,
        )
    }

    fn moved() -> Happened {
        Happened::ToIssue {
            issue: IssueId("i".to_owned()),
            number: 3,
            change: Box::new(IssueHistoryEntry {
                id: "event".to_owned(),
                kind: IssueHistoryKind::Transitioned,
                actor: AccountId("ana".to_owned()),
                occurred_at: "2026-12-29T10:00:00Z".to_owned(),
                title: None,
                issue_type: None,
                field: None,
                old_value: None,
                new_value: None,
                from_status_name: Some("Por hacer".to_owned()),
                to_status_name: Some("Hecho".to_owned()),
                comment_id: None,
                file_name: None,
            }),
        }
    }

    #[test]
    fn each_happening_reads_as_its_sentence() {
        let luis = || AccountId("luis".to_owned());
        let ana = || AccountId("ana".to_owned());
        let name = || "Uno".to_owned();
        for (what, spanish, english) in [
            (
                moved(),
                "ana movió la tarea de Por hacer a Hecho",
                "ana moved the issue from Por hacer to Hecho",
            ),
            (
                Happened::IssueDeleted {
                    number: 4,
                    title: "Pagar".to_owned(),
                },
                "ana eliminó la tarea PC-4 · Pagar",
                "ana deleted the issue PC-4 · Pagar",
            ),
            (
                Happened::SprintCreated(name()),
                "ana creó el sprint Uno",
                "ana created the sprint Uno",
            ),
            (
                Happened::SprintEdited(name()),
                "ana editó el sprint Uno",
                "ana edited the sprint Uno",
            ),
            (
                Happened::SprintStarted(name()),
                "ana inició el sprint Uno",
                "ana started the sprint Uno",
            ),
            (
                Happened::SprintClosed(name()),
                "ana cerró el sprint Uno",
                "ana closed the sprint Uno",
            ),
            (
                Happened::VersionCreated(name()),
                "ana creó la versión Uno",
                "ana created the version Uno",
            ),
            (
                Happened::VersionEdited(name()),
                "ana editó la versión Uno",
                "ana edited the version Uno",
            ),
            (
                Happened::VersionReleased(name()),
                "ana publicó la versión Uno",
                "ana released the version Uno",
            ),
            (
                Happened::StatusAdded(name()),
                "ana añadió el estado Uno",
                "ana added the status Uno",
            ),
            (
                Happened::StatusRenamed {
                    from: name(),
                    to: "Dos".to_owned(),
                },
                "ana cambió el nombre del estado Uno → Dos",
                "ana renamed the status Uno → Dos",
            ),
            (
                Happened::StatusRegrouped(name(), StatusGroup::Done),
                "ana cambió el grupo del estado Uno → Hecho",
                "ana changed the group of the status Uno → Done",
            ),
            (
                Happened::StatusRemoved(name()),
                "ana quitó el estado Uno",
                "ana removed the status Uno",
            ),
            (
                Happened::ProjectCreated,
                "ana creó el proyecto",
                "ana created the project",
            ),
            (
                Happened::ProjectEdited,
                "ana editó los datos del proyecto",
                "ana edited the details of the project",
            ),
            (
                Happened::ProjectRulesChanged,
                "ana cambió las reglas del proyecto",
                "ana changed the rules of the project",
            ),
            (
                Happened::BoardModeChanged(BoardMode::Kanban),
                "ana cambió el tablero a continuo",
                "ana changed the board to continuous",
            ),
            (
                Happened::BoardModeChanged(BoardMode::Sprint),
                "ana cambió el tablero a sprints",
                "ana changed the board to sprints",
            ),
            (
                Happened::MemberAdded(luis(), ProjectRole::Member),
                "ana añadió a luis como Miembro",
                "ana added luis as Member",
            ),
            (
                Happened::MemberAdded(ana(), ProjectRole::Member),
                "ana se unió al proyecto como Miembro",
                "ana joined the project as Member",
            ),
            (
                Happened::MemberRoleChanged(luis(), ProjectRole::Admin),
                "ana cambió el papel de luis → Admin del proyecto",
                "ana changed the role of luis → Project admin",
            ),
            (
                Happened::MemberRemoved(luis()),
                "ana quitó a luis del proyecto",
                "ana removed luis from the project",
            ),
            (
                Happened::MemberRemoved(ana()),
                "ana dejó el proyecto",
                "ana left the project",
            ),
        ] {
            assert_eq!(said(Language::Spanish, what.clone()), spanish);
            assert_eq!(said(Language::English, what), english);
        }
    }

    #[test]
    fn the_entries_go_under_their_day() {
        let at = |instant: &str| ActivityEntry {
            occurred_at: instant.to_owned(),
            ..happened("ana", Happened::ProjectEdited)
        };
        let days = by_day(
            vec![
                at("2026-12-29T10:00:00Z"),
                at("2026-12-29T09:00:00Z"),
                at("2026-12-27T09:00:00Z"),
            ],
            |instant| instant[..10].to_owned(),
        );
        let counted: Vec<_> = days
            .iter()
            .map(|(day, entries)| (day.as_str(), entries.len()))
            .collect();
        assert_eq!(counted, [("2026-12-29", 2), ("2026-12-27", 1)]);
    }
}
