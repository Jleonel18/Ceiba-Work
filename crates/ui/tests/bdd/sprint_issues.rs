//! Steps of the sprint of the issues on the board (E6-2, D55).

use ceiba_ui::Msg;
use ceiba_ui::Screen;
use ceiba_ui::gateway::{BoardIssue, SprintState};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::{Board, BoardScope, IssueEditError, IssueEditForm};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use cucumber::{given, then, when};

use crate::UiWorld;

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn board(world: &UiWorld) -> &Board {
    page(world).board()
}

fn issue<'a>(world: &'a UiWorld, key: &str) -> &'a BoardIssue {
    board(world)
        .issues()
        .iter()
        .find(|issue| issue.key == key)
        .unwrap_or_else(|| panic!("no issue {key:?} on the board"))
}

fn form(world: &UiWorld) -> &IssueEditForm {
    board(world)
        .panel()
        .and_then(|panel| panel.form())
        .expect("the edit form is open")
}

/// The identifier of the sprint of the project with that name, as the
/// server keeps it.
fn sprint_id(world: &UiWorld, key: &str, name: &str) -> String {
    world.server.with_project(key, |project| {
        project
            .sprints
            .iter()
            .find(|sprint| sprint.name == name)
            .map(|sprint| sprint.id.clone())
            .unwrap_or_else(|| panic!("no sprint {name:?}"))
    })
}

#[given(regex = r#"^que en el proyecto "([^"]*)" la tarea "([^"]*)" está en el sprint "([^"]*)"$"#)]
fn issue_in_sprint(world: &mut UiWorld, key: String, issue: String, name: String) {
    let sprint = sprint_id(world, &key, &name);
    world.server.with_project(&key, |project| {
        project
            .issues
            .iter_mut()
            .find(|candidate| candidate.key == issue)
            .expect("the issue")
            .sprint = Some(sprint);
    });
}

#[given(regex = r#"^que el sprint "([^"]*)" del proyecto "([^"]*)" ya no está activo$"#)]
fn sprint_not_active(world: &mut UiWorld, name: String, key: String) {
    world.server.with_project(&key, |project| {
        project
            .sprints
            .iter_mut()
            .find(|sprint| sprint.name == name)
            .expect("the sprint")
            .state = SprintState::Planned;
    });
}

#[when("elige ver todas las tareas en el tablero")]
async fn chooses_all(world: &mut UiWorld) {
    world.send(Msg::BoardScopeChosen(BoardScope::All)).await;
}

#[when("elige ver el sprint activo en el tablero")]
async fn chooses_active_sprint(world: &mut UiWorld) {
    world
        .send(Msg::BoardScopeChosen(BoardScope::ActiveSprint))
        .await;
}

#[when(regex = r#"^elige el sprint "([^"]*)"$"#)]
async fn chooses_sprint(world: &mut UiWorld, name: String) {
    let sprint = sprint_id(world, "PC", &name);
    world.send(Msg::IssueSprintChosen(Some(sprint))).await;
}

#[when("elige el backlog como sprint")]
async fn chooses_backlog(world: &mut UiWorld) {
    world.send(Msg::IssueSprintChosen(None)).await;
}

#[then(regex = r#"^el tablero muestra el sprint activo "([^"]*)"$"#)]
fn shows_active_sprint(world: &mut UiWorld, name: String) {
    let board = board(world);
    assert_eq!(board.scope(), BoardScope::ActiveSprint);
    assert_eq!(
        board.active_sprint().map(|sprint| sprint.name.as_str()),
        Some(name.as_str())
    );
}

#[then("el tablero no tiene sprint activo")]
fn no_active_sprint(world: &mut UiWorld) {
    assert_eq!(board(world).active_sprint(), None);
}

#[then(regex = r#"^la tarjeta "([^"]*)" está en el sprint "([^"]*)"$"#)]
fn card_in_sprint(world: &mut UiWorld, key: String, name: String) {
    let issue = issue(world, &key);
    let sprint = board(world).sprint_of(issue).expect("a sprint");
    assert_eq!(page(world).sprint_name(sprint), Some(name.as_str()));
}

#[then(regex = r#"^la tarjeta "([^"]*)" no tiene sprint$"#)]
fn card_without_sprint(world: &mut UiWorld, key: String) {
    let issue = issue(world, &key);
    assert_eq!(board(world).sprint_of(issue), None);
}

#[then(regex = r#"^el formulario ofrece los sprints "([^"]*)" y "([^"]*)"$"#)]
fn offers_sprints(world: &mut UiWorld, one: String, other: String) {
    let names: Vec<&str> = page(world)
        .sprint_options()
        .iter()
        .map(|sprint| sprint.name.as_str())
        .collect();
    assert_eq!(names, [one.as_str(), other.as_str()]);
}

#[then(regex = r#"^se pide editar la tarea "([^"]*)" con el sprint "([^"]*)"$"#)]
fn edit_with_sprint(world: &mut UiWorld, key: String, name: String) {
    let sprint = sprint_id(world, "PC", &name);
    let (id, edit) = world
        .server
        .edit_requests
        .borrow()
        .last()
        .cloned()
        .expect("an edit was asked for");
    assert_eq!(id, issue(world, &key).id);
    assert_eq!(edit.sprint, Some(sprint));
}

#[then(regex = r#"^se pide editar la tarea "([^"]*)" sin sprint$"#)]
fn edit_without_sprint(world: &mut UiWorld, key: String) {
    let (id, edit) = world
        .server
        .edit_requests
        .borrow()
        .last()
        .cloned()
        .expect("an edit was asked for");
    assert_eq!(id, issue(world, &key).id);
    assert_eq!(edit.sprint, None);
}

#[then(regex = r#"^la tarea "([^"]*)" (lleva|no lleva) sprint propio$"#)]
fn takes_sprint(world: &mut UiWorld, key: String, takes: String) {
    assert_eq!(Board::takes_sprint(issue(world, &key)), takes == "lleva");
}

#[then("ve bajo el sprint el aviso de que ya no vale")]
fn sprint_error(world: &mut UiWorld) {
    assert_eq!(form(world).error(), Some(IssueEditError::SprintUnavailable));
}

#[then("el formulario vuelve al sprint que la tarea tenía")]
fn sprint_back(world: &mut UiWorld) {
    let shown = board(world).panel().expect("the panel").issue().clone();
    let had = board(world)
        .issue(&shown)
        .expect("the issue")
        .sprint
        .clone();
    assert_eq!(form(world).sprint().map(str::to_owned), had);
    assert!(matches!(page(world).sprints(), Loadable::Loaded(_)));
}
