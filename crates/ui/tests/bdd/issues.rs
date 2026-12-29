//! Step definitions of the issues on the board: seeing them in their
//! columns and creating them (E4-1, D44).

use ceiba_ui::gateway::{
    BoardIssue, GatewayError, IssueEdit, IssueId, IssueType, NewIssue, Placement, Priority,
    StatusId,
};
use ceiba_ui::screens::board::{
    Board, BoardNotice, IssueDeleteNotice, IssueEditError, IssueEditForm, IssueEditNotice,
    IssueFormNotice, IssueMoveNotice, IssuePanel, IssueTitleError, NewIssueForm, ParentError,
};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::{Msg, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, rank_after_last, rank_of_number};

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn board(world: &UiWorld) -> &Board {
    page(world).board()
}

fn form(world: &UiWorld) -> &NewIssueForm {
    board(world)
        .creating()
        .expect("the modal of a new issue is not open")
}

fn issue_type(words: &str) -> IssueType {
    match words {
        "épica" | "Épica" => IssueType::Epic,
        "historia" | "Historia" => IssueType::Story,
        "tarea" | "Tarea" => IssueType::Task,
        "error" | "Error" => IssueType::Bug,
        "subtarea" | "Subtarea" => IssueType::Subtask,
        other => panic!("unknown issue type {other:?}"),
    }
}

/// The issue of the board with that key.
fn issue<'a>(world: &'a UiWorld, key: &str) -> &'a BoardIssue {
    board(world)
        .issues()
        .iter()
        .find(|issue| issue.key == key)
        .unwrap_or_else(|| panic!("no issue {key:?} on the board"))
}

fn last_request(world: &UiWorld) -> NewIssue {
    world
        .server
        .issue_requests
        .borrow()
        .last()
        .cloned()
        .expect("no issue was asked to be created")
}

// ---------- the server ----------

#[given(regex = r#"^que el proyecto "([^"]*)" tiene estas tareas:$"#)]
fn project_issues(world: &mut UiWorld, key: String, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let server = &world.server;
    server.with_project(&key, |project| {
        let workflow = project.workflow.clone().expect("a workflow");
        for row in rows.iter().skip(1) {
            let number: u32 = row[0].rsplit('-').next().unwrap().parse().unwrap();
            let status: StatusId = workflow
                .statuses
                .iter()
                .find(|column| column.name == row[3])
                .map(|column| column.id.clone())
                .expect("the status");
            let parent = (!row[4].is_empty()).then(|| {
                project
                    .issues
                    .iter()
                    .find(|issue| issue.key == row[4])
                    .map(|issue| issue.id.clone())
                    .expect("the parent")
            });
            project.issues.push(BoardIssue {
                id: IssueId(format!("issue-{}", row[0])),
                key: row[0].clone(),
                number,
                issue_type: issue_type(&row[1]),
                title: row[2].clone(),
                description: None,
                status,
                parent,
                assignee: None,
                priority: None,
                points: None,
                labels: Vec::new(),
                start_date: None,
                due_date: None,
                sprint: None,
                version: None,
                blocked_by: Vec::new(),
                reporter: None,
                created_at: None,
                updated_at: None,
                revision: 1,
                rank: rank_of_number(number),
            });
            project.next_issue = number + 1;
        }
    });
}

#[when(regex = r#"^otra persona crea en el servidor la tarea "([^"]*)" en la columna "([^"]*)"$"#)]
fn someone_creates(world: &mut UiWorld, key: String, column: String) {
    let id = IssueId(world.server.new_id());
    world.server.with_project("PC", |project| {
        let status = project
            .workflow
            .as_ref()
            .expect("a workflow")
            .statuses
            .iter()
            .find(|candidate| candidate.name == column)
            .map(|candidate| candidate.id.clone())
            .expect("the column");
        let number = project.next_issue;
        project.next_issue += 1;
        project.issues.push(BoardIssue {
            id,
            key,
            number,
            issue_type: IssueType::Task,
            title: "Tarea de otra persona".to_owned(),
            description: None,
            status,
            parent: None,
            assignee: None,
            priority: None,
            points: None,
            labels: Vec::new(),
            start_date: None,
            due_date: None,
            sprint: None,
            version: None,
            blocked_by: Vec::new(),
            reporter: None,
            created_at: None,
            updated_at: None,
            revision: 1,
            rank: rank_after_last(&project.issues),
        });
    });
}

#[when(regex = r#"^otra persona mueve en el servidor la tarea "([^"]*)" a la columna "([^"]*)"$"#)]
fn someone_moves_issue(world: &mut UiWorld, key: String, column: String) {
    world.server.with_project("PC", |project| {
        let status = project
            .workflow
            .as_ref()
            .expect("a workflow")
            .statuses
            .iter()
            .find(|candidate| candidate.name == column)
            .map(|candidate| candidate.id.clone())
            .expect("the column");
        project
            .issues
            .iter_mut()
            .find(|issue| issue.key == key)
            .expect("the issue")
            .status = status;
    });
}

#[then("el tablero deja cambiarlo")]
fn board_can_change(world: &mut UiWorld) {
    // An admin, with the controls of the board not waiting for anything.
    assert!(page(world).configures(), "the actor configures the board");
    assert!(!board(world).is_saving());
}

#[then("ve el aviso de que hay tareas en una columna que todavía no ve")]
fn sees_unknown_column(world: &mut UiWorld) {
    assert_eq!(board(world).notice(), Some(BoardNotice::UnknownColumn));
}

#[given("que el servidor no responde a la siguiente lectura de las tareas")]
#[when("el servidor no responde a la siguiente lectura de las tareas")]
fn issues_unreachable(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::ListIssues, GatewayError::Unreachable);
}

#[given(expr = "que el servidor rechaza la siguiente creación de una tarea con {string}")]
#[when(expr = "el servidor rechaza la siguiente creación de una tarea con {string}")]
fn refuses_next_issue(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::CreateIssue, crate::support::refusal(code));
}

#[given("que el servidor no responde a la siguiente creación de una tarea")]
fn issue_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::CreateIssue);
}

#[given("que el servidor tarda en responder la creación de tareas")]
fn slow_issues(world: &mut UiWorld) {
    world.slow = true;
}

#[given("que el servidor tarda en responder la lectura de las tareas")]
#[when("el servidor tarda en responder la lectura de las tareas")]
fn slow_issue_reads(world: &mut UiWorld) {
    world.slow_issue_reads = true;
}

#[when("la lectura del tablero llega tarde con lo que el servidor tenía")]
fn stale_workflow_answers(world: &mut UiWorld) {
    world.slow_workflow_answers = true;
}

// ---------- seeing them ----------

fn cards(world: &UiWorld, column: &str) -> Vec<String> {
    let status = board(world)
        .columns()
        .iter()
        .find(|candidate| candidate.name() == column)
        .map(|candidate| candidate.id().clone())
        .unwrap_or_else(|| panic!("no column {column:?}"));
    board(world)
        .issues_in(&status)
        .iter()
        .map(|issue| issue.key.clone())
        .collect()
}

#[then(regex = r#"^la columna "([^"]*)" tiene las tarjetas (.+)$"#)]
fn column_cards(world: &mut UiWorld, column: String, list: String) {
    let keys: Vec<String> = list
        .split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, key)| key.to_owned())
        .collect();
    assert_eq!(cards(world, &column), keys);
}

#[then(regex = r#"^la columna "([^"]*)" tiene la tarjeta "([^"]*)"$"#)]
fn column_card(world: &mut UiWorld, column: String, key: String) {
    assert_eq!(cards(world, &column), [key]);
}

#[then(regex = r#"^la columna "([^"]*)" no tiene tarjetas$"#)]
fn column_empty(world: &mut UiWorld, column: String) {
    assert!(cards(world, &column).is_empty());
}

#[then(regex = r#"^la tarjeta "([^"]*)" muestra que su padre es "([^"]*)"$"#)]
fn card_parent(world: &mut UiWorld, key: String, parent: String) {
    let child = issue(world, &key).clone();
    assert_eq!(board(world).parent_key(&child), Some(parent.as_str()));
}

#[then("ve el aviso de que no se pudieron cargar las tareas")]
fn issues_failed(world: &mut UiWorld) {
    assert!(board(world).issues_failed());
}

#[when("pulsa «Volver a intentar» en el aviso de las tareas")]
async fn retry_issues(world: &mut UiWorld) {
    world.send(Msg::RetryIssuesPressed).await;
}

#[then(regex = r"^las tareas se han pedido (\d+) veces$")]
fn issues_asked(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::ListIssues), times);
}

// ---------- creating them ----------

#[then(regex = r"^(ve|no ve) «Nueva tarea»$")]
fn sees_new_issue(world: &mut UiWorld, sees: String) {
    assert_eq!(page(world).writes(), sees == "ve");
}

#[when("pulsa «Nueva tarea»")]
async fn press_new_issue(world: &mut UiWorld) {
    world.send(Msg::NewIssuePressed).await;
}

#[then("ve el modal para crear una tarea con el tipo Tarea elegido")]
fn sees_modal(world: &mut UiWorld) {
    assert_eq!(form(world).issue_type(), IssueType::Task);
}

#[when(expr = "escribe el título {string}")]
async fn types_title(world: &mut UiWorld, title: String) {
    world.send(Msg::NewIssueTitleTyped(title)).await;
}

#[when(expr = "escribe la descripción {string}")]
async fn types_description(world: &mut UiWorld, description: String) {
    world.send(Msg::NewIssueDescriptionTyped(description)).await;
}

#[when(regex = r"^elige el tipo (Épica|Historia|Tarea|Error|Subtarea)$")]
async fn chooses_type(world: &mut UiWorld, words: String) {
    world
        .send(Msg::NewIssueTypeChosen(issue_type(&words)))
        .await;
}

#[when(expr = "elige el padre {string}")]
async fn chooses_parent(world: &mut UiWorld, key: String) {
    let id = issue(world, &key).id.clone();
    world.send(Msg::NewIssueParentChosen(Some(id))).await;
}

#[when("pulsa «Crear» en el modal de la tarea")]
async fn submits(world: &mut UiWorld) {
    world.send(Msg::NewIssueSubmitted).await;
}

#[when("cancela el modal de la tarea")]
async fn cancels(world: &mut UiWorld) {
    world.send(Msg::NewIssueCancelled).await;
}

#[then(
    expr = "se pide crear una tarea de tipo tarea con el título {string} sin descripción ni padre"
)]
fn asked_plain(world: &mut UiWorld, title: String) {
    assert_eq!(
        last_request(world),
        NewIssue {
            issue_type: IssueType::Task,
            title,
            description: None,
            parent: None,
        }
    );
}

#[then(
    expr = "se pide crear una tarea de tipo tarea con el título {string} y la descripción {string}"
)]
fn asked_with_description(world: &mut UiWorld, title: String, description: String) {
    let request = last_request(world);
    assert_eq!(request.title, title);
    assert_eq!(request.description, Some(description));
}

#[then(expr = "se pide crear una subtarea de {string} con el título {string}")]
fn asked_subtask(world: &mut UiWorld, parent: String, title: String) {
    let parent = issue(world, &parent).id.clone();
    let request = last_request(world);
    assert_eq!(request.issue_type, IssueType::Subtask);
    assert_eq!(request.parent, Some(parent));
    assert_eq!(request.title, title);
}

#[then("el modal de la tarea se cierra")]
fn modal_closed(world: &mut UiWorld) {
    assert!(board(world).creating().is_none());
}

#[then(expr = "ve el aviso de que se creó la tarea {string}")]
fn created_notice(world: &mut UiWorld, key: String) {
    assert_eq!(board(world).created(), Some(key.as_str()));
}

#[then(regex = r"^ve bajo el título el aviso de que (falta|es demasiado largo)$")]
fn title_error(world: &mut UiWorld, words: String) {
    let expected = match words.as_str() {
        "falta" => IssueTitleError::Missing,
        _ => IssueTitleError::TooLong,
    };
    assert_eq!(form(world).title_error(), Some(expected));
}

#[then(regex = r"^ve bajo el padre el aviso de que (falta|ya no vale)$")]
fn parent_error(world: &mut UiWorld, words: String) {
    let expected = match words.as_str() {
        "falta" => ParentError::Missing,
        _ => ParentError::NoLongerFits,
    };
    assert_eq!(form(world).parent_error(), Some(expected));
}

#[then("no se envía ninguna petición para crear una tarea")]
fn none_sent(world: &mut UiWorld) {
    assert!(world.server.issue_requests.borrow().is_empty());
}

#[then("se envió una sola petición para crear una tarea")]
fn one_sent(world: &mut UiWorld) {
    // Held by a slow server, or already answered.
    let held = world
        .held
        .iter()
        .filter(|command| matches!(command, ceiba_ui::Command::CreateIssue(..)))
        .count();
    assert_eq!(world.server.issue_requests.borrow().len() + held, 1);
}

#[then(expr = "el modal de la tarea conserva el título {string}")]
fn keeps_title(world: &mut UiWorld, title: String) {
    assert_eq!(form(world).title(), title);
}

#[then(regex = r#"^se ofrecen como padre (.+)$"#)]
fn offered_parents(world: &mut UiWorld, list: String) {
    let keys: Vec<String> = list
        .split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, key)| key.to_owned())
        .collect();
    let offered: Vec<String> = board(world)
        .parent_options(form(world).issue_type())
        .iter()
        .map(|issue| issue.key.clone())
        .collect();
    assert_eq!(offered, keys);
}

#[then("no se ofrece ningún padre")]
fn no_parents(world: &mut UiWorld) {
    assert!(
        board(world)
            .parent_options(form(world).issue_type())
            .is_empty()
    );
}

#[then("no hay ningún padre elegido")]
fn no_parent_chosen(world: &mut UiWorld) {
    assert_eq!(form(world).parent(), None);
}

#[then(
    regex = r"^el modal de la tarea avisa de que (el tablero cambió mientras tanto|el tablero se está preparando|no hubo respuesta|algo falló)$"
)]
fn form_notice(world: &mut UiWorld, words: String) {
    let notice = form(world).notice();
    if words == "algo falló" {
        assert!(
            matches!(notice, Some(IssueFormNotice::Failed(_))),
            "expected a failure, got {notice:?}"
        );
        return;
    }
    let expected = match words.as_str() {
        "el tablero cambió mientras tanto" => IssueFormNotice::ChangedMeanwhile,
        "el tablero se está preparando" => IssueFormNotice::Preparing,
        _ => IssueFormNotice::Unreachable,
    };
    assert_eq!(notice, Some(expected));
}

#[then("la tarea se está creando")]
fn is_creating(world: &mut UiWorld) {
    assert!(form(world).is_sending());
}

// ---------- editing them (E4-2) ----------

fn panel(world: &UiWorld) -> &IssuePanel {
    board(world)
        .panel()
        .expect("the panel of an issue is not open")
}

fn edit_form(world: &UiWorld) -> &IssueEditForm {
    panel(world).form().expect("the issue is not being edited")
}

fn priority_of(words: &str) -> Priority {
    match words {
        "más baja" => Priority::Lowest,
        "baja" => Priority::Low,
        "media" => Priority::Medium,
        "alta" => Priority::High,
        "más alta" => Priority::Highest,
        other => panic!("unknown priority {other:?}"),
    }
}

fn last_edit(world: &UiWorld) -> (IssueId, IssueEdit) {
    world
        .server
        .edit_requests
        .borrow()
        .last()
        .cloned()
        .expect("no edit was asked for")
}

#[given(expr = "que el servidor rechaza la siguiente edición de una tarea con {string}")]
fn refuses_next_edit(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::EditIssue, crate::support::refusal(code));
}

#[given("que el servidor no responde a la siguiente edición de una tarea")]
fn edit_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::EditIssue);
}

#[given("que la siguiente edición de una tarea no llega al servidor")]
fn edit_never_arrives(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::EditIssue, GatewayError::Unreachable);
}

#[when(regex = r#"^abre la tarea "([^"]*)"$"#)]
async fn opens_issue(world: &mut UiWorld, key: String) {
    let id = issue(world, &key).id.clone();
    world.send(Msg::IssueOpened(id)).await;
}

#[then(regex = r#"^ve el panel de la tarea "([^"]*)" con el título "([^"]*)"$"#)]
fn sees_panel(world: &mut UiWorld, key: String, title: String) {
    let id = issue(world, &key).id.clone();
    assert_eq!(panel(world).issue(), &id);
    let shown = board(world)
        .issue(&id)
        .expect("the issue on the board")
        .title
        .clone();
    assert_eq!(shown, title);
}

#[then("el panel ofrece editar")]
fn offers_edit(world: &mut UiWorld) {
    assert!(page(world).writes());
}

#[then("el panel no ofrece editar")]
fn offers_no_edit(world: &mut UiWorld) {
    assert!(!page(world).writes());
}

#[when("pulsa «Editar» en la tarea")]
async fn presses_edit(world: &mut UiWorld) {
    world.send(Msg::IssueEditPressed).await;
}

#[when(expr = "cambia el título a {string}")]
async fn changes_title(world: &mut UiWorld, title: String) {
    world.send(Msg::IssueTitleTyped(title)).await;
}

#[when(expr = "elige la prioridad {string}")]
async fn chooses_priority(world: &mut UiWorld, words: String) {
    world
        .send(Msg::IssuePriorityChosen(Some(priority_of(&words))))
        .await;
}

#[when(expr = "escribe en los puntos {string}")]
async fn types_points(world: &mut UiWorld, points: String) {
    world.send(Msg::IssuePointsTyped(points)).await;
}

#[when(expr = "elige la épica {string}")]
async fn chooses_epic(world: &mut UiWorld, key: String) {
    let id = issue(world, &key).id.clone();
    world.send(Msg::IssueParentChosen(Some(id))).await;
}

#[when(expr = "escribe en las etiquetas {string}")]
async fn types_labels(world: &mut UiWorld, labels: String) {
    world.send(Msg::IssueLabelsTyped(labels)).await;
}

#[when(expr = "escribe el inicio {string}")]
async fn types_start(world: &mut UiWorld, date: String) {
    world.send(Msg::IssueStartDateTyped(date)).await;
}

#[when(expr = "escribe el vencimiento {string}")]
async fn types_due(world: &mut UiWorld, date: String) {
    world.send(Msg::IssueDueDateTyped(date)).await;
}

#[when("pulsa «Guardar» en la tarea")]
async fn saves_edit(world: &mut UiWorld) {
    world.send(Msg::IssueEditSubmitted).await;
}

#[then(
    regex = r#"^se pide editar la tarea "([^"]*)" con prioridad "([^"]*)", (\d+) puntos, la épica "([^"]*)", las etiquetas "([^"]*)" y "([^"]*)", inicio "([^"]*)" y vencimiento "([^"]*)"$"#
)]
#[allow(clippy::too_many_arguments)]
fn edited_fields(
    world: &mut UiWorld,
    key: String,
    priority: String,
    points: u32,
    epic: String,
    one: String,
    other: String,
    start: String,
    due: String,
) {
    let (issue_id, edit) = last_edit(world);
    assert_eq!(issue_id, issue(world, &key).id);
    assert_eq!(edit.priority, Some(priority_of(&priority)));
    assert_eq!(edit.points, Some(points));
    assert_eq!(edit.parent, Some(issue(world, &epic).id.clone()));
    assert_eq!(edit.labels, [one, other]);
    assert_eq!(edit.start_date.as_deref(), Some(start.as_str()));
    assert_eq!(edit.due_date.as_deref(), Some(due.as_str()));
}

#[then(regex = r#"^el panel muestra la tarea con el título "([^"]*)" en la revisión (\d+)$"#)]
fn panel_shows_saved(world: &mut UiWorld, title: String, revision: u64) {
    let id = panel(world).issue().clone();
    let shown = board(world).issue(&id).expect("the issue on the board");
    assert_eq!(shown.title, title);
    assert_eq!(shown.revision, revision);
}

#[then("el panel ya no está editando")]
fn panel_is_reading(world: &mut UiWorld) {
    assert!(!panel(world).is_editing());
}

#[then("el panel sigue abierto y editando")]
fn panel_still_editing(world: &mut UiWorld) {
    assert!(panel(world).is_editing());
}

#[then("ve bajo las etiquetas que una etiqueta no puede llevar comas")]
fn sees_label_comma_error(world: &mut UiWorld) {
    assert_eq!(
        edit_form(world).error(),
        Some(IssueEditError::LabelInvalidCharacter)
    );
}

#[then("ve bajo los puntos que una épica no lleva puntos")]
fn sees_epic_points_error(world: &mut UiWorld) {
    assert_eq!(
        edit_form(world).error(),
        Some(IssueEditError::EpicWithPoints)
    );
}

#[when(
    regex = r#"^otra persona cambia en el servidor la prioridad de la tarea "([^"]*)" a "([^"]*)"$"#
)]
fn someone_changes_priority(world: &mut UiWorld, key: String, priority: String) {
    world.server.with_project("PC", |project| {
        let stored = project
            .issues
            .iter_mut()
            .find(|issue| issue.key == key)
            .expect("the issue");
        stored.priority = Some(priority_of(&priority));
        stored.revision += 1;
    });
}

#[then(regex = r"^la última edición se envió con la revisión (\d+)$")]
fn last_edit_revision(world: &mut UiWorld, revision: u64) {
    assert_eq!(last_edit(world).1.revision, revision);
}

#[then(regex = r#"^el formulario muestra la prioridad "([^"]*)" en la revisión (\d+)$"#)]
fn form_shows_priority(world: &mut UiWorld, priority: String, revision: u64) {
    let form = edit_form(world);
    assert_eq!(form.priority(), Some(priority_of(&priority)));
    assert_eq!(form.revision(), revision);
}

#[then(regex = r#"^en el servidor la tarea "([^"]*)" conserva la prioridad "([^"]*)"$"#)]
fn server_keeps_priority(world: &mut UiWorld, key: String, priority: String) {
    world.server.with_project("PC", |project| {
        let stored = project
            .issues
            .iter()
            .find(|issue| issue.key == key)
            .expect("the issue");
        assert_eq!(stored.priority, Some(priority_of(&priority)));
    });
}

#[then("el panel avisa de que alguien cambió la tarea")]
fn sees_changed_meanwhile(world: &mut UiWorld) {
    assert_eq!(
        edit_form(world).notice(),
        Some(IssueEditNotice::ChangedMeanwhile)
    );
}

#[then("el panel avisa de que no sabemos si se guardó")]
fn sees_unreachable(world: &mut UiWorld) {
    assert_eq!(
        edit_form(world).notice(),
        Some(IssueEditNotice::Unreachable)
    );
}

#[then(expr = "el panel conserva el título {string}")]
fn edit_keeps_title(world: &mut UiWorld, title: String) {
    assert_eq!(edit_form(world).title(), title);
}

#[then("se envió una sola petición para editar la tarea")]
fn one_edit_sent(world: &mut UiWorld) {
    let held = world
        .held
        .iter()
        .filter(|command| matches!(command, ceiba_ui::Command::EditIssue(..)))
        .count();
    assert_eq!(world.server.edit_requests.borrow().len() + held, 1);
}

// ---------- moving them (E4-3) ----------

/// The identifier of the status with that name, whatever its column.
fn column_named(world: &UiWorld, name: &str) -> StatusId {
    board(world)
        .statuses()
        .iter()
        .find(|column| column.name == name)
        .unwrap_or_else(|| panic!("no column {name:?}"))
        .id
        .clone()
}

fn quoted_names(list: &str) -> Vec<String> {
    list.split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, name)| name.to_owned())
        .collect()
}

#[then(regex = r#"^el panel ofrece mover la tarea a (.+)$"#)]
fn offers_statuses(world: &mut UiWorld, list: String) {
    assert!(page(world).writes(), "the person may not write");
    let offered: Vec<String> = board(world)
        .status_options()
        .iter()
        .map(|column| column.name.clone())
        .collect();
    assert_eq!(offered, quoted_names(&list));
}

#[then("el panel no ofrece mover la tarea")]
fn offers_no_move(world: &mut UiWorld) {
    assert!(!page(world).writes());
}

#[when(expr = "elige el estado {string} en el panel")]
async fn chooses_status(world: &mut UiWorld, name: String) {
    let status = column_named(world, &name);
    world.send(Msg::IssueStatusChosen(status)).await;
}

#[then(expr = "se pide mover la tarea {string} de {string} a {string}")]
fn asked_to_move(world: &mut UiWorld, key: String, from: String, to: String) {
    let (issue_id, sent_from, sent_to, placement, _) = world
        .server
        .move_requests
        .borrow()
        .last()
        .cloned()
        .expect("no move was asked for");
    assert_eq!(issue_id, issue(world, &key).id);
    assert_eq!(sent_from, column_named(world, &from));
    assert_eq!(sent_to, column_named(world, &to));
    // The selector of the panel keeps the rank: only the status changes
    // (D54.5).
    assert_eq!(placement, Placement::Keep);
}

#[then(expr = "la tarjeta {string} está en la columna {string}")]
fn card_in_column(world: &mut UiWorld, key: String, name: String) {
    let status = column_named(world, &name);
    assert_eq!(issue(world, &key).status, status);
}

#[then("no se envía ninguna petición para mover una tarea")]
fn no_move_sent(world: &mut UiWorld) {
    assert!(world.server.move_requests.borrow().is_empty());
}

#[then("se envió una sola petición para mover una tarea")]
fn one_move_sent(world: &mut UiWorld) {
    let held = world
        .held
        .iter()
        .filter(|command| matches!(command, ceiba_ui::Command::MoveIssue(..)))
        .count();
    assert_eq!(world.server.move_requests.borrow().len() + held, 1);
}

#[then("las tareas se han pedido una sola vez")]
fn issues_asked_once(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ListIssues), 1);
}

#[when(expr = "otra persona mueve en el servidor la tarea {string} a {string}")]
fn someone_moves(world: &mut UiWorld, key: String, name: String) {
    world.server.with_project("PC", |project| {
        let status = project
            .workflow
            .as_ref()
            .expect("a workflow")
            .statuses
            .iter()
            .find(|column| column.name == name)
            .expect("the status")
            .id
            .clone();
        let stored = project
            .issues
            .iter_mut()
            .find(|issue| issue.key == key)
            .expect("the issue");
        stored.status = status;
        stored.revision += 1;
    });
}

/// The call of «el siguiente movimiento de una tarea» (E4-3, E5-4) or
/// «el siguiente orden de una tarea» (E6-4).
pub fn move_call(words: &str) -> Call {
    if words == "orden" {
        Call::RankIssue
    } else {
        Call::MoveIssue
    }
}

#[given(
    regex = r#"^que el servidor rechaza el siguiente (movimiento|orden) de una tarea con "([^"]*)"$"#
)]
fn refuses_next_move(world: &mut UiWorld, words: String, code: String) {
    world
        .server
        .fail_next(move_call(&words), crate::support::refusal(code));
}

#[given(regex = r"^que el servidor no responde al siguiente (movimiento|orden) de una tarea$")]
fn move_answer_lost(world: &mut UiWorld, words: String) {
    world.server.lost.borrow_mut().push(move_call(&words));
}

fn move_notice(world: &UiWorld) -> Option<IssueMoveNotice> {
    panel(world).move_notice()
}

#[then("el panel avisa de que alguien movió la tarea")]
fn sees_moved_meanwhile(world: &mut UiWorld) {
    assert_eq!(move_notice(world), Some(IssueMoveNotice::ChangedMeanwhile));
}

#[then("el panel avisa de que ese estado ya no está disponible")]
fn sees_status_gone(world: &mut UiWorld) {
    assert_eq!(move_notice(world), Some(IssueMoveNotice::StatusGone));
}

#[then("el panel avisa de que no sabemos si se movió")]
fn sees_move_unreachable(world: &mut UiWorld) {
    assert_eq!(move_notice(world), Some(IssueMoveNotice::Unreachable));
}

#[then("el panel de la tarea está cerrado")]
fn panel_closed(world: &mut UiWorld) {
    assert!(board(world).panel().is_none());
}

#[then(regex = r#"^el proyecto (?:"[^"]*" )?se ha pedido (\d+) veces$"#)]
fn project_asked(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::OpenProject), times);
}

// ---------- deleting them (E4-8) ----------

#[when("pulsa «Eliminar» en la tarea")]
async fn presses_delete(world: &mut UiWorld) {
    world.send(Msg::IssueDeletePressed).await;
}

#[when("confirma la eliminación")]
async fn confirms_delete(world: &mut UiWorld) {
    world.send(Msg::IssueDeleteConfirmed).await;
}

#[when("cancela la eliminación")]
async fn cancels_delete(world: &mut UiWorld) {
    world.send(Msg::IssueDeleteCancelled).await;
}

#[then(regex = r"^el panel (pide|ya no pide|no pide) confirmar la eliminación$")]
fn asks_to_confirm(world: &mut UiWorld, words: String) {
    assert_eq!(panel(world).is_confirming_delete(), words == "pide");
}

#[then("no se envía ninguna petición para eliminar una tarea")]
fn no_delete_sent(world: &mut UiWorld) {
    assert!(world.server.delete_requests.borrow().is_empty());
}

#[then("se envió una sola petición para eliminar una tarea")]
fn one_delete_sent(world: &mut UiWorld) {
    let held = world
        .held
        .iter()
        .filter(|command| matches!(command, ceiba_ui::Command::DeleteIssue(..)))
        .count();
    assert_eq!(world.server.delete_requests.borrow().len() + held, 1);
}

#[then(expr = "se pide eliminar la tarea {string}")]
fn asked_to_delete(world: &mut UiWorld, key: String) {
    assert_eq!(world.server.delete_requests.borrow().len(), 1);
    assert_eq!(world.server.deleted_keys.borrow().as_slice(), [key]);
}

#[then(regex = r#"^el tablero (tiene|ya no tiene) la tarjeta "([^"]*)"$"#)]
fn board_has_card(world: &mut UiWorld, words: String, key: String) {
    let shown = board(world).issues().iter().any(|issue| issue.key == key);
    assert_eq!(shown, words == "tiene");
}

#[given(expr = "que el servidor rechaza la siguiente eliminación de una tarea con {string}")]
fn refuses_next_delete(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::DeleteIssue, crate::support::refusal(code));
}

#[given("que el servidor no responde a la siguiente eliminación de una tarea")]
fn delete_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::DeleteIssue);
}

#[then("el panel avisa de que la tarea tiene hijas")]
fn sees_has_children(world: &mut UiWorld) {
    assert_eq!(
        panel(world).delete_notice(),
        Some(IssueDeleteNotice::HasChildren)
    );
}

#[then("el panel avisa de que no sabemos si se eliminó")]
fn sees_delete_unreachable(world: &mut UiWorld) {
    assert_eq!(
        panel(world).delete_notice(),
        Some(IssueDeleteNotice::Unreachable)
    );
}

#[given("que la respuesta del siguiente movimiento de una tarea llega tarde")]
fn slow_move_answer(world: &mut UiWorld) {
    world.slow_move_answers = true;
}

#[when("cierra el panel de la tarea")]
async fn closes_panel(world: &mut UiWorld) {
    world.send(Msg::IssuePanelClosed).await;
}

#[when(expr = "otra persona elimina en el servidor la tarea {string}")]
fn someone_deletes(world: &mut UiWorld, key: String) {
    world.server.with_project("PC", |project| {
        project.issues.retain(|issue| issue.key != key);
    });
}
