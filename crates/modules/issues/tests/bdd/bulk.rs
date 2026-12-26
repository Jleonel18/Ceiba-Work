//! Steps of changing and deleting many issues at once (E8-4).

use ceiba_issues::application::{
    BulkFailure, BulkOutcome, ChangeIssues, ChangeIssuesCommand, Choice, DeleteIssues,
    IssuesChange, ListIssueHistory, SprintChoice, VersionChoice,
};
use ceiba_issues::domain::{IssueEvent, IssueId, Priority};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::steps::{
    account, find_issue, issue, issue_id, organization_of, priority_named, project_of_key, quoted,
    status_named,
};
use crate::{IssuesWorld, LastOperation, Rejection, project_id};

fn change_of(world: &mut IssuesWorld, project: &str, step: &Step) -> IssuesChange {
    let mut change = IssuesChange::default();
    let rows = &step.table.as_ref().expect("a table").rows;
    for row in rows.iter().skip(1) {
        let value = row[1].as_str();
        match row[0].as_str() {
            "estado" => change.status = Choice::Set(status_named(world, project, value)),
            "asignado" => {
                change.assignee = Choice::Set((value != "nadie").then(|| account(world, value)));
            }
            "prioridad" => {
                change.priority = Choice::Set((value != "ninguna").then(|| priority_named(value)));
            }
            "sprint" => {
                change.sprint = match value {
                    "backlog" => SprintChoice::Backlog,
                    name => SprintChoice::In(world.sprint_names[name]),
                };
            }
            "versión" => {
                change.version = match value {
                    "ninguna" => VersionChoice::Nothing,
                    name => VersionChoice::In(world.version_names[name]),
                };
            }
            "añadir etiquetas" => change.add_labels = list(value),
            "quitar etiquetas" => change.remove_labels = list(value),
            other => panic!("unknown field {other:?}"),
        }
    }
    change
}

fn list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|text| text.trim().to_owned())
        .collect()
}

fn ids(world: &IssuesWorld, keys: &str) -> Vec<IssueId> {
    quoted(keys)
        .iter()
        .map(|key| issue_id(world, key))
        .collect()
}

async fn change(
    world: &mut IssuesWorld,
    username: &str,
    project: &str,
    issues: Vec<IssueId>,
    change: IssuesChange,
) -> Result<BulkOutcome, Rejection> {
    let actor = account(world, username);
    ChangeIssues::new(
        &world.issues,
        &world.access,
        &world.workflows,
        &world.sprints,
        &world.versions,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        organization_of(world, actor),
        project_id(world, project),
        ChangeIssuesCommand { issues, change },
    )
    .await
    .map_err(Rejection::from)
}

async fn change_and_keep(
    world: &mut IssuesWorld,
    username: &str,
    project: &str,
    issues: Vec<IssueId>,
    asked: IssuesChange,
) {
    world.bulk = Some(change(world, username, project, issues, asked).await);
    world.last = Some(LastOperation::Bulk);
}

async fn delete_and_keep(
    world: &mut IssuesWorld,
    username: &str,
    project: &str,
    issues: Vec<IssueId>,
) {
    let actor = account(world, username);
    let result = DeleteIssues::new(
        &world.issues,
        &world.access,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        organization_of(world, actor),
        project_id(world, project),
        issues,
    )
    .await
    .map_err(Rejection::from);
    world.bulk = Some(result);
    world.last = Some(LastOperation::Bulk);
}

fn high_priority() -> IssuesChange {
    IssuesChange {
        priority: Choice::Set(Some(Priority::High)),
        ..IssuesChange::default()
    }
}

#[when(regex = r#"^"([^"]+)" cambia las tareas (.+) del proyecto "([^"]+)" así:$"#)]
async fn changes(
    world: &mut IssuesWorld,
    username: String,
    keys: String,
    project: String,
    step: &Step,
) {
    let asked = change_of(world, &project, step);
    let issues = ids(world, &keys);
    change_and_keep(world, &username, &project, issues, asked).await;
}

#[given(regex = r#"^que "([^"]+)" cambió las tareas (.+) del proyecto "([^"]+)" así:$"#)]
async fn changed(
    world: &mut IssuesWorld,
    username: String,
    keys: String,
    project: String,
    step: &Step,
) {
    changes(world, username, keys, project, step).await;
    let outcome = outcome(world);
    assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
}

#[when(
    regex = r#"^"([^"]+)" cambia las tareas (.+) del proyecto "([^"]+)" sin pedir ningún cambio$"#
)]
async fn changes_nothing(world: &mut IssuesWorld, username: String, keys: String, project: String) {
    let issues = ids(world, &keys);
    change_and_keep(world, &username, &project, issues, IssuesChange::default()).await;
}

fn unknown_issues(world: &IssuesWorld, count: usize) -> Vec<IssueId> {
    (0..count)
        .map(|_| IssueId::new(world.ids.fresh()))
        .collect()
}

#[when(expr = "{string} cambia {int} tareas que no existen del proyecto {string}")]
async fn changes_unknown(world: &mut IssuesWorld, username: String, count: usize, project: String) {
    let issues = unknown_issues(world, count);
    change_and_keep(world, &username, &project, issues, high_priority()).await;
}

#[when(expr = "{string} cambia {int} veces la tarea {string} del proyecto {string}")]
async fn changes_repeated(
    world: &mut IssuesWorld,
    username: String,
    times: usize,
    key: String,
    project: String,
) {
    let issues = vec![issue_id(world, &key); times];
    change_and_keep(world, &username, &project, issues, high_priority()).await;
}

#[when(regex = r#"^"([^"]+)" elimina las tareas (.+) del proyecto "([^"]+)"$"#)]
async fn deletes(world: &mut IssuesWorld, username: String, keys: String, project: String) {
    let issues = ids(world, &keys);
    delete_and_keep(world, &username, &project, issues).await;
}

#[when(expr = "{string} elimina {int} tareas que no existen del proyecto {string}")]
async fn deletes_unknown(world: &mut IssuesWorld, username: String, count: usize, project: String) {
    let issues = unknown_issues(world, count);
    delete_and_keep(world, &username, &project, issues).await;
}

#[given(expr = "que {string} le puso a la tarea {string} las etiquetas {string}")]
async fn labelled(world: &mut IssuesWorld, username: String, key: String, label: String) {
    label_with(world, &username, &key, vec![label]).await;
}

#[given(expr = "que {string} le puso a la tarea {string} las etiquetas {string} y {string}")]
async fn labelled_twice(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    first: String,
    second: String,
) {
    label_with(world, &username, &key, vec![first, second]).await;
}

#[given(expr = "que {string} le puso a la tarea {string} {int} etiquetas")]
async fn labelled_many(world: &mut IssuesWorld, username: String, key: String, count: usize) {
    let labels = (1..=count)
        .map(|index| format!("etiqueta{index}"))
        .collect();
    label_with(world, &username, &key, labels).await;
}

async fn label_with(world: &mut IssuesWorld, username: &str, key: &str, labels: Vec<String>) {
    let asked = IssuesChange {
        add_labels: labels,
        ..IssuesChange::default()
    };
    let issues = vec![issue_id(world, key)];
    let done = change(world, username, project_of_key(key), issues, asked)
        .await
        .unwrap();
    assert!(done.failed.is_empty(), "{:?}", done.failed);
}

#[given(expr = "que mientras se guarda la tarea {string} alguien le cambia el título a {string}")]
async fn retitled_meanwhile(world: &mut IssuesWorld, key: String, title: String) {
    let id = issue_id(world, &key);
    world.issues.retitle_before_next_edit(id, &title);
}

#[given(expr = "que mientras se mueve la tarea {string} alguien la pasa a {string}")]
async fn moved_meanwhile(world: &mut IssuesWorld, key: String, status: String) {
    let id = issue_id(world, &key);
    let status = status_named(world, project_of_key(&key), &status);
    world.issues.move_before_next_move(id, status);
}

#[given(expr = "que se anota lo que se había emitido")]
async fn note_events(world: &mut IssuesWorld) {
    world.events_noted = world.issues.stored_events().len();
}

#[then(expr = "no se emite nada más")]
async fn nothing_else(world: &mut IssuesWorld) {
    let events = world.issues.stored_events();
    assert_eq!(events.len(), world.events_noted, "{events:?}");
}

fn outcome(world: &IssuesWorld) -> &BulkOutcome {
    match world.bulk.as_ref().expect("nothing was asked") {
        Ok(outcome) => outcome,
        Err(rejection) => panic!("the whole operation was refused: {rejection:?}"),
    }
}

#[then(regex = r#"^se (?:cambian|eliminan) las tareas (.+), en ese orden$"#)]
async fn done_in_order(world: &mut IssuesWorld, keys: String) {
    let done: Vec<String> = outcome(world)
        .issues
        .iter()
        .map(|keyed| keyed.key.to_string())
        .collect();
    assert_eq!(done, quoted(&keys));
}

#[then(expr = "ninguna tarea se rechaza")]
async fn none_refused(world: &mut IssuesWorld) {
    let failed = &outcome(world).failed;
    assert!(failed.is_empty(), "{failed:?}");
}

#[then(expr = "se rechazan {int} tareas")]
async fn refused_count(world: &mut IssuesWorld, count: usize) {
    assert_eq!(outcome(world).failed.len(), count);
}

fn reason(failure: &BulkFailure) -> Rejection {
    match failure.clone() {
        BulkFailure::Edit(error) => error.into(),
        BulkFailure::Move(error) => error.into(),
        BulkFailure::Delete(error) => error.into(),
    }
}

#[then(regex = r#"^la tarea "([^"]+)" se rechaza porque (.+)$"#)]
async fn refused(world: &mut IssuesWorld, key: String, words: String) {
    let stored = find_issue(world, &key).map(|issue| issue.id());
    let failed = &outcome(world).failed;
    // A key no issue has was asked with an identifier no issue has: at most
    // one of them per scenario.
    let (_, failure) = failed
        .iter()
        .find(|(id, _)| match stored {
            Some(stored) => *id == stored,
            None => !is_stored(world, *id),
        })
        .unwrap_or_else(|| panic!("{key} was not refused: {failed:?}"));
    assert_eq!(reason(failure), Rejection::from_words(&words));
}

fn is_stored(world: &IssuesWorld, id: IssueId) -> bool {
    world.projects.values().any(|project| {
        world
            .issues
            .issues_of(*project)
            .iter()
            .any(|issue| issue.id() == id)
    })
}

#[then(expr = "la tarea {string} no tiene asignado")]
async fn no_assignee(world: &mut IssuesWorld, key: String) {
    assert_eq!(issue(world, &key).assignee_id(), None);
}

#[then(expr = "la tarea {string} no tiene prioridad")]
async fn no_priority(world: &mut IssuesWorld, key: String) {
    assert_eq!(issue(world, &key).priority(), None);
}

#[then(expr = "la tarea {string} tiene las etiquetas {string}")]
async fn one_label(world: &mut IssuesWorld, key: String, label: String) {
    let labels: Vec<String> = issue(world, &key)
        .labels()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(labels, vec![label]);
}

#[then(
    expr = "en el historial de la tarea {string} consta que {string} cambió {string} y la movió"
)]
async fn history_has(world: &mut IssuesWorld, key: String, username: String, field: String) {
    let actor = account(world, &username);
    let id = issue_id(world, &key);
    let project = project_id(world, project_of_key(&key));
    let page = ListIssueHistory::new(&world.issues, &world.access)
        .execute(actor, world.organization, project, id, None, Some(50))
        .await
        .unwrap();
    assert!(page.events.iter().any(|event| matches!(
        event,
        IssueEvent::IssueFieldChanged { field: changed, account_id, .. }
            if changed.as_str() == field && *account_id == actor
    )));
    assert!(page.events.iter().any(|event| matches!(
        event,
        IssueEvent::IssueTransitioned { account_id, .. } if *account_id == actor
    )));
}
