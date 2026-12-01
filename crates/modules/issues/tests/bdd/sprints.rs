//! Steps of the sprint of an issue (E6-2, D55).

use ceiba_issues::application::{ClosedSprint, ReleaseClosedSprint, SprintChoice};
use ceiba_issues::domain::{IssueEvent, IssueField, SprintId};
use ceiba_kernel::Timestamp;
use cucumber::{given, then, when};

use crate::steps::{account, edit_and_keep, edit_issue, issue, published};
use crate::{IssuesWorld, project_id};

/// The changes of the sprint stored so far.
fn sprint_changes(world: &IssuesWorld) -> Vec<IssueEvent> {
    world
        .issues
        .stored_events()
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                IssueEvent::IssueFieldChanged {
                    field: IssueField::Sprint,
                    ..
                }
            )
        })
        .collect()
}

/// The sprints of the scenario, by name.
pub(crate) fn sprint(world: &IssuesWorld, name: &str) -> SprintId {
    *world
        .sprint_names
        .get(name)
        .unwrap_or_else(|| panic!("no sprint named {name:?}"))
}

fn add_sprint(world: &mut IssuesWorld, project: &str, name: &str) {
    let project = project_id(world, project);
    let sprint = SprintId::new(world.ids.fresh());
    world.sprints.add(sprint, project);
    world.sprint_names.insert(name.to_owned(), sprint);
}

#[given(expr = "que el proyecto {string} tiene el sprint {string}")]
async fn has_sprint(world: &mut IssuesWorld, project: String, name: String) {
    add_sprint(world, &project, &name);
}

#[given(expr = "que el proyecto {string} tiene los sprints {string} y {string}")]
async fn has_sprints(world: &mut IssuesWorld, project: String, first: String, second: String) {
    add_sprint(world, &project, &first);
    add_sprint(world, &project, &second);
}

#[given(expr = "que el sprint {string} del proyecto {string} está cerrado")]
async fn sprint_closed(world: &mut IssuesWorld, name: String, _project: String) {
    let sprint = sprint(world, &name);
    world.sprints.close(sprint);
}

async fn plan(world: &mut IssuesWorld, username: &str, key: &str, sprint: Option<SprintId>) {
    let revision = issue(world, key).revision();
    edit_and_keep(world, username, key, revision, |command| {
        command.sprint = SprintChoice::of(sprint)
    })
    .await;
}

#[given(expr = "que {string} planificó la tarea {string} en el sprint {string}")]
async fn planned(world: &mut IssuesWorld, username: String, key: String, name: String) {
    let sprint = sprint(world, &name);
    let revision = issue(world, &key).revision();
    account(world, &username);
    edit_issue(world, &username, &key, revision, |command| {
        command.sprint = SprintChoice::In(sprint)
    })
    .await
    .unwrap();
}

#[when(expr = "{string} planifica la tarea {string} en el sprint {string}")]
async fn plans(world: &mut IssuesWorld, username: String, key: String, name: String) {
    let sprint = sprint(world, &name);
    plan(world, &username, &key, Some(sprint)).await;
}

#[when(expr = "{string} planifica la tarea {string} en un sprint que no existe")]
async fn plans_unknown(world: &mut IssuesWorld, username: String, key: String) {
    let sprint = SprintId::new(world.ids.fresh());
    plan(world, &username, &key, Some(sprint)).await;
}

#[when(expr = "{string} saca la tarea {string} de su sprint")]
async fn unplans(world: &mut IssuesWorld, username: String, key: String) {
    plan(world, &username, &key, None).await;
}

#[then(expr = "la tarea {string} está en el sprint {string}")]
async fn is_in_sprint(world: &mut IssuesWorld, key: String, name: String) {
    assert_eq!(issue(world, &key).sprint_id(), Some(sprint(world, &name)));
}

#[then(expr = "la tarea {string} no tiene sprint")]
async fn has_no_sprint(world: &mut IssuesWorld, key: String) {
    assert_eq!(issue(world, &key).sprint_id(), None);
}

/// A sprint as the scenarios name it: `ninguno` or a quoted name.
fn named(world: &IssuesWorld, words: &str) -> Option<String> {
    match words.trim() {
        "ninguno" => None,
        quoted => {
            let name = quoted.trim_matches('"');
            Some(sprint(world, name).as_id().to_string())
        }
    }
}

#[then(
    regex = r#"^se emite un "IssueFieldChanged" del sprint de (ninguno|"[^"]+") a (ninguno|"[^"]+")$"#
)]
async fn sprint_changed(world: &mut IssuesWorld, old: String, new: String) {
    let expected = (named(world, &old), named(world, &new));
    let changes: Vec<(Option<String>, Option<String>)> = published(world, "IssueFieldChanged")
        .into_iter()
        .filter_map(|event| match event {
            IssueEvent::IssueFieldChanged {
                field: IssueField::Sprint,
                old_value,
                new_value,
                ..
            } => Some((old_value, new_value)),
            _ => None,
        })
        .collect();
    assert_eq!(changes.last(), Some(&expected), "{changes:?}");
}

// Closing a sprint (E6-3, D56)

async fn close(world: &mut IssuesWorld, username: &str, name: &str, key: &str, move_to: &str) {
    // Planning knows first: issues learns it from `SprintClosed`.
    let closed_sprint = sprint(world, name);
    world.sprints.close(closed_sprint);
    record_close(world, username, name, key, move_to).await;
}

/// Delivers the close to issues only: planning is left answering that the
/// sprint is open, as it would to an edit that asked before the close.
async fn record_close(
    world: &mut IssuesWorld,
    username: &str,
    name: &str,
    key: &str,
    move_to: &str,
) {
    let actor = account(world, username);
    let closed_sprint = sprint(world, name);
    let move_to = (!move_to.is_empty()).then(|| sprint(world, move_to));
    world.closed = Some(ClosedSprint {
        organization: world.organization,
        project: project_id(world, key),
        sprint: closed_sprint,
        move_to,
        actor,
        occurred_at: Timestamp::parse_rfc3339("2026-11-30T10:00:00Z").unwrap(),
    });
    deliver(world).await;
}

async fn deliver(world: &mut IssuesWorld) {
    let closed = world.closed.expect("a sprint was closed");
    world.changes_before_delivery = sprint_changes(world).len();
    ReleaseClosedSprint::new(&world.issues, &world.workflows, &world.events, &world.ids)
        .execute(closed)
        .await
        .unwrap();
}

#[given(
    regex = r#"^que "([^"]+)" cerró el sprint "([^"]+)" del proyecto "([^"]+)" llevando lo pendiente (?:al backlog|a "([^"]+)")$"#
)]
#[when(
    regex = r#"^"([^"]+)" cierra el sprint "([^"]+)" del proyecto "([^"]+)" llevando lo pendiente (?:al backlog|a "([^"]+)")$"#
)]
async fn closes(
    world: &mut IssuesWorld,
    username: String,
    name: String,
    key: String,
    move_to: String,
) {
    close(world, &username, &name, &key, &move_to).await;
}

#[given(
    regex = r#"^que issues registró el cierre del sprint "([^"]+)" que hizo "([^"]+)" en el proyecto "([^"]+)" llevando lo pendiente a "([^"]+)" mientras planning aún lo da por abierto$"#
)]
async fn recorded_only_by_issues(
    world: &mut IssuesWorld,
    name: String,
    username: String,
    key: String,
    move_to: String,
) {
    record_close(world, &username, &name, &key, &move_to).await;
}

#[given(expr = "que la tarea {string} está en la revisión {int}")]
async fn at_revision(world: &mut IssuesWorld, key: String, revision: u64) {
    assert_eq!(issue(world, &key).revision(), revision);
}

#[when(expr = "issues recibe otra vez el cierre del sprint {string}")]
async fn delivered_again(world: &mut IssuesWorld, _name: String) {
    deliver(world).await;
}

#[then("no se mueve ninguna tarea más")]
async fn nothing_more(world: &mut IssuesWorld) {
    assert_eq!(sprint_changes(world).len(), world.changes_before_delivery);
}

#[then(
    regex = r#"^se mueven (\d+) tareas con su "IssueFieldChanged" del sprint hecho por "([^"]+)"$"#
)]
async fn moved(world: &mut IssuesWorld, count: usize, username: String) {
    let actor = account(world, &username);
    let changes = sprint_changes(world);
    let by_close: Vec<&IssueEvent> = changes.iter().skip(world.changes_before_delivery).collect();
    assert_eq!(by_close.len(), count, "{by_close:?}");
    assert!(by_close.iter().all(|event| event.actor() == actor));
}
