//! Step definitions of the columns of the board (E5-5, D98): the «Board
//! columns» window and the columns of several statuses.

use ceiba_ui::gateway::{BoardColumn, ColumnDraft, Placement, StatusId, WorkflowChange};
use ceiba_ui::screens::board::{Arranging, Board, ColumnNameError, DraftColumn};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::{Msg, Screen};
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

fn window(world: &UiWorld) -> &Arranging {
    board(world).arranging().expect("the window of the columns")
}

fn status(world: &UiWorld, name: &str) -> StatusId {
    board(world)
        .statuses()
        .iter()
        .find(|status| status.name == name)
        .unwrap_or_else(|| panic!("no status {name:?}"))
        .id
        .clone()
}

/// The column of the draft that has the status.
fn draft_column<'a>(world: &'a UiWorld, name: &str) -> (usize, &'a DraftColumn) {
    window(world)
        .columns()
        .iter()
        .enumerate()
        .find(|(_, column)| column.statuses().iter().any(|status| status.name == name))
        .unwrap_or_else(|| panic!("no column of the draft with {name:?}"))
}

fn server_status(world: &UiWorld, key: &str, name: &str) -> StatusId {
    world.server.with_project(key, |project| {
        project
            .workflow
            .as_ref()
            .and_then(|workflow| workflow.statuses.iter().find(|status| status.name == name))
            .unwrap_or_else(|| panic!("no status {name:?}"))
            .id
            .clone()
    })
}

#[given(
    regex = r#"^que los estados "([^"]*)" y "([^"]*)" del proyecto "([^"]*)" están en la columna "([^"]*)"$"#
)]
#[when(
    regex = r#"^otra persona junta en el servidor los estados "([^"]*)" y "([^"]*)" del proyecto "([^"]*)" en la columna "([^"]*)"$"#
)]
fn joined(world: &mut UiWorld, first: String, second: String, key: String, name: String) {
    let statuses = vec![
        server_status(world, &key, &first),
        server_status(world, &key, &second),
    ];
    world.server.with_project(&key, |project| {
        let workflow = project.workflow.as_mut().expect("a workflow");
        workflow.columns.push(BoardColumn { name, statuses });
    });
}

#[when("pulsa «Columnas» en el tablero")]
async fn press_columns(world: &mut UiWorld) {
    world.send(Msg::BoardColumnsPressed).await;
}

#[then("no ve «Columnas» en el tablero")]
async fn no_columns_button(world: &mut UiWorld) {
    assert!(!page(world).configures());
    // Nor would pressing it open anything.
    world.send(Msg::BoardColumnsPressed).await;
    assert!(board(world).arranging().is_none());
}

#[then("ve la ventana «Columnas del tablero» con una columna por estado")]
fn sees_window(world: &mut UiWorld) {
    let statuses: Vec<Vec<&str>> = window(world)
        .columns()
        .iter()
        .map(|column| column.statuses().iter().map(|s| s.name.as_str()).collect())
        .collect();
    let expected: Vec<Vec<&str>> = board(world)
        .statuses()
        .iter()
        .map(|status| vec![status.name.as_str()])
        .collect();
    assert_eq!(statuses, expected);
}

#[when(expr = "pasa el estado {string} a la columna de {string}")]
async fn moves_status(world: &mut UiWorld, name: String, other: String) {
    let status = status(world, &name);
    let (column, _) = draft_column(world, &other);
    world
        .send(Msg::BoardColumnStatusMoved { status, column })
        .await;
}

#[then(expr = "la columna del borrador con {string} y {string} se llama {string}")]
fn draft_named(world: &mut UiWorld, first: String, second: String, name: String) {
    let (_, column) = draft_column(world, &first);
    let statuses: Vec<&str> = column.statuses().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(statuses, [first.as_str(), second.as_str()]);
    assert_eq!(column.name(), name);
}

#[when(expr = "llama {string} a la columna del borrador de {string}")]
async fn names_column(world: &mut UiWorld, name: String, other: String) {
    let status = status(world, &other);
    world.send(Msg::BoardColumnNamed(status, name)).await;
}

#[when(expr = "separa el estado {string} en una columna propia")]
async fn separates(world: &mut UiWorld, name: String) {
    let status = status(world, &name);
    world.send(Msg::BoardColumnStatusSeparated(status)).await;
}

#[when(expr = "sube el estado {string} en su columna")]
async fn raises(world: &mut UiWorld, name: String) {
    let status = status(world, &name);
    world.send(Msg::BoardColumnStatusRaised(status)).await;
}

#[when("guarda las columnas")]
async fn saves(world: &mut UiWorld) {
    world.send(Msg::BoardColumnsSaved).await;
}

#[when("cancela las columnas")]
async fn cancels(world: &mut UiWorld) {
    world.send(Msg::DialogClosed).await;
}

#[then("la ventana de las columnas se cierra")]
fn closed(world: &mut UiWorld) {
    assert!(board(world).arranging().is_none());
}

#[then("se pide configurar las columnas así:")]
fn asked_to_configure(world: &mut UiWorld, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let expected: Vec<ColumnDraft> = rows
        .iter()
        .skip(1)
        .map(|row| ColumnDraft {
            name: (!row[0].is_empty()).then(|| row[0].clone()),
            statuses: row[1]
                .split(", ")
                .map(|name| server_status(world, "PC", name))
                .collect(),
        })
        .collect();
    let changes = world.server.workflow_changes.borrow();
    let Some(WorkflowChange::ConfigureColumns { columns, .. }) = changes.last() else {
        panic!("expected the columns to be configured: {changes:?}");
    };
    assert_eq!(*columns, expected);
}

#[then(expr = "ve bajo el nombre de la columna de {string} el aviso de que falta")]
fn name_missing(world: &mut UiWorld, name: String) {
    let (_, column) = draft_column(world, &name);
    assert_eq!(column.error(), Some(ColumnNameError::Missing));
}

/// The status a card says it is in, if its column has several.
fn said<'a>(world: &'a UiWorld, key: &str) -> Option<&'a str> {
    let board = board(world);
    let issue = board
        .issues()
        .iter()
        .find(|issue| issue.key == key)
        .unwrap_or_else(|| panic!("no issue {key:?}"));
    board.card_status(issue).map(|status| status.name.as_str())
}

#[then(expr = "la tarjeta {string} dice que está en {string}")]
fn card_says(world: &mut UiWorld, key: String, name: String) {
    assert_eq!(said(world, &key), Some(name.as_str()));
}

#[then(expr = "la tarjeta {string} no dice su estado")]
fn card_says_nothing(world: &mut UiWorld, key: String) {
    assert_eq!(said(world, &key), None);
}

#[when(expr = "elige el estado {string} en el menú de la columna {string}")]
async fn chooses_status(world: &mut UiWorld, name: String, column: String) {
    let key = board(world)
        .columns()
        .iter()
        .find(|shown| shown.name() == column)
        .unwrap_or_else(|| panic!("no column {column:?}"))
        .id()
        .clone();
    world.send(Msg::ColumnMenuOpened(key)).await;
    let status = status(world, &name);
    world
        .send(Msg::ColumnStatusMenuOpened(status.clone()))
        .await;
    assert_eq!(board(world).status_menu(), Some(&status));
}

#[when("elige «Quitar» para ese estado")]
async fn removes_it(world: &mut UiWorld) {
    let status = board(world).status_menu().cloned().expect("a status menu");
    world.send(Msg::RemoveColumnPressed(status)).await;
}

#[then(
    regex = r#"^se pide mover la tarea "([^"]*)" de "([^"]*)" a "([^"]*)" (después de|antes de) "([^"]*)", que está en "([^"]*)"$"#
)]
fn asked_next_to(
    world: &mut UiWorld,
    key: String,
    from: String,
    to: String,
    side: String,
    neighbour: String,
    seen: String,
) {
    let issue = |key: &str| {
        let found = board(world).issues().iter().find(|issue| issue.key == key);
        found.expect("the issue").id.clone()
    };
    let neighbour = issue(&neighbour);
    let placement = if side == "antes de" {
        Placement::Before(neighbour)
    } else {
        Placement::After(neighbour)
    };
    let to = status(world, &to);
    let seen = status(world, &seen);
    let sent = world.server.move_requests.borrow().last().cloned();
    let expected = (
        issue(&key),
        status(world, &from),
        to.clone(),
        placement,
        (seen != to).then_some(seen),
    );
    assert_eq!(sent, Some(expected));
}
