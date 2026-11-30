//! Steps of the sprint of an issue (E6-2, D55).

use ceiba_issues::domain::{IssueEvent, IssueField, SprintId};
use cucumber::{given, then, when};

use crate::steps::{account, edit_and_keep, edit_issue, issue, published};
use crate::{IssuesWorld, project_id};

/// The sprints of the scenario, by name.
fn sprint(world: &IssuesWorld, name: &str) -> SprintId {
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
        command.sprint = sprint
    })
    .await;
}

#[given(expr = "que {string} planificó la tarea {string} en el sprint {string}")]
async fn planned(world: &mut IssuesWorld, username: String, key: String, name: String) {
    let sprint = sprint(world, &name);
    let revision = issue(world, &key).revision();
    account(world, &username);
    edit_issue(world, &username, &key, revision, |command| {
        command.sprint = Some(sprint)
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
