//! Step definitions of choosing between the sprint board and the continuous
//! one, and of what the continuous one hides (E5-3, D100).

use ceiba_ui::gateway::{BoardIssue, BoardMode, SprintState, WorkflowChange};
use ceiba_ui::screens::board::{Board, BoardNotice};
use ceiba_ui::screens::project::{ProjectPage, ProjectTab, ProjectView, SprintLabel};
use ceiba_ui::screens::sprints::SprintStartNotice;
use ceiba_ui::screens::timeline::Day;
use ceiba_ui::{Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::sprints::add_active_sprint;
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

fn sprint_named(world: &UiWorld, name: &str) -> String {
    world.server.with_project("PC", |project| {
        project
            .sprints
            .iter()
            .find(|sprint| sprint.name == name)
            .unwrap_or_else(|| panic!("no sprint {name:?}"))
            .id
            .clone()
    })
}

// ---------- the server ----------

/// Also what another person does while the page is open.
#[given(expr = "que el proyecto {string} usa el tablero continuo")]
#[when(expr = "el proyecto {string} usa el tablero continuo")]
fn continuous(world: &mut UiWorld, key: String) {
    world.server.with_project(&key, |project| {
        let workflow = project.workflow.as_mut().expect("a workflow");
        workflow.mode = BoardMode::Kanban;
    });
}

#[when(expr = "otra persona inicia en el servidor el sprint {string} del proyecto {string}")]
fn another_starts(world: &mut UiWorld, name: String, key: String) {
    add_active_sprint(&world.server, &key, name);
}

#[given("que el servidor falla una vez al dar el flujo")]
fn workflow_fails(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::Workflow, crate::support::refusal("internal"));
}

#[given("que se pierde la respuesta al siguiente orden de una fila")]
fn rank_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::RankIssue);
}

// ---------- the line and its dialog ----------

fn shown_mode(world: &UiWorld) -> BoardMode {
    page(world).board_mode().expect("the mode is not read yet")
}

#[then("el tablero es por sprints")]
fn by_sprints(world: &mut UiWorld) {
    assert_eq!(shown_mode(world), BoardMode::Sprint);
}

#[then("el tablero es continuo")]
fn is_continuous(world: &mut UiWorld) {
    assert_eq!(shown_mode(world), BoardMode::Kanban);
}

#[then("ve «Cambiar» junto al tipo de tablero")]
fn offers_change(world: &mut UiWorld) {
    assert!(page(world).configures() && board(world).mode().is_some());
}

#[then("no ve «Cambiar» junto al tipo de tablero")]
async fn no_change(world: &mut UiWorld) {
    assert!(!page(world).configures());
    // Nor would pressing it open anything.
    world.send(Msg::BoardModePressed).await;
    assert!(board(world).changing_mode().is_none());
}

#[when("pulsa «Cambiar» junto al tipo de tablero")]
async fn press_change(world: &mut UiWorld) {
    world.send(Msg::BoardModePressed).await;
}

#[when("confirma el cambio de tablero")]
async fn confirm(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[when("cierra la ventana del tipo de tablero")]
async fn close(world: &mut UiWorld) {
    world.send(Msg::DialogClosed).await;
}

#[then("la ventana del tipo de tablero se cierra")]
fn closed(world: &mut UiWorld) {
    assert!(board(world).changing_mode().is_none());
}

fn asks(world: &UiWorld, to: BoardMode) {
    let changing = board(world).changing_mode().expect("the dialog");
    assert_eq!(changing.to(), to);
}

#[then("la ventana pregunta si pasar a un tablero continuo")]
fn asks_continuous(world: &mut UiWorld) {
    asks(world, BoardMode::Kanban);
}

#[then("la ventana pregunta si volver al tablero por sprints")]
fn asks_sprints(world: &mut UiWorld) {
    asks(world, BoardMode::Sprint);
}

#[then(expr = "la ventana dice que antes hay que cerrar {string}")]
fn blocked_by(world: &mut UiWorld, name: String) {
    assert_eq!(board(world).blocking_sprints(), Some(vec![name.as_str()]));
}

#[then("la ventana ofrece confirmar")]
fn may_confirm(world: &mut UiWorld) {
    assert_eq!(board(world).blocking_sprints(), None);
    let changing = board(world).changing_mode().expect("the dialog");
    assert!(!changing.is_sending());
}

fn asked_for(world: &UiWorld, mode: BoardMode) {
    assert_eq!(
        *world.server.workflow_changes.borrow(),
        [WorkflowChange::SetMode(mode)]
    );
}

#[then("se pide pasar el tablero a continuo")]
fn asked_continuous(world: &mut UiWorld) {
    asked_for(world, BoardMode::Kanban);
}

#[then("se pide pasar el tablero a sprints")]
fn asked_sprints(world: &mut UiWorld) {
    asked_for(world, BoardMode::Sprint);
}

#[then("no se pidió cambiar el flujo")]
fn nothing_changed(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ChangeWorkflow), 0);
}

#[then("se envió un solo cambio del flujo")]
fn one_change(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ChangeWorkflow), 1);
}

#[then("el tablero no avisa de nada")]
fn no_notice(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), None);
}

#[then("el tablero avisa de que no hubo respuesta")]
fn unreachable(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), Some(BoardNotice::Unreachable));
}

// ---------- what a continuous board hides ----------

#[then("ve la pestaña «Sprints» del proyecto")]
fn sprints_tab(world: &mut UiWorld) {
    assert!(page(world).shows_sprints());
}

#[then("no ve la pestaña «Sprints» del proyecto")]
fn no_sprints_tab(world: &mut UiWorld) {
    assert!(!page(world).shows_sprints());
}

#[then(expr = "la tarjeta {string} dice el sprint {string}")]
fn card_says(world: &mut UiWorld, key: String, name: String) {
    let page = page(world);
    let sprint = page.shown_sprint_of(issue(world, &key)).expect("a sprint");
    assert_eq!(page.sprint_label(sprint), SprintLabel::Listed(&name));
}

#[then(expr = "la tarjeta {string} no dice ningún sprint")]
#[then(expr = "el panel no dice el sprint de {string}")]
fn says_no_sprint(world: &mut UiWorld, key: String) {
    assert_eq!(page(world).shown_sprint_of(issue(world, &key)), None);
}

#[then(expr = "en el servidor la tarea {string} sigue en el sprint {string}")]
fn still_in_sprint(world: &mut UiWorld, key: String, name: String) {
    let sprint = sprint_named(world, &name);
    let stored = world.server.with_project("PC", |project| {
        let issue = project.issues.iter().find(|issue| issue.key == key);
        issue.expect("the issue").sprint.clone()
    });
    assert_eq!(stored, Some(sprint));
}

#[then(expr = "el formulario no ofrece sprint para {string}")]
fn no_sprint_field(world: &mut UiWorld, key: String) {
    assert!(!page(world).offers_sprint(issue(world, &key)));
}

#[then("no se ofrecen sprints para las tareas")]
fn no_bulk_sprint(world: &mut UiWorld) {
    assert!(!page(world).shows_sprints());
}

#[then(expr = "la lista sigue sabiendo el sprint {string}")]
fn list_knows(world: &mut UiWorld, name: String) {
    let sprint = sprint_named(world, &name);
    assert_eq!(
        page(world).sprint_label(&sprint),
        SprintLabel::Listed(&name)
    );
}

#[then(regex = r#"^el tablero enseña las tarjetas "([^"]*)", "([^"]*)" y "([^"]*)"$"#)]
fn shows_cards(world: &mut UiWorld, one: String, two: String, three: String) {
    let board = board(world);
    let mut shown: Vec<&str> = board
        .statuses()
        .iter()
        .flat_map(|status| board.issues_in(&status.id))
        .map(|issue| issue.key.as_str())
        .collect();
    shown.sort_unstable();
    assert_eq!(shown, [one, two, three]);
}

#[then("el tablero no ofrece elegir sprint")]
fn no_scope(world: &mut UiWorld) {
    assert!(board(world).active_sprints().is_empty());
    assert_eq!(board(world).active_sprint(), None);
}

// ---------- the timeline ----------

#[then("el cronograma no dibuja sprints")]
fn no_bands(world: &mut UiWorld) {
    assert!(page(world).timeline_sprints().is_empty());
}

#[then(expr = "el cronograma dibuja el sprint {string}")]
fn band(world: &mut UiWorld, name: String) {
    let drawn = page(world).timeline_sprints();
    assert!(drawn.iter().any(|sprint| sprint.name == name));
    assert!(
        drawn
            .iter()
            .all(|sprint| sprint.state == SprintState::Planned)
    );
}

fn has_bar(world: &UiWorld, key: &str) -> bool {
    let rows = page(world).timeline_rows().expect("the timeline");
    let row = rows.iter().find(|row| row.issue.key == key);
    row.expect("the row").bar.is_some()
}

#[then(expr = "la tarea {string} tiene barra en el cronograma")]
fn barred(world: &mut UiWorld, key: String) {
    assert!(has_bar(world, &key));
}

#[then(expr = "la tarea {string} no tiene barra en el cronograma")]
fn not_barred(world: &mut UiWorld, key: String) {
    assert!(!has_bar(world, &key));
}

#[then(expr = "el cronograma no llega al {string}")]
fn short_of(world: &mut UiWorld, date: String) {
    // From a day long before, the calendar only reaches further for what it
    // draws.
    let today = Day::parse("2025-06-01").expect("a day");
    let (_, last) = page(world).timeline_days(today).expect("the timeline");
    assert!(last < Day::parse(&date).expect("a day"));
}

// ---------- the backlog ----------

/// What the last order of a row said about the sprint of its neighbour.
fn neighbour_sprint(world: &UiWorld) -> Option<Option<String>> {
    let sent = world.server.rank_sprints.borrow();
    sent.last().expect("an order was asked for").clone()
}

#[then(expr = "se pide ordenar diciendo que la vecina está en el sprint {string}")]
fn said_sprint(world: &mut UiWorld, name: String) {
    let sprint = sprint_named(world, &name);
    assert_eq!(neighbour_sprint(world), Some(Some(sprint)));
}

#[then("se pide ordenar diciendo que la vecina no está en ningún sprint")]
fn said_none(world: &mut UiWorld) {
    assert_eq!(neighbour_sprint(world), Some(None));
}

#[then("se pide ordenar sin decir el sprint de la vecina")]
fn said_nothing(world: &mut UiWorld) {
    assert_eq!(neighbour_sprint(world), None);
}

#[then("las tareas no avisan de ningún movimiento")]
fn no_move_notice(world: &mut UiWorld) {
    assert_eq!(board(world).card_move_notice(), None);
}

// ---------- the sprints and the other tabs ----------

#[then("ve el aviso de que el tablero no tiene sprints")]
fn without_sprints(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_notice(),
        Some(SprintStartNotice::BoardWithoutSprints)
    );
}

#[then("la pestaña de sprints solo dice que el tablero es continuo")]
fn only_says(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::Sprints);
    assert!(!page(world).shows_sprints());
}

/// As a press on the tab does: the project stays open.
#[when("cambia a las versiones sin salir del proyecto")]
async fn to_versions(world: &mut UiWorld) {
    let project = page(world).project().id.clone();
    world
        .send(Msg::Navigate(Route::ProjectVersions(project)))
        .await;
}

#[then(regex = r"^el flujo se ha pedido (\d+) (?:vez|veces)$")]
fn workflow_asked(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::Workflow), times);
}

#[then("no espera para volver a leer nada")]
fn no_waits(world: &mut UiWorld) {
    assert!(world.waits.is_empty());
}
