//! Step definitions of the backlog view and of ordering it by dragging its
//! rows, or with «Subir» and «Bajar» (E6-4, D57).

use ceiba_ui::gateway::{BoardIssue, IssueId, Placement, StatusId};
use ceiba_ui::screens::board::{Board, EpicFilter};
use ceiba_ui::screens::project::{BacklogSection, ProjectPage, ProjectView};
use ceiba_ui::{Command, Msg, Route, Screen};
use cucumber::gherkin::Step;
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

fn issue_id(world: &UiWorld, key: &str) -> IssueId {
    issue(world, key).id.clone()
}

fn sections(world: &UiWorld) -> Vec<BacklogSection<'_>> {
    page(world)
        .backlog_sections()
        .expect("the backlog view is not read yet")
}

/// What a section is called: its sprint's name, or «Backlog».
fn section_name(section: &BacklogSection<'_>) -> String {
    section
        .sprint
        .map_or_else(|| "Backlog".to_owned(), |sprint| sprint.name.clone())
}

fn keys(section: &BacklogSection<'_>) -> Vec<String> {
    section
        .issues
        .iter()
        .map(|issue| issue.key.clone())
        .collect()
}

fn section_keys(world: &UiWorld, name: &str) -> Vec<String> {
    let sections = sections(world);
    let section = sections
        .iter()
        .find(|section| section_name(section) == name)
        .unwrap_or_else(|| panic!("no section {name:?}"));
    keys(section)
}

/// The rows of the section the issue is drawn in, in order.
fn own_section(world: &UiWorld, issue: &IssueId) -> Vec<IssueId> {
    sections(world)
        .iter()
        .find(|section| section.issues.iter().any(|row| row.id == *issue))
        .map(|section| section.issues.iter().map(|row| row.id.clone()).collect())
        .unwrap_or_else(|| panic!("the issue {issue:?} is in no section"))
}

/// The rows of its own section without the one dragged: what the view
/// counts the gaps among.
fn others_in_section(world: &UiWorld, issue: &IssueId) -> Vec<IssueId> {
    own_section(world, issue)
        .into_iter()
        .filter(|row| row != issue)
        .collect()
}

fn quoted(list: &str) -> Vec<String> {
    list.split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, key)| key.to_owned())
        .collect()
}

fn project_id(world: &UiWorld, key: &str) -> ceiba_ui::gateway::ProjectId {
    world.server.with_project(key, |project| project.id.clone())
}

// ---------- the server ----------

#[given(regex = r#"^que en el proyecto "([^"]*)" la tarea "([^"]*)" está en un sprint cerrado$"#)]
fn issue_in_closed_sprint(world: &mut UiWorld, key: String, issue: String) {
    // The list of sprints only brings planned and active ones (D52): a
    // sprint not in it is a closed one.
    let closed = world.server.new_id();
    world.server.with_project(&key, |project| {
        project
            .issues
            .iter_mut()
            .find(|candidate| candidate.key == issue)
            .expect("the issue")
            .sprint = Some(closed);
    });
}

// ---------- going there ----------

#[when(expr = "abre el backlog del proyecto {string}")]
async fn opens_backlog(world: &mut UiWorld, key: String) {
    let id = project_id(world, &key);
    world.go(Route::ProjectBacklog(id)).await;
}

#[when(expr = "vuelve al tablero del proyecto {string}")]
async fn back_to_board(world: &mut UiWorld, key: String) {
    let id = project_id(world, &key);
    world.go(Route::Project(id)).await;
}

// ---------- what it shows ----------

#[then("el backlog tiene estas secciones:")]
fn has_sections(world: &mut UiWorld, step: &Step) {
    let expected: Vec<(String, Vec<String>)> = step
        .table
        .as_ref()
        .expect("a table")
        .rows
        .iter()
        .skip(1)
        .map(|row| {
            let keys = row[1]
                .split(',')
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
                .collect();
            (row[0].clone(), keys)
        })
        .collect();
    let shown: Vec<(String, Vec<String>)> = sections(world)
        .iter()
        .map(|section| (section_name(section), keys(section)))
        .collect();
    assert_eq!(shown, expected);
}

#[then(regex = r#"^la sección "([^"]*)" tiene las tareas (.+)$"#)]
fn section_has(world: &mut UiWorld, name: String, list: String) {
    assert_eq!(section_keys(world, &name), quoted(&list));
}

#[then(regex = r#"^la tarea "([^"]*)" sigue en el estado "([^"]*)"$"#)]
fn still_in_status(world: &mut UiWorld, key: String, name: String) {
    let status: StatusId = board(world)
        .statuses()
        .iter()
        .find(|column| column.name == name)
        .unwrap_or_else(|| panic!("no column {name:?}"))
        .id
        .clone();
    assert_eq!(issue(world, &key).status, status);
    let stored = world
        .server
        .with_project_id(&page(world).project().id, |project| {
            project
                .issues
                .iter()
                .find(|stored| stored.key == key)
                .map(|stored| stored.status.clone())
                .expect("the issue on the server")
        });
    assert_eq!(stored, status);
}

// ---------- the epics (D95) ----------

/// The epics of the panel: their key, how many of their issues are done and
/// how many they have.
fn epics(world: &UiWorld) -> Vec<(String, usize, usize)> {
    page(world)
        .backlog_epics()
        .into_iter()
        .map(|epic| {
            (
                epic.issue.key.clone(),
                epic.progress.done,
                epic.progress.total,
            )
        })
        .collect()
}

#[then("el panel de épicas tiene:")]
fn has_epics(world: &mut UiWorld, step: &Step) {
    let expected: Vec<(String, usize, usize)> = step
        .table
        .as_ref()
        .expect("a table")
        .rows
        .iter()
        .skip(1)
        .map(|row| {
            (
                row[0].clone(),
                row[1].parse().expect("a number"),
                row[2].parse().expect("a number"),
            )
        })
        .collect();
    assert_eq!(epics(world), expected);
}

#[then(regex = r"^las épicas del panel son (.+)$")]
fn epics_are(world: &mut UiWorld, list: String) {
    let shown: Vec<String> = epics(world).into_iter().map(|(key, _, _)| key).collect();
    assert_eq!(shown, quoted(&list));
}

#[when(expr = "elige la épica {string} en el backlog")]
async fn chooses_epic(world: &mut UiWorld, key: String) {
    let epic = issue_id(world, &key);
    world
        .send(Msg::BacklogEpicChosen(EpicFilter::Epic(epic)))
        .await;
}

#[when("elige las tareas sin épica en el backlog")]
async fn chooses_without_epic(world: &mut UiWorld) {
    world
        .send(Msg::BacklogEpicChosen(EpicFilter::Without))
        .await;
}

#[when("elige ver las tareas de todas las épicas")]
async fn chooses_every_epic(world: &mut UiWorld) {
    world.send(Msg::BacklogEpicChosen(EpicFilter::All)).await;
}

#[then("se ven las tareas de todas las épicas")]
fn shows_every_epic(world: &mut UiWorld) {
    assert_eq!(board(world).epic_filter(), &EpicFilter::All);
}

// ---------- dropping a row ----------

async fn drop_row(world: &mut UiWorld, issue: IssueId, gap: usize) {
    world.send(Msg::BacklogRowDropped { issue, gap }).await;
}

#[when(expr = "suelta la fila {string} en el backlog después de {string}")]
async fn drops_after(world: &mut UiWorld, key: String, neighbour: String) {
    let issue = issue_id(world, &key);
    let neighbour = issue_id(world, &neighbour);
    let gap = others_in_section(world, &issue)
        .iter()
        .position(|other| *other == neighbour)
        .expect("the neighbour in the section of the row")
        + 1;
    drop_row(world, issue, gap).await;
}

#[when(expr = "suelta la fila {string} arriba del todo de su sección")]
async fn drops_on_top(world: &mut UiWorld, key: String) {
    let issue = issue_id(world, &key);
    drop_row(world, issue, 0).await;
}

#[when(expr = "suelta la fila {string} en su mismo sitio")]
async fn drops_in_place(world: &mut UiWorld, key: String) {
    let issue = issue_id(world, &key);
    let gap = own_section(world, &issue)
        .iter()
        .position(|row| *row == issue)
        .expect("the row in its section");
    drop_row(world, issue, gap).await;
}

#[when(regex = r#"^pulsa «(Subir|Bajar)» en la fila "([^"]*)"$"#)]
async fn presses_up_or_down(world: &mut UiWorld, button: String, key: String) {
    let issue = issue_id(world, &key);
    let msg = if button == "Subir" {
        Msg::BacklogMoveUpPressed(issue)
    } else {
        Msg::BacklogMoveDownPressed(issue)
    };
    world.send(msg).await;
}

// ---------- what is asked ----------

fn asked_to_rank(world: &UiWorld, key: &str, placement: Placement) {
    let (issue, sent) = world
        .server
        .rank_requests
        .borrow()
        .last()
        .cloned()
        .expect("no order was asked for");
    assert_eq!(issue, issue_id(world, key));
    assert_eq!(sent, placement);
}

#[then(expr = "se pide ordenar la tarea {string} después de {string}")]
fn asked_after(world: &mut UiWorld, key: String, neighbour: String) {
    let placement = Placement::After(issue_id(world, &neighbour));
    asked_to_rank(world, &key, placement);
}

#[then(expr = "se pide ordenar la tarea {string} antes de {string}")]
fn asked_before(world: &mut UiWorld, key: String, neighbour: String) {
    let placement = Placement::Before(issue_id(world, &neighbour));
    asked_to_rank(world, &key, placement);
}

/// The orders the server received and the ones a slow server holds.
fn orders_sent(world: &UiWorld) -> usize {
    let held = world
        .held
        .iter()
        .filter(|command| matches!(command, Command::RankIssue(..)))
        .count();
    world.server.rank_requests.borrow().len() + held
}

#[then("no se envía ninguna petición para ordenar una tarea")]
fn no_order_sent(world: &mut UiWorld) {
    assert_eq!(orders_sent(world), 0);
}

#[then("se envió una sola petición para ordenar una tarea")]
fn one_order_sent(world: &mut UiWorld) {
    assert_eq!(orders_sent(world), 1);
}

// ---------- one move at a time ----------

#[then(expr = "la fila {string} espera la respuesta del servidor")]
fn row_waits(world: &mut UiWorld, key: String) {
    let issue = issue_id(world, &key);
    assert_eq!(board(world).moving_card(), Some(&issue));
}

#[then("ninguna fila espera la respuesta del servidor")]
fn no_row_waits(world: &mut UiWorld) {
    assert_eq!(board(world).moving_card(), None);
}

#[then(regex = r"^(puede|no puede) arrastrar filas del backlog$")]
fn may_drag_rows(world: &mut UiWorld, words: String) {
    assert_eq!(page(world).can_drag_backlog(), words == "puede");
}

#[then(regex = r#"^«(Subir|Bajar)» (está|no está) disponible en la fila "([^"]*)"$"#)]
fn up_or_down_available(world: &mut UiWorld, button: String, words: String, key: String) {
    let issue = issue_id(world, &key);
    let available = if button == "Subir" {
        page(world).can_move_up_in_backlog(&issue)
    } else {
        page(world).can_move_down_in_backlog(&issue)
    };
    assert_eq!(available, words == "está");
}
