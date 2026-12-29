//! Step definitions of dragging cards on the board, and of «Subir» and
//! «Bajar» in the panel of an issue (E5-4, D54).

use ceiba_ui::gateway::{GatewayError, IssueId, Placement, StatusId};
use ceiba_ui::screens::board::{Board, CardMoveNotice, IssueMoveNotice};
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

fn column_named(world: &UiWorld, name: &str) -> StatusId {
    board(world)
        .columns()
        .iter()
        .find(|column| column.name() == name)
        .unwrap_or_else(|| panic!("no column {name:?}"))
        .id()
        .clone()
}

fn status_named(world: &UiWorld, name: &str) -> StatusId {
    board(world)
        .statuses()
        .iter()
        .find(|status| status.name == name)
        .unwrap_or_else(|| panic!("no status {name:?}"))
        .id
        .clone()
}

fn issue_id(world: &UiWorld, key: &str) -> IssueId {
    board(world)
        .issues()
        .iter()
        .find(|issue| issue.key == key)
        .unwrap_or_else(|| panic!("no issue {key:?} on the board"))
        .id
        .clone()
}

/// The cards of the column as drawn, without the one being dragged: what
/// the view counts the gaps among.
fn others_in(world: &UiWorld, status: &StatusId, dragged: &IssueId) -> Vec<IssueId> {
    board(world)
        .issues_in(status)
        .iter()
        .filter(|issue| issue.id != *dragged)
        .map(|issue| issue.id.clone())
        .collect()
}

async fn drop_card(world: &mut UiWorld, issue: IssueId, to: StatusId, gap: usize) {
    world.send(Msg::CardDropped { issue, to, gap }).await;
}

// ---------- the server ----------

#[given(regex = r#"^que en el servidor las tareas del proyecto "([^"]*)" tienen estos rangos:$"#)]
fn seeded_ranks(world: &mut UiWorld, key: String, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    world.server.with_project(&key, |project| {
        for row in rows.iter().skip(1) {
            let stored = project
                .issues
                .iter_mut()
                .find(|issue| issue.key == row[0])
                .expect("the issue");
            stored.rank = row[1].clone();
        }
    });
}

#[given(regex = r"^que el siguiente (movimiento|orden) de una tarea no llega al servidor$")]
fn move_never_arrives(world: &mut UiWorld, words: String) {
    world
        .server
        .fail_next(crate::issues::move_call(&words), GatewayError::Unreachable);
}

// ---------- dropping a card ----------

#[when(expr = "suelta la tarjeta {string} en la columna {string} después de {string}")]
async fn drops_after(world: &mut UiWorld, key: String, column: String, neighbour: String) {
    let issue = issue_id(world, &key);
    let to = column_named(world, &column);
    let neighbour = issue_id(world, &neighbour);
    let gap = others_in(world, &to, &issue)
        .iter()
        .position(|other| *other == neighbour)
        .expect("the neighbour in the column")
        + 1;
    drop_card(world, issue, to, gap).await;
}

#[when(expr = "suelta la tarjeta {string} arriba del todo de la columna {string}")]
async fn drops_on_top(world: &mut UiWorld, key: String, column: String) {
    let issue = issue_id(world, &key);
    let to = column_named(world, &column);
    drop_card(world, issue, to, 0).await;
}

#[when(expr = "suelta la tarjeta {string} en la columna vacía {string}")]
async fn drops_in_empty(world: &mut UiWorld, key: String, column: String) {
    let issue = issue_id(world, &key);
    let to = column_named(world, &column);
    assert!(
        others_in(world, &to, &issue).is_empty(),
        "the column is not empty"
    );
    drop_card(world, issue, to, 0).await;
}

#[when(expr = "suelta la tarjeta {string} en su mismo sitio")]
async fn drops_in_place(world: &mut UiWorld, key: String) {
    let issue = issue_id(world, &key);
    let status = board(world)
        .issue(&issue)
        .map(|issue| issue.status.clone())
        .expect("the issue");
    let gap = board(world)
        .issues_in(&status)
        .iter()
        .position(|card| card.id == issue)
        .expect("the card in its column");
    drop_card(world, issue, status, gap).await;
}

fn last_move(world: &UiWorld) -> (IssueId, StatusId, StatusId, Placement, Option<StatusId>) {
    world
        .server
        .move_requests
        .borrow()
        .last()
        .cloned()
        .expect("no move was asked for")
}

fn asked_to_place(world: &UiWorld, key: &str, from: &str, to: &str, placement: Placement) {
    let (issue, sent_from, sent_to, sent_placement, seen) = last_move(world);
    assert_eq!(issue, issue_id(world, key));
    assert_eq!(sent_from, status_named(world, from));
    assert_eq!(sent_to, status_named(world, to));
    assert_eq!(sent_placement, placement);
    assert_eq!(seen, None);
}

#[then(expr = "se pide mover la tarea {string} de {string} a {string} después de {string}")]
fn asked_after(world: &mut UiWorld, key: String, from: String, to: String, neighbour: String) {
    let placement = Placement::After(issue_id(world, &neighbour));
    asked_to_place(world, &key, &from, &to, placement);
}

#[then(expr = "se pide mover la tarea {string} de {string} a {string} antes de {string}")]
fn asked_before(world: &mut UiWorld, key: String, from: String, to: String, neighbour: String) {
    let placement = Placement::Before(issue_id(world, &neighbour));
    asked_to_place(world, &key, &from, &to, placement);
}

#[then(expr = "se pide mover la tarea {string} de {string} a {string} sin vecina")]
fn asked_without_neighbour(world: &mut UiWorld, key: String, from: String, to: String) {
    asked_to_place(world, &key, &from, &to, Placement::Keep);
}

#[then(expr = "la tarjeta {string} espera la respuesta del servidor")]
fn card_waits(world: &mut UiWorld, key: String) {
    let issue = issue_id(world, &key);
    assert_eq!(board(world).moving_card(), Some(&issue));
}

#[then("ninguna tarjeta espera la respuesta del servidor")]
fn no_card_waits(world: &mut UiWorld) {
    assert_eq!(board(world).moving_card(), None);
}

#[then(regex = r"^(puede|no puede) arrastrar tarjetas$")]
fn may_drag(world: &mut UiWorld, words: String) {
    assert_eq!(page(world).can_drag_cards(), words == "puede");
}

#[then("el selector de estado del panel no está disponible")]
fn selector_unavailable(world: &mut UiWorld) {
    // The view disables it while any move of the project is on its way.
    assert!(board(world).is_moving_an_issue());
}

#[then(regex = r#"^(puede|no puede) soltar tarjetas en la columna "([^"]*)"$"#)]
fn may_drop_in(world: &mut UiWorld, words: String, column: String) {
    let status = column_named(world, &column);
    assert!(page(world).can_drag_cards());
    assert_eq!(board(world).can_drop_in(&status), words == "puede");
}

#[then(
    regex = r"^el tablero avisa de que (alguien movió la tarjeta|no caben más tarjetas en ese hueco|esa columna ya no está disponible|no sabemos si se movió la tarjeta|no pudo leer la respuesta del movimiento|ya no puede mover tarjetas|esa tarea ya no existe)$"
)]
fn board_move_notice(world: &mut UiWorld, words: String) {
    let expected = match words.as_str() {
        "alguien movió la tarjeta" => CardMoveNotice::ChangedMeanwhile,
        "no caben más tarjetas en ese hueco" => CardMoveNotice::RankExhausted,
        "esa columna ya no está disponible" => CardMoveNotice::StatusGone,
        "no pudo leer la respuesta del movimiento" => CardMoveNotice::OutcomeUnknown,
        "ya no puede mover tarjetas" => CardMoveNotice::NotAllowed,
        "esa tarea ya no existe" => CardMoveNotice::IssueGone,
        _ => CardMoveNotice::Unreachable,
    };
    assert_eq!(board(world).card_move_notice(), Some(expected));
}

#[then("el tablero no avisa de nada sobre las tarjetas")]
fn no_card_notice(world: &mut UiWorld) {
    assert_eq!(board(world).card_move_notice(), None);
}

// ---------- «Subir» and «Bajar» in the panel ----------

#[when(regex = r"^pulsa «(Subir|Bajar)» en el panel$")]
async fn presses_up_or_down(world: &mut UiWorld, button: String) {
    let msg = if button == "Subir" {
        Msg::MoveUpPressed
    } else {
        Msg::MoveDownPressed
    };
    world.send(msg).await;
}

#[then(regex = r"^«(Subir|Bajar)» (está|no está) disponible en el panel$")]
fn up_or_down_available(world: &mut UiWorld, button: String, words: String) {
    let available = if button == "Subir" {
        page(world).can_move_up()
    } else {
        page(world).can_move_down()
    };
    assert_eq!(available, words == "está");
}

#[then("el panel avisa de que no caben más tarjetas en ese hueco")]
fn panel_rank_exhausted(world: &mut UiWorld) {
    let notice = board(world)
        .panel()
        .expect("the panel of an issue is not open")
        .move_notice();
    assert_eq!(notice, Some(IssueMoveNotice::RankExhausted));
}
