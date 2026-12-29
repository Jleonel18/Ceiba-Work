//! Steps of the activity of a project (E10-2, D96).

use ceiba_ui::gateway::{
    ActivityEntry, GatewayError, Happened, IssueHistoryEntry, IssueHistoryKind, ProjectId,
    ProjectRole,
};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::activity::{ActivityNotice, ActivityTab};
use ceiba_ui::{Msg, Route};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, account_of};
use crate::versions::page;

const AT: &str = "2026-12-29T10:00:00Z";

fn project_id(world: &UiWorld, key: &str) -> ProjectId {
    world.server.with_project(key, |project| project.id.clone())
}

fn activity(world: &UiWorld) -> &ActivityTab {
    page(world).activity()
}

fn entries(world: &UiWorld) -> &[ActivityEntry] {
    match activity(world).entries() {
        Loadable::Loaded(entries) => entries,
        other => panic!("the activity is not loaded: {other:?}"),
    }
}

/// Writes in the project what a row of the table says.
fn happen(world: &UiWorld, key: &str, who: &str, what: &str) {
    let id = world.server.new_id();
    let actor = account_of(who);
    let what = if let Some(person) = what.strip_prefix("añadió a ") {
        Happened::MemberAdded(account_of(person), ProjectRole::Member)
    } else if let Some(sprint) = what.strip_prefix("empezó el sprint ") {
        Happened::SprintStarted(sprint.to_owned())
    } else if let Some(issue_key) = what.strip_prefix("comentó ") {
        world.server.with_project(key, |project| {
            let issue = project
                .issues
                .iter()
                .find(|issue| issue.key == issue_key)
                .unwrap();
            Happened::ToIssue {
                issue: issue.id.clone(),
                number: issue.number,
                change: Box::new(IssueHistoryEntry {
                    id: id.clone(),
                    kind: IssueHistoryKind::Commented,
                    actor: actor.clone(),
                    occurred_at: AT.to_owned(),
                    title: None,
                    issue_type: None,
                    field: None,
                    old_value: None,
                    new_value: None,
                    from_status_name: None,
                    to_status_name: None,
                    comment_id: None,
                    file_name: None,
                }),
            }
        })
    } else {
        panic!("unknown happening {what:?}")
    };
    // The newest first, as the server answers.
    world.server.with_project(key, |project| {
        project.activity.insert(
            0,
            ActivityEntry {
                id,
                actor,
                occurred_at: AT.to_owned(),
                what,
            },
        );
    });
}

/// How a row of the table says an entry.
fn told(world: &UiWorld, entry: &ActivityEntry) -> [String; 2] {
    let name = |account| page(world).person_name(account).unwrap().to_owned();
    let what = match &entry.what {
        Happened::MemberAdded(account, _) => format!("añadió a {}", name(account)),
        Happened::SprintStarted(sprint) => format!("empezó el sprint {sprint}"),
        Happened::ToIssue { number, change, .. } => {
            assert_eq!(change.kind, IssueHistoryKind::Commented);
            format!("comentó {}-{number}", page(world).project().key)
        }
        other => panic!("unexpected {other:?}"),
    };
    [name(&entry.actor), what]
}

#[given(expr = "que en el proyecto {string} ha pasado esto, de lo más viejo a lo más nuevo:")]
fn happened(world: &mut UiWorld, key: String, step: &Step) {
    for row in &step.table.as_ref().unwrap().rows[1..] {
        happen(world, &key, &row[0], &row[1]);
    }
}

#[given(expr = "que en el proyecto {string} se comentó {int} veces la tarea {string}")]
fn commented_many_times(world: &mut UiWorld, key: String, times: usize, issue: String) {
    for _ in 0..times {
        happen(world, &key, "lucia.m", &format!("comentó {issue}"));
    }
}

#[given(expr = "que el servidor falla una vez al dar la actividad")]
fn fails_once(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::Activity, GatewayError::Unreachable);
}

#[given(expr = "que abre la pestaña «Actividad» del proyecto {string}")]
#[when(expr = "abre la pestaña «Actividad» del proyecto {string}")]
async fn opens(world: &mut UiWorld, key: String) {
    let project = project_id(world, &key);
    world.go(Route::ProjectActivity(project)).await;
}

#[given(expr = "que vuelve al tablero del proyecto {string}")]
async fn back_to_board(world: &mut UiWorld, key: String) {
    let project = project_id(world, &key);
    world.go(Route::Project(project)).await;
}

#[when(expr = "abre desde la actividad la tarea {string}")]
async fn opens_issue(world: &mut UiWorld, key: String) {
    let issue = entries(world)
        .iter()
        .find_map(|entry| match &entry.what {
            Happened::ToIssue { issue, number, .. } if key.ends_with(&format!("-{number}")) => {
                Some(issue.clone())
            }
            _ => None,
        })
        .unwrap();
    world.send(Msg::IssueOpened(issue)).await;
}

#[when("carga más actividad")]
async fn loads_more(world: &mut UiWorld) {
    world.send(Msg::LoadMoreActivityPressed).await;
}

#[when("reintenta cargar la actividad")]
async fn retries(world: &mut UiWorld) {
    world.send(Msg::RetryActivityPressed).await;
}

#[then("ve esta actividad:")]
fn sees(world: &mut UiWorld, step: &Step) {
    let told: Vec<Vec<String>> = entries(world)
        .iter()
        .map(|entry| told(world, entry).to_vec())
        .collect();
    assert_eq!(told, step.table.as_ref().unwrap().rows[1..]);
}

#[then(expr = "la actividad llama {string} a quien empezó el sprint")]
fn names_whoever_left(world: &mut UiWorld, name: String) {
    let entry = entries(world)
        .iter()
        .find(|entry| matches!(entry.what, Happened::SprintStarted(_)))
        .unwrap();
    let members = page(world).members().loaded().unwrap();
    assert!(members.iter().all(|member| member.username != name));
    assert_eq!(page(world).person_name(&entry.actor), Some(name.as_str()));
}

#[then(expr = "ve {int} entradas de actividad")]
fn sees_count(world: &mut UiWorld, count: usize) {
    let entries = entries(world);
    assert_eq!(entries.len(), count);
    let ids: std::collections::HashSet<_> = entries.iter().map(|entry| &entry.id).collect();
    assert_eq!(ids.len(), count, "an entry is twice");
}

#[then(regex = "^la actividad (no )?ofrece «Cargar más»$")]
fn offers_more(world: &mut UiWorld, no: String) {
    assert_eq!(activity(world).has_more(), no.is_empty());
}

#[then("la actividad avisa de que no se pudo cargar")]
fn says_failed(world: &mut UiWorld) {
    assert_eq!(activity(world).entries(), &Loadable::Failed);
}

#[then("la actividad avisa de que no se pudo cargar más")]
fn says_more_failed(world: &mut UiWorld) {
    assert_eq!(activity(world).notice(), Some(ActivityNotice::MoreFailed));
}

#[then("la actividad avisa de que no se pudo poner al día")]
fn says_stale(world: &mut UiWorld) {
    assert_eq!(activity(world).notice(), Some(ActivityNotice::Stale));
}

#[then("la actividad no avisa de nada")]
fn says_nothing(world: &mut UiWorld) {
    assert_eq!(activity(world).notice(), None);
}
