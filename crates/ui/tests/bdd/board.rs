//! Step definitions of the board of a project, where its admin configures
//! the workflow (E5-1, D39).

use ceiba_ui::gateway::{BoardStatus, GatewayError, StatusGroup, StatusId, WorkflowChange};
use ceiba_ui::screens::board::{Board, BoardNotice, StatusNameError};
use ceiba_ui::screens::project::{ProjectPage, ProjectTab, ProjectView};
use ceiba_ui::{Msg, Route, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, template_workflow};

// ---------- reading the screen ----------

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

pub(crate) fn board(world: &UiWorld) -> &Board {
    page(world).board()
}

fn group(words: &str) -> StatusGroup {
    match words {
        "por hacer" => StatusGroup::ToDo,
        "en curso" => StatusGroup::InProgress,
        "hecho" => StatusGroup::Done,
        other => panic!("unknown group {other:?}"),
    }
}

/// Every quoted text of a list such as `"A", "B" y "C"`, in order.
fn quoted(list: &str) -> Vec<String> {
    list.split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, text)| text.to_owned())
        .collect()
}

/// The status with that name; one alone in its column is named like it.
fn column<'a>(world: &'a UiWorld, name: &str) -> &'a BoardStatus {
    board(world)
        .statuses()
        .iter()
        .find(|column| column.name == name)
        .unwrap_or_else(|| panic!("no column {name:?} on the board"))
}

fn id(world: &UiWorld, name: &str) -> StatusId {
    column(world, name).id.clone()
}

/// The names of the columns, as the person sees them.
fn names(world: &UiWorld) -> Vec<String> {
    board(world)
        .columns()
        .iter()
        .map(|column| column.name().to_owned())
        .collect()
}

/// Any status of the column with that name: what addresses it (D98).
fn column_key(world: &UiWorld, name: &str) -> StatusId {
    board(world)
        .columns()
        .iter()
        .find(|column| column.name() == name)
        .unwrap_or_else(|| panic!("no column {name:?} on the board"))
        .id()
        .clone()
}

/// The name of a status in the server, to read the requests.
fn server_name(world: &UiWorld, key: &str, status: &StatusId) -> String {
    world.server.with_project(key, |project| {
        project
            .workflow
            .as_ref()
            .and_then(|workflow| workflow.statuses.iter().find(|column| column.id == *status))
            .map(|column| column.name.clone())
            .unwrap_or_else(|| panic!("no status {status:?}"))
    })
}

fn last_change(world: &UiWorld) -> WorkflowChange {
    world
        .server
        .workflow_changes
        .borrow()
        .last()
        .cloned()
        .expect("no change of the workflow was asked for")
}

/// The only project of the scenarios with a board.
const KEY: &str = "PC";

// ---------- the system ----------

#[given(regex = r#"^que el flujo del proyecto "([^"]*)" tiene estas columnas:$"#)]
fn workflow_columns(world: &mut UiWorld, key: String, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let mut workflow = template_workflow(&world.server, ceiba_ui::Language::Spanish);
    workflow.statuses = rows
        .iter()
        .skip(1)
        .map(|row| BoardStatus {
            id: StatusId(world.server.new_id()),
            name: row[0].clone(),
            group: group(&row[1]),
            retiring: false,
        })
        .collect();
    workflow.default_done = workflow
        .statuses
        .iter()
        .find(|column| column.group == StatusGroup::Done)
        .map(|column| column.id.clone())
        .expect("a done column");
    world
        .server
        .with_project(&key, |project| project.workflow = Some(workflow));
}

#[given(regex = r#"^que el estado hecho por defecto del proyecto "([^"]*)" es "([^"]*)"$"#)]
fn default_done_is(world: &mut UiWorld, key: String, name: String) {
    world.server.with_project(&key, |project| {
        let workflow = project.workflow.as_mut().expect("a workflow");
        let done = workflow
            .statuses
            .iter()
            .find(|column| column.name == name)
            .map(|column| column.id.clone())
            .expect("the status");
        workflow.default_done = done;
    });
}

#[given(
    regex = r#"^que el flujo del proyecto "([^"]*)" también tiene la columna "([^"]*)" del grupo (por hacer|en curso|hecho)$"#
)]
fn also_column(world: &mut UiWorld, key: String, name: String, words: String) {
    let id = StatusId(world.server.new_id());
    world.server.with_project(&key, |project| {
        project
            .workflow
            .as_mut()
            .expect("a workflow")
            .statuses
            .push(BoardStatus {
                id,
                name,
                group: group(&words),
                retiring: false,
            });
    });
}

#[given(regex = r#"^que el flujo del proyecto "([^"]*)" todavía no está preparado$"#)]
fn not_prepared(world: &mut UiWorld, key: String) {
    world
        .server
        .with_project(&key, |project| project.workflow = None);
}

#[when(regex = r#"^el flujo del proyecto "([^"]*)" ya está preparado$"#)]
fn now_prepared(world: &mut UiWorld, key: String) {
    let workflow = template_workflow(&world.server, ceiba_ui::Language::Spanish);
    world
        .server
        .with_project(&key, |project| project.workflow = Some(workflow));
}

#[when("pasa un momento")]
async fn a_moment(world: &mut UiWorld) {
    world.pass_time().await;
}

#[given(expr = "que el servidor rechaza el siguiente cambio del flujo con {string}")]
fn refuses_next_change(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::ChangeWorkflow, crate::support::refusal(code));
}

#[given("que el servidor tarda en responder los cambios del flujo")]
fn slow_changes(world: &mut UiWorld) {
    world.slow = true;
}

#[given("que se pierde la respuesta al siguiente cambio del flujo")]
fn change_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::ChangeWorkflow);
}

#[given("que el servidor no responde a la siguiente lectura del tablero")]
#[when("el servidor no responde a la siguiente lectura del tablero")]
fn board_read_unreachable(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::Workflow, GatewayError::Unreachable);
}

#[given("que el servidor no responde a la siguiente lectura de los miembros del proyecto")]
fn members_read_unreachable(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::ListProjectMembers, GatewayError::Unreachable);
}

#[when("el servidor tarda en responder la lectura del tablero")]
fn slow_board_read(world: &mut UiWorld) {
    world.slow_reads = true;
}

#[then("el tablero espera su lectura y no deja cambiarlo")]
fn board_waits_for_read(world: &mut UiWorld) {
    assert!(board(world).is_saving());
}

#[when(regex = r#"^otra persona mueve en el servidor la columna "([^"]*)" antes de "([^"]*)"$"#)]
fn someone_moves(world: &mut UiWorld, name: String, before: String) {
    world.server.with_project(KEY, |project| {
        let statuses = &mut project.workflow.as_mut().expect("a workflow").statuses;
        let from = statuses
            .iter()
            .position(|column| column.name == name)
            .expect("the column");
        let moved = statuses.remove(from);
        let to = statuses
            .iter()
            .position(|column| column.name == before)
            .expect("the column before");
        statuses.insert(to, moved);
    });
}

#[when(
    regex = r#"^otra persona añade en el servidor la columna "([^"]*)" por hacer delante de "([^"]*)"$"#
)]
fn someone_adds(world: &mut UiWorld, name: String, before: String) {
    let id = StatusId(world.server.new_id());
    world.server.with_project(KEY, |project| {
        let statuses = &mut project.workflow.as_mut().expect("a workflow").statuses;
        let to = statuses
            .iter()
            .position(|column| column.name == before)
            .expect("the column before");
        statuses.insert(
            to,
            BoardStatus {
                id,
                name,
                group: StatusGroup::ToDo,
                retiring: false,
            },
        );
    });
}

#[when(regex = r#"^otra persona renombra en el servidor la columna "([^"]*)" como "([^"]*)"$"#)]
fn someone_renames(world: &mut UiWorld, name: String, new_name: String) {
    world.server.with_project(KEY, |project| {
        let statuses = &mut project.workflow.as_mut().expect("a workflow").statuses;
        let column = statuses
            .iter_mut()
            .find(|column| column.name == name)
            .expect("the column");
        column.name = new_name;
    });
}

#[then("el tablero ofrece volver a pedirse")]
fn board_offers_retry(world: &mut UiWorld) {
    assert!(board(world).can_retry());
}

#[then("el tablero ya no ofrece volver a pedirse")]
fn board_offers_no_retry(world: &mut UiWorld) {
    assert!(!board(world).can_retry());
}

#[given("que el servidor no responde al siguiente cambio del flujo")]
fn change_unreachable(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::ChangeWorkflow, GatewayError::Unreachable);
}

// ---------- tabs ----------

#[when(regex = r"^pulsa la pestaña «(Tablero|Backlog|Cronograma|Miembros|Sprints)»$")]
async fn press_tab(world: &mut UiWorld, tab: String) {
    let project = page(world).project().id.clone();
    let route = match tab.as_str() {
        "Tablero" => Route::Project(project),
        "Backlog" => Route::ProjectBacklog(project),
        "Cronograma" => Route::ProjectTimeline(project),
        "Sprints" => Route::ProjectSprints(project),
        _ => Route::ProjectMembers(project),
    };
    world.send(Msg::Navigate(route)).await;
}

#[then(regex = r"^ve la pestaña «(Tablero|Miembros)» del proyecto$")]
fn sees_tab(world: &mut UiWorld, tab: String) {
    let expected = if tab == "Tablero" {
        ProjectTab::Board
    } else {
        ProjectTab::Members
    };
    assert_eq!(page(world).tab(), expected);
    let project = page(world).project().id.clone();
    let route = match expected {
        ProjectTab::Board => Route::Project(project),
        ProjectTab::Backlog => Route::ProjectBacklog(project),
        ProjectTab::List => Route::ProjectListView(project),
        ProjectTab::Timeline => Route::ProjectTimeline(project),
        ProjectTab::Sprints => Route::ProjectSprints(project),
        ProjectTab::Versions => Route::ProjectVersions(project),
        ProjectTab::Members => Route::ProjectMembers(project),
        ProjectTab::Activity => Route::ProjectActivity(project),
        ProjectTab::Reports => Route::ProjectReports(project),
        ProjectTab::GitHub => Route::ProjectGitHub(project),
        ProjectTab::Ai => Route::ProjectAi(project),
        ProjectTab::Plugins => Route::ProjectPlugins(project),
    };
    assert_eq!(world.app().route(), &route);
}

// ---------- the columns ----------

#[then(regex = r"^ve el tablero con las columnas (.+)$")]
fn sees_columns(world: &mut UiWorld, list: String) {
    assert_eq!(page(world).tab(), ProjectTab::Board);
    assert_eq!(names(world), quoted(&list));
}

#[then(regex = r#"^la columna "([^"]*)" es del grupo (por hacer|en curso|hecho)$"#)]
fn column_group(world: &mut UiWorld, name: String, words: String) {
    assert_eq!(column(world, &name).group, group(&words));
}

#[then(regex = r#"^la columna "([^"]*)" (lleva|no lleva) la marca de hecho por defecto$"#)]
fn default_mark(world: &mut UiWorld, name: String, carries: String) {
    let status = id(world, &name);
    assert_eq!(board(world).is_default_done(&status), carries == "lleva");
}

#[then("no puede mover, renombrar ni quitar columnas")]
fn cannot_configure(world: &mut UiWorld) {
    assert!(!page(world).configures());
}

#[then("no ve la columna «Añadir estado»")]
fn no_add_column(world: &mut UiWorld) {
    assert!(!page(world).configures());
    assert!(board(world).adding().is_none());
}

#[then("ve el aviso de que el tablero se está preparando")]
fn sees_preparing(world: &mut UiWorld) {
    assert!(matches!(
        board(world).notice(),
        Some(BoardNotice::Preparing { .. })
    ));
}

#[then("no ve ningún aviso en el tablero")]
fn no_board_notice(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), None);
}

// ---------- adding ----------

#[when("pulsa «Añadir estado»")]
async fn press_add_status(world: &mut UiWorld) {
    world.send(Msg::AddStatusPressed).await;
}

#[then(
    regex = r"^ve el formulario del estado nuevo con el grupo (por hacer|en curso|hecho) elegido$"
)]
fn sees_new_status(world: &mut UiWorld, words: String) {
    let form = board(world).adding().expect("the form of the new status");
    assert_eq!(form.group(), group(&words));
    assert_eq!(form.name(), "");
}

#[when(expr = "escribe el nombre {string} para el estado nuevo")]
async fn types_new_name(world: &mut UiWorld, name: String) {
    world.send(Msg::NewStatusNameTyped(name)).await;
}

#[when(regex = r"^elige el grupo (por hacer|en curso|hecho) para el estado nuevo$")]
async fn chooses_new_group(world: &mut UiWorld, words: String) {
    world.send(Msg::NewStatusGroupChosen(group(&words))).await;
}

#[when("pulsa «Añadir» en el estado nuevo")]
async fn submits_new_status(world: &mut UiWorld) {
    world.send(Msg::NewStatusSubmitted).await;
}

#[when("cancela el estado nuevo")]
async fn cancels_new_status(world: &mut UiWorld) {
    world.send(Msg::NewStatusCancelled).await;
}

#[then(regex = r#"^se pide añadir el estado "([^"]*)" en el grupo (por hacer|en curso|hecho)$"#)]
fn asked_to_add(world: &mut UiWorld, name: String, words: String) {
    assert_eq!(
        last_change(world),
        WorkflowChange::Add {
            name,
            group: group(&words),
        }
    );
}

#[then("el formulario del estado nuevo sigue abierto y vacío, para añadir otro")]
fn form_stays_open(world: &mut UiWorld) {
    let form = board(world).adding().expect("the form of the new status");
    assert_eq!(form.name(), "");
    assert_eq!(form.error(), None);
    assert!(!form.is_sending());
}

#[then("ve la columna «Añadir estado» cerrada")]
fn add_column_closed(world: &mut UiWorld) {
    assert!(page(world).configures());
    assert!(board(world).adding().is_none());
}

#[then("no se envía ninguna petición para cambiar el flujo")]
fn no_change_asked(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ChangeWorkflow), 0);
}

fn name_error(words: &str) -> StatusNameError {
    match words {
        "que falta" => StatusNameError::Missing,
        "que ya hay un estado con ese nombre" => StatusNameError::Taken,
        "que el nombre es demasiado largo" => StatusNameError::TooLong,
        other => panic!("unknown notice {other:?}"),
    }
}

#[then(regex = r"^ve bajo el nombre del estado nuevo el aviso de (.+)$")]
fn new_name_error(world: &mut UiWorld, words: String) {
    let form = board(world).adding().expect("the form of the new status");
    assert_eq!(form.error(), Some(name_error(&words)));
}

#[then(expr = "el formulario del estado nuevo conserva el nombre {string}")]
fn keeps_new_name(world: &mut UiWorld, name: String) {
    let form = board(world).adding().expect("the form of the new status");
    assert_eq!(form.name(), name);
}

#[then("el estado nuevo se está añadiendo")]
fn new_status_sending(world: &mut UiWorld) {
    let form = board(world).adding().expect("the form of the new status");
    assert!(form.is_sending());
}

#[then("se envió una sola petición para cambiar el flujo")]
fn one_change_sent(world: &mut UiWorld) {
    let sent = world.server.count(Call::ChangeWorkflow)
        + world
            .held
            .iter()
            .filter(|command| matches!(command, ceiba_ui::Command::ChangeWorkflow(..)))
            .count();
    assert_eq!(sent, 1);
}

#[then(regex = r"^se enviaron (\d+) peticiones para cambiar el flujo$")]
fn changes_sent(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::ChangeWorkflow), times);
}

// ---------- the menu of a column ----------

#[when(expr = "abre el menú de la columna {string}")]
async fn opens_menu(world: &mut UiWorld, name: String) {
    let status = id(world, &name);
    world.send(Msg::ColumnMenuOpened(status)).await;
}

async fn from_menu(world: &mut UiWorld, name: &str, msg: impl FnOnce(StatusId) -> Msg) {
    let status = id(world, name);
    world.send(Msg::ColumnMenuOpened(status.clone())).await;
    assert_eq!(board(world).menu(), Some(&status), "the menu did not open");
    world.send(msg(status)).await;
}

#[when(expr = "elige «Renombrar» en el menú de la columna {string}")]
async fn menu_rename(world: &mut UiWorld, name: String) {
    from_menu(world, &name, Msg::RenamePressed).await;
}

#[when(expr = "elige «Mover a la derecha» en el menú de la columna {string}")]
async fn menu_right(world: &mut UiWorld, name: String) {
    from_menu(world, &name, Msg::MoveRightPressed).await;
}

#[when(expr = "elige «Mover a la izquierda» en el menú de la columna {string}")]
async fn menu_left(world: &mut UiWorld, name: String) {
    from_menu(world, &name, Msg::MoveLeftPressed).await;
}

#[when(regex = r#"^elige el grupo (por hacer|en curso|hecho) en el menú de la columna "([^"]*)"$"#)]
async fn menu_group(world: &mut UiWorld, words: String, name: String) {
    let chosen = group(&words);
    from_menu(world, &name, |status| Msg::GroupChosen(status, chosen)).await;
}

#[when(expr = "elige «Marcar como hecho por defecto» en el menú de la columna {string}")]
async fn menu_default(world: &mut UiWorld, name: String) {
    from_menu(world, &name, Msg::MakeDefaultDonePressed).await;
}

#[when(expr = "elige «Quitar» en el menú de la columna {string}")]
async fn menu_remove(world: &mut UiWorld, name: String) {
    from_menu(world, &name, Msg::RemoveColumnPressed).await;
}

fn menu_column(world: &UiWorld) -> StatusId {
    board(world).menu().cloned().expect("no menu is open")
}

#[then(regex = r"^«Mover a la (izquierda|derecha)» no está disponible$")]
fn move_unavailable(world: &mut UiWorld, side: String) {
    let status = menu_column(world);
    let available = if side == "izquierda" {
        board(world).can_move_left(&status)
    } else {
        board(world).can_move_right(&status)
    };
    assert!(!available);
}

#[then(regex = r"^(no ve|ve) «Marcar como hecho por defecto» en el menú$")]
fn default_offered(world: &mut UiWorld, sees: String) {
    let status = menu_column(world);
    assert_eq!(board(world).offers_default_done(&status), sees == "ve");
}

#[then("«Quitar» no está disponible porque es el estado hecho por defecto")]
fn remove_unavailable(world: &mut UiWorld) {
    let status = menu_column(world);
    assert!(board(world).is_default_done(&status));
    assert!(!board(world).can_remove(&status));
}

// ---------- renaming ----------

#[then(expr = "la cabecera de la columna {string} muestra su nombre para editarlo")]
fn renaming_shows_name(world: &mut UiWorld, name: String) {
    let status = id(world, &name);
    let renaming = board(world).renaming().expect("no column is being renamed");
    assert_eq!(renaming.status(), &status);
    assert_eq!(renaming.name(), name);
}

#[when(expr = "escribe {string} como nuevo nombre")]
async fn types_rename(world: &mut UiWorld, name: String) {
    world.send(Msg::RenameTyped(name)).await;
}

#[when("guarda el nombre")]
async fn saves_name(world: &mut UiWorld) {
    world.send(Msg::RenameSaved).await;
}

#[when("cancela el nombre")]
async fn cancels_name(world: &mut UiWorld) {
    world.send(Msg::RenameCancelled).await;
}

#[then(expr = "se pide renombrar {string} a {string}")]
fn asked_to_rename(world: &mut UiWorld, from: String, to: String) {
    let WorkflowChange::Rename { status, name } = last_change(world) else {
        panic!("the last change is not a rename");
    };
    assert_eq!(name, to);
    // Renamed in the server already: its id names it.
    let _ = from;
    assert_eq!(server_name(world, KEY, &status), to);
}

#[then(expr = "la cabecera de la columna {string} ya no está en edición")]
fn not_renaming(world: &mut UiWorld, name: String) {
    let _ = id(world, &name);
    assert!(board(world).renaming().is_none());
}

#[then(
    expr = "la cabecera de la columna {string} sigue en edición con el aviso de que ya hay un estado con ese nombre"
)]
fn renaming_taken(world: &mut UiWorld, name: String) {
    let status = id(world, &name);
    let renaming = board(world).renaming().expect("no column is being renamed");
    assert_eq!(renaming.status(), &status);
    assert_eq!(renaming.error(), Some(StatusNameError::Taken));
}

// ---------- moving ----------

#[when(expr = "arrastra la columna {string} antes de {string}")]
async fn drags(world: &mut UiWorld, name: String, before: String) {
    let status = column_key(world, &name);
    let before = column_key(world, &before);
    world
        .send(Msg::ColumnDropped {
            status,
            before: Some(before),
        })
        .await;
}

#[then(regex = r"^se pide ordenar las columnas así: (.+)$")]
fn asked_to_reorder(world: &mut UiWorld, list: String) {
    let WorkflowChange::Reorder(order) = last_change(world) else {
        panic!("the last change is not an order");
    };
    let asked: Vec<String> = order
        .iter()
        .map(|status| server_name(world, KEY, status))
        .collect();
    assert_eq!(asked, quoted(&list));
}

#[then("ve el aviso de que alguien cambió el tablero mientras tanto")]
fn board_changed_meanwhile(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), Some(BoardNotice::ChangedMeanwhile));
}

#[then("el tablero se vuelve a pedir")]
fn board_asked_again(world: &mut UiWorld) {
    assert!(world.server.count(Call::Workflow) >= 2);
}

#[then(regex = r"^el tablero se ha pedido (\d+) (?:vez|veces)$")]
fn board_asked_times(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::Workflow), times);
}

// ---------- group and default done ----------

#[then(regex = r#"^se pide pasar "([^"]*)" al grupo (por hacer|en curso|hecho)$"#)]
fn asked_to_regroup(world: &mut UiWorld, name: String, words: String) {
    let WorkflowChange::Regroup { status, group: to } = last_change(world) else {
        panic!("the last change is not a group");
    };
    assert_eq!(server_name(world, KEY, &status), name);
    assert_eq!(to, group(&words));
}

#[then("ve el aviso de que el grupo se quedaría sin columnas")]
fn group_left_empty(world: &mut UiWorld) {
    assert!(matches!(
        board(world).notice(),
        Some(BoardNotice::GroupLeftEmpty(_))
    ));
}

#[then(expr = "se pide marcar {string} como hecho por defecto")]
fn asked_default(world: &mut UiWorld, name: String) {
    let WorkflowChange::MakeDefaultDone(status) = last_change(world) else {
        panic!("the last change is not a default done status");
    };
    assert_eq!(server_name(world, KEY, &status), name);
}

// ---------- removing ----------

#[then(expr = "ve el modal para quitar la columna {string}")]
fn sees_remove(world: &mut UiWorld, name: String) {
    let removing = board(world).removing().expect("no column is being removed");
    assert_eq!(removing.name(), name);
}

#[when("confirma quitarla")]
async fn confirms_remove(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[when("cancela el modal")]
async fn cancels_modal(world: &mut UiWorld) {
    world.send(Msg::DialogClosed).await;
}

#[then(expr = "se pide quitar {string}")]
fn asked_to_remove(world: &mut UiWorld, name: String) {
    let WorkflowChange::Remove(status) = last_change(world) else {
        panic!("the last change is not a removal");
    };
    // Gone from the server: its name is the one shown before.
    let _ = status;
    assert!(!names(world).contains(&name));
}

// ---------- when something changes underneath ----------

#[then("ve el aviso de que su papel ya no le deja hacer esto")]
fn role_notice(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), Some(BoardNotice::NotAllowed));
}

#[then("el proyecto se vuelve a pedir")]
fn project_asked_again(world: &mut UiWorld) {
    assert!(world.server.count(Call::OpenProject) >= 2);
}

#[then("ve el aviso de que no pudo hablar con el servidor")]
fn unreachable_notice(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), Some(BoardNotice::Unreachable));
}

// ---------- a column being removed (E4-1, D42) ----------

fn server_status(world: &UiWorld, key: &str, name: &str) -> StatusId {
    world.server.with_project(key, |project| {
        project
            .workflow
            .as_ref()
            .expect("a workflow")
            .statuses
            .iter()
            .find(|column| column.name == name)
            .map(|column| column.id.clone())
            .unwrap_or_else(|| panic!("no status {name:?}"))
    })
}

#[given(regex = r#"^que el estado "([^"]*)" del proyecto "([^"]*)" se está retirando$"#)]
fn retiring_on_server(world: &mut UiWorld, name: String, key: String) {
    world.server.with_project(&key, |project| {
        let workflow = project.workflow.as_mut().expect("a workflow");
        let column = workflow
            .statuses
            .iter_mut()
            .find(|column| column.name == name)
            .expect("the status");
        column.retiring = true;
    });
}

#[given(regex = r#"^que el servidor responde que el estado "([^"]*)" tiene tareas al quitarlo$"#)]
fn has_issues_on_server(world: &mut UiWorld, name: String) {
    let status = server_status(world, KEY, &name);
    world.server.statuses_with_issues.borrow_mut().push(status);
}

#[given(
    regex = r#"^que el servidor responde que el estado "([^"]*)" se está retirando al renombrarlo$"#
)]
fn retiring_meanwhile(world: &mut UiWorld, name: String) {
    let status = server_status(world, KEY, &name);
    *world.server.retiring_before_next_change.borrow_mut() = Some(status);
}

#[when(regex = r#"^el servidor termina de quitar el estado "([^"]*)" del proyecto "([^"]*)"$"#)]
fn server_ends_removal(world: &mut UiWorld, name: String, key: String) {
    world.server.with_project(&key, |project| {
        let workflow = project.workflow.as_mut().expect("a workflow");
        workflow.statuses.retain(|column| column.name != name);
    });
}

#[when("pasan seis momentos")]
async fn six_moments(world: &mut UiWorld) {
    for _ in 0..6 {
        world.pass_time().await;
    }
}

#[then(regex = r#"^la columna "([^"]*)" (lleva|no lleva) la etiqueta «Retirándose»$"#)]
fn retiring_label(world: &mut UiWorld, name: String, carries: String) {
    assert_eq!(column(world, &name).retiring, carries == "lleva");
}

#[then("el menú solo ofrece «Terminar de quitar»")]
fn only_finish(world: &mut UiWorld) {
    let status = menu_column(world);
    let board = board(world);
    assert!(board.can_finish_removal(&status));
    assert!(!board.can_rename(&status));
    assert!(!board.can_regroup(&status));
    assert!(!board.can_move_left(&status));
    assert!(!board.can_move_right(&status));
    assert!(!board.offers_default_done(&status));
    assert!(!board.can_remove(&status));
}

#[then(expr = "la columna {string} no se puede arrastrar")]
fn not_draggable(world: &mut UiWorld, name: String) {
    let status = id(world, &name);
    assert!(!board(world).can_drag(&status));
}

#[when(expr = "elige «Terminar de quitar» en el menú de la columna {string}")]
async fn menu_finish(world: &mut UiWorld, name: String) {
    world.finishing = Some(id(world, &name));
    from_menu(world, &name, Msg::FinishRemovalPressed).await;
}

#[when("llegan las respuestas del servidor")]
async fn answers_arrive(world: &mut UiWorld) {
    world.release().await;
}

#[then("ninguna columna se está renombrando")]
fn nobody_renaming(world: &mut UiWorld) {
    assert!(board(world).renaming().is_none());
}

#[then(expr = "se pidió al servidor quitar el estado {string}")]
fn asked_to_finish_removal(world: &mut UiWorld, _name: String) {
    // The column chosen, kept before the action: the server may have
    // removed it since.
    let status = world.finishing.clone().expect("no removal was finished");
    assert_eq!(last_change(world), WorkflowChange::Remove(status));
    assert!(board(world).removing().is_none(), "no modal for finishing");
}

#[then("ve el aviso de que la columna todavía tiene tareas")]
fn sees_has_issues(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), Some(BoardNotice::HasIssues));
}

#[then("ve el aviso de que el estado se está quitando")]
fn sees_retiring(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), Some(BoardNotice::Retiring));
}
