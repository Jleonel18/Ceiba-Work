//! Steps of the sprint of the issues on the board (E6-2, D55).

use ceiba_ui::Msg;
use ceiba_ui::Screen;
use ceiba_ui::gateway::GatewayError;
use ceiba_ui::gateway::{BoardIssue, SprintState};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::{Board, BoardScope, IssueEditError, IssueEditForm};
use ceiba_ui::screens::project::{ProjectPage, ProjectView, SprintLabel};
use ceiba_ui::screens::sprints::SprintStartNotice;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::Call;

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
    assert_eq!(
        page(world).sprint_label(sprint),
        SprintLabel::Listed(name.as_str())
    );
}

#[then(regex = r#"^de la tarjeta "([^"]*)" no se dice en qué sprint está$"#)]
fn card_sprint_unknown(world: &mut UiWorld, key: String) {
    let issue = issue(world, &key);
    let sprint = board(world).sprint_of(issue).expect("a sprint");
    assert_eq!(page(world).sprint_label(sprint), SprintLabel::Unknown);
}

#[then("el tablero muestra todas las tareas")]
fn shows_every_issue(world: &mut UiWorld) {
    assert_eq!(board(world).scope(), BoardScope::All);
}

#[then(regex = r#"^el tablero muestra la tarjeta "([^"]*)"$"#)]
fn shows_card(world: &mut UiWorld, key: String) {
    let issue = issue(world, &key);
    assert!(board(world).shows(issue));
}

#[then(regex = r#"^el tablero no muestra la tarjeta "([^"]*)"$"#)]
fn hides_card(world: &mut UiWorld, key: String) {
    let issue = issue(world, &key);
    assert!(!board(world).shows(issue));
}

#[when(
    regex = r#"^otra persona crea en el proyecto "([^"]*)" el sprint "([^"]*)" y planifica en él la tarea "([^"]*)"$"#
)]
fn sprint_created_elsewhere(world: &mut UiWorld, key: String, name: String, issue: String) {
    crate::sprints::add_sprint(&world.server, &key, name.clone(), None, None, None);
    issue_in_sprint(world, key, issue, name);
}

#[when("el tablero vuelve a leer las tareas")]
async fn issues_read_again(world: &mut UiWorld) {
    world.send(Msg::RetryIssuesPressed).await;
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

// Closing the active sprint (E6-3, D56)

fn sprint_named(world: &UiWorld, name: &str) -> String {
    sprint_id(world, "PC", name)
}

fn close_requests(world: &UiWorld) -> Vec<(String, u64, Option<String>)> {
    world.server.close_requests.borrow().clone()
}

#[given(expr = "que el servidor rechaza el siguiente cierre de sprint con {string}")]
fn refuses_next_close(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::CloseSprint, GatewayError::Code(code));
}

#[given("que el servidor no responde al siguiente cierre de sprint")]
fn close_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::CloseSprint);
}

#[then(regex = r#"^(ve|no ve) «Cerrar» en el sprint "([^"]*)"$"#)]
fn sees_close(world: &mut UiWorld, sees: String, name: String) {
    let sprint = sprint_named(world, &name);
    assert_eq!(page(world).can_close_sprint(&sprint), sees == "ve");
}

#[when(regex = r#"^pulsa «Cerrar» en el sprint "([^"]*)"$"#)]
async fn presses_close(world: &mut UiWorld, name: String) {
    let sprint = sprint_named(world, &name);
    world.send(Msg::CloseSprintPressed(sprint)).await;
}

#[when(regex = r#"^elige llevar lo pendiente a "([^"]*)"$"#)]
async fn chooses_destination(world: &mut UiWorld, name: String) {
    let sprint = sprint_named(world, &name);
    world
        .send(Msg::SprintCloseDestinationChosen(Some(sprint)))
        .await;
}

#[when("confirma «Cerrar sprint»")]
async fn confirms_close(world: &mut UiWorld) {
    world.send(Msg::SprintCloseConfirmed).await;
}

#[when("cancela «Cerrar sprint»")]
async fn cancels_close(world: &mut UiWorld) {
    world.send(Msg::SprintCloseCancelled).await;
}

#[then(regex = r#"^se abre la confirmación «Cerrar sprint» del sprint "([^"]*)"$"#)]
fn close_confirmation(world: &mut UiWorld, name: String) {
    let confirmation = page(world).sprint_close().expect("the confirmation");
    assert_eq!(confirmation.sprint().name, name);
}

#[then("lo pendiente va al backlog")]
fn goes_to_backlog(world: &mut UiWorld) {
    let confirmation = page(world).sprint_close().expect("the confirmation");
    assert_eq!(confirmation.move_to(), None);
}

#[then(regex = r#"^se ofrece llevar lo pendiente a "([^"]*)"$"#)]
fn offers_destination(world: &mut UiWorld, name: String) {
    let names: Vec<&str> = page(world)
        .close_destinations()
        .iter()
        .map(|sprint| sprint.name.as_str())
        .collect();
    assert_eq!(names, [name.as_str()]);
}

#[then(
    regex = r#"^se pide cerrar el sprint "([^"]*)" en la revisión (\d+) llevando lo pendiente (al backlog|a "([^"]*)")$"#
)]
fn close_requested(
    world: &mut UiWorld,
    name: String,
    revision: u64,
    _destination: String,
    move_to: String,
) {
    let expected = (
        sprint_named(world, &name),
        revision,
        (!move_to.is_empty()).then(|| sprint_named(world, &move_to)),
    );
    assert_eq!(close_requests(world), [expected]);
}

#[then("se cierra la confirmación de cierre")]
fn close_confirmation_gone(world: &mut UiWorld) {
    assert!(page(world).sprint_close().is_none());
}

#[then("no se pidió cerrar ningún sprint")]
fn no_close(world: &mut UiWorld) {
    assert!(close_requests(world).is_empty());
}

#[then("se envió una sola petición para cerrar un sprint")]
fn one_close(world: &mut UiWorld) {
    assert_eq!(close_requests(world).len(), 1);
}

#[then(regex = r#"^ya no ve el sprint "([^"]*)"$"#)]
fn sprint_gone(world: &mut UiWorld, name: String) {
    let Loadable::Loaded(sprints) = page(world).sprints() else {
        panic!("the sprints are loaded");
    };
    assert!(sprints.iter().all(|sprint| sprint.name != name));
}

/// The sprint of the issue as the board read it, whether or not the board
/// shows its card (D58).
#[then(regex = r#"^la tarea "([^"]*)" leída por el tablero está en el sprint "([^"]*)"$"#)]
fn board_issue_in_sprint(world: &mut UiWorld, key: String, name: String) {
    let sprint = sprint_named(world, &name);
    assert_eq!(issue(world, &key).sprint.as_deref(), Some(sprint.as_str()));
}

#[then(regex = r#"^ve el aviso de cierre "([^"]*)"$"#)]
fn close_notice(world: &mut UiWorld, words: String) {
    let expected = match words.as_str() {
        "el sprint no está activo" => SprintStartNotice::NotActive,
        "el sprint ya está cerrado" => SprintStartNotice::AlreadyClosed,
        "el sprint cambió" => SprintStartNotice::ChangedMeanwhile,
        "el destino ya no vale" => SprintStartNotice::DestinationNotPlanned,
        "no se sabe si se cerró" => SprintStartNotice::Unreachable,
        other => panic!("unknown notice {other:?}"),
    };
    assert_eq!(page(world).sprint_notice(), Some(expected));
}

#[given(
    regex = r"^que el servidor mueve lo pendiente de un sprint cerrado después de (\d+) lecturas de las tareas$"
)]
fn release_later(world: &mut UiWorld, reads: u32) {
    world.server.release_after_reads.set(Some(reads));
}
