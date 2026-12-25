//! Steps of changing and deleting many issues of the list at once (E8-4).

use ceiba_ui::gateway::{AccountId, Failure, IssueId, Priority};
use ceiba_ui::screens::board::IssueEditError;
use ceiba_ui::screens::bulk::{
    Bulk, BulkDialog, BulkError, BulkSaid, ChangeForm, DrawnSelection, Refusal, Refused,
};
use ceiba_ui::screens::project::ProjectView;
use ceiba_ui::{Msg, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, account_of, refusal};
use crate::versions::page;

const KEY: &str = "PC";

fn bulk(world: &UiWorld) -> &Bulk {
    page(world).list().bulk()
}

fn split(text: &str) -> Vec<String> {
    text.split(", ")
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

fn id_of(world: &UiWorld, key: &str) -> IssueId {
    page(world)
        .board()
        .issues()
        .iter()
        .find(|issue| issue.key == key)
        .map(|issue| issue.id.clone())
        .unwrap_or_else(|| panic!("no issue {key:?}"))
}

fn keys_of(world: &UiWorld, ids: &[IssueId]) -> Vec<String> {
    world.server.with_project(KEY, |project| {
        let mut numbers: Vec<u32> = ids
            .iter()
            .map(|id| {
                // Deleted ones are no longer stored: the fake names them
                // by their key.
                project
                    .issues
                    .iter()
                    .find(|issue| issue.id == *id)
                    .map_or_else(
                        || id.0.rsplit('-').next().unwrap().parse().unwrap(),
                        |issue| issue.number,
                    )
            })
            .collect();
        numbers.sort_unstable();
        numbers
            .into_iter()
            .map(|number| format!("{KEY}-{number}"))
            .collect()
    })
}

fn selected_keys(world: &UiWorld) -> Vec<String> {
    let selected: Vec<IssueId> = bulk(world).selected().iter().cloned().collect();
    keys_of(world, &selected)
}

#[given(expr = "que selecciona la tarea {string}")]
#[when(expr = "selecciona la tarea {string}")]
async fn selects(world: &mut UiWorld, key: String) {
    let id = id_of(world, &key);
    world.send(Msg::RowSelectionToggled(id)).await;
}

#[given("que marca la casilla de la cabecera")]
#[when("marca la casilla de la cabecera")]
async fn checks_header(world: &mut UiWorld) {
    world.send(Msg::DrawnSelectionToggled).await;
}

#[when("pulsa «Seleccionar las de la consulta»")]
async fn selects_found(world: &mut UiWorld) {
    world.send(Msg::FoundSelectionPressed).await;
}

#[when("pulsa «Quitar selección»")]
async fn clears(world: &mut UiWorld) {
    world.send(Msg::SelectionCleared).await;
}

#[then("la lista no ofrece seleccionar")]
fn no_selecting(world: &mut UiWorld) {
    assert!(!page(world).writes());
}

#[then("no hay ninguna tarea seleccionada")]
fn nothing_selected(world: &mut UiWorld) {
    assert!(bulk(world).selected().is_empty());
}

#[then(expr = "las tareas seleccionadas son {string}")]
fn selected_are(world: &mut UiWorld, keys: String) {
    assert_eq!(selected_keys(world), split(&keys));
}

#[then(expr = "hay {int} tareas seleccionadas")]
fn how_many(world: &mut UiWorld, count: usize) {
    assert_eq!(bulk(world).selected().len(), count);
}

#[then(regex = r"^la casilla de la cabecera está (marcada|a medias|sin marcar)$")]
fn header_is(world: &mut UiWorld, state: String) {
    let expected = match state.as_str() {
        "marcada" => DrawnSelection::All,
        "a medias" => DrawnSelection::Some,
        _ => DrawnSelection::None,
    };
    assert_eq!(page(world).drawn_selection(), expected);
}

#[then(regex = r"^la lista (dice|no dice) que no se pueden seleccionar más$")]
fn capped(world: &mut UiWorld, words: String) {
    assert_eq!(bulk(world).is_capped(), words == "dice");
}

// ---------- the dialogs ----------

#[when("pulsa «Cambiar» en la selección")]
async fn opens_change(world: &mut UiWorld) {
    world.send(Msg::BulkChangePressed).await;
}

#[when("pulsa «Eliminar» en la selección")]
async fn opens_deletion(world: &mut UiWorld) {
    world.send(Msg::BulkDeletePressed).await;
}

#[when("cancela los cambios en bloque")]
async fn cancels(world: &mut UiWorld) {
    world.send(Msg::BulkDialogClosed).await;
}

fn form(world: &UiWorld) -> &ChangeForm {
    match bulk(world).dialog() {
        Some(BulkDialog::Change(form)) => form,
        other => panic!("expected the dialog of a change, got {other:?}"),
    }
}

#[then(expr = "el diálogo del cambio es de {int} tareas")]
fn change_of(world: &mut UiWorld, count: usize) {
    form(world);
    assert_eq!(bulk(world).selected().len(), count);
}

#[then(regex = r"^el cambio (se|no se) puede enviar$")]
fn may_send(world: &mut UiWorld, words: String) {
    assert_eq!(!form(world).is_empty(), words == "se");
}

#[when(expr = "envía el cambio")]
async fn submits(world: &mut UiWorld) {
    world.send(Msg::BulkChangeSubmitted).await;
}

#[when("confirma la eliminación en bloque")]
async fn confirms(world: &mut UiWorld) {
    world.send(Msg::BulkDeleteConfirmed).await;
}

#[then(expr = "se pide confirmar que se eliminan {int} tareas")]
fn confirming(world: &mut UiWorld, count: usize) {
    assert_eq!(bulk(world).dialog(), Some(&BulkDialog::Delete));
    assert_eq!(bulk(world).selected().len(), count);
}

#[then("no hay ningún diálogo de cambios en bloque")]
fn no_dialog(world: &mut UiWorld) {
    assert_eq!(bulk(world).dialog(), None);
}

#[when(expr = "elige el estado {string} para todas")]
async fn chooses_status(world: &mut UiWorld, name: String) {
    let status = page(world)
        .board()
        .status_options()
        .into_iter()
        .find(|status| status.name == name)
        .map(|status| status.id.clone())
        .expect("the status");
    world.send(Msg::BulkStatusChosen(Some(status))).await;
}

#[when(expr = "asigna todas a {string}")]
async fn assigns(world: &mut UiWorld, username: String) {
    let account = account_of(&username);
    assert!(
        page(world)
            .assignable()
            .iter()
            .any(|member| member.account_id == account)
    );
    world
        .send(Msg::BulkAssigneeChosen(Some(Some(account))))
        .await;
}

fn priority(name: &str) -> Priority {
    match name {
        "alta" => Priority::High,
        other => panic!("no priority {other:?}"),
    }
}

#[when(expr = "elige la prioridad {string} para todas")]
async fn chooses_priority(world: &mut UiWorld, name: String) {
    world
        .send(Msg::BulkPriorityChosen(Some(Some(priority(&name)))))
        .await;
}

fn sprint_id(world: &UiWorld, name: &str) -> String {
    page(world)
        .sprint_options()
        .into_iter()
        .find(|sprint| sprint.name == name)
        .map(|sprint| sprint.id.clone())
        .expect("the sprint")
}

fn version_id(world: &UiWorld, name: &str) -> String {
    page(world)
        .versions()
        .unreleased()
        .into_iter()
        .find(|version| version.name == name)
        .map(|version| version.id.clone())
        .expect("the version")
}

#[when(expr = "planifica todas en el sprint {string}")]
async fn chooses_sprint(world: &mut UiWorld, name: String) {
    let id = sprint_id(world, &name);
    world.send(Msg::BulkSprintChosen(Some(Some(id)))).await;
}

#[when(expr = "pone todas en la versión {string}")]
async fn chooses_version(world: &mut UiWorld, name: String) {
    let id = version_id(world, &name);
    world.send(Msg::BulkVersionChosen(Some(Some(id)))).await;
}

#[when("deja todas sin asignar")]
async fn unassigns(world: &mut UiWorld) {
    world.send(Msg::BulkAssigneeChosen(Some(None))).await;
}

#[when("deja todas sin prioridad")]
async fn no_priority(world: &mut UiWorld) {
    world.send(Msg::BulkPriorityChosen(Some(None))).await;
}

#[when("pasa todas al backlog")]
async fn to_backlog(world: &mut UiWorld) {
    world.send(Msg::BulkSprintChosen(Some(None))).await;
}

#[when("deja todas sin versión")]
async fn no_version(world: &mut UiWorld) {
    world.send(Msg::BulkVersionChosen(Some(None))).await;
}

#[when(expr = "escribe las etiquetas a añadir {string}")]
async fn adds(world: &mut UiWorld, labels: String) {
    world.send(Msg::BulkLabelsAddedTyped(labels)).await;
}

#[when(expr = "escribe las etiquetas a quitar {string}")]
async fn removes(world: &mut UiWorld, labels: String) {
    world.send(Msg::BulkLabelsRemovedTyped(labels)).await;
}

#[then(expr = "se pidió un cambio en bloque de {string} con:")]
fn asked(world: &mut UiWorld, keys: String, step: &Step) {
    let requests = world.server.change_requests.borrow().clone();
    let [(ids, change)] = requests.as_slice() else {
        panic!("expected one change, got {requests:?}");
    };
    assert_eq!(keys_of(world, ids), split(&keys));
    let rows = &step.table.as_ref().expect("a table").rows;
    let mut expected = ceiba_ui::gateway::IssuesChange::default();
    for row in rows.iter().skip(1) {
        let value = (row[1] != "vacío").then(|| row[1].clone());
        match row[0].as_str() {
            "estado" => {
                expected.status = page(world)
                    .board()
                    .status_options()
                    .into_iter()
                    .find(|status| Some(&status.name) == value.as_ref())
                    .map(|status| status.id.clone());
            }
            "asignado" => expected.assignee = Some(value.as_deref().map(account_of)),
            "prioridad" => expected.priority = Some(value.as_deref().map(priority)),
            "sprint" => expected.sprint = Some(value.map(|name| sprint_id(world, &name))),
            "versión" => expected.version = Some(value.map(|name| version_id(world, &name))),
            "añadir" => expected.add_labels = row[1].split(',').map(str::to_owned).collect(),
            "quitar" => expected.remove_labels = row[1].split(',').map(str::to_owned).collect(),
            other => panic!("no field {other:?}"),
        }
    }
    assert_eq!(*change, expected);
}

#[then("no se pidió ningún cambio en bloque")]
fn no_change_asked(world: &mut UiWorld) {
    assert!(world.server.change_requests.borrow().is_empty());
}

#[then("no se pidió ninguna eliminación en bloque")]
fn no_deletion_asked(world: &mut UiWorld) {
    assert!(world.server.bulk_deletions.borrow().is_empty());
}

#[then("se pidió un solo cambio en bloque")]
fn one_change(world: &mut UiWorld) {
    assert_eq!(world.server.change_requests.borrow().len(), 1);
}

#[then("se pidió una sola eliminación en bloque")]
fn one_deletion(world: &mut UiWorld) {
    assert_eq!(world.server.bulk_deletions.borrow().len(), 1);
}

#[then(expr = "la tarea {string} está en la columna {string} en la lista")]
fn in_column(world: &mut UiWorld, key: String, column: String) {
    let rows = page(world).list_rows();
    let row = rows.iter().find(|issue| issue.key == key).expect("the row");
    let status = page(world).board().column(&row.status).expect("a column");
    assert_eq!(status.name, column);
}

#[then(expr = "se puede asignar a {string}")]
fn assignable(world: &mut UiWorld, names: String) {
    let found: Vec<AccountId> = page(world)
        .assignable()
        .iter()
        .map(|member| member.account_id.clone())
        .collect();
    let expected: Vec<AccountId> = split(&names).iter().map(|name| account_of(name)).collect();
    assert_eq!(found, expected);
}

#[then(expr = "se puede planificar en {string}")]
fn plannable(world: &mut UiWorld, names: String) {
    let found: Vec<String> = page(world)
        .sprint_options()
        .iter()
        .map(|sprint| sprint.name.clone())
        .collect();
    assert_eq!(found, split(&names));
}

#[then(expr = "se puede poner la versión {string}")]
fn versionable(world: &mut UiWorld, names: String) {
    let found: Vec<String> = page(world)
        .versions()
        .unreleased()
        .iter()
        .map(|version| version.name.clone())
        .collect();
    assert_eq!(found, split(&names));
}

// ---------- the answer ----------

#[given(expr = "que el servidor rechazará en bloque la tarea {string} con {string}")]
fn refuses_one(world: &mut UiWorld, key: String, code: String) {
    world.server.bulk_refusals.borrow_mut().insert(key, code);
}

#[given(expr = "que el servidor rechaza los siguientes cambios en bloque con {string}")]
fn refuses_all(world: &mut UiWorld, code: String) {
    for call in [Call::ChangeIssues, Call::DeleteIssues] {
        world.server.fail_next(call, refusal(code.clone()));
    }
}

#[given("que la respuesta de los siguientes cambios en bloque se pierde")]
fn answer_lost(world: &mut UiWorld) {
    let mut lost = world.server.lost.borrow_mut();
    lost.extend([Call::ChangeIssues, Call::DeleteIssues]);
}

#[given("que el servidor tarda en responder los cambios en bloque")]
fn slow(world: &mut UiWorld) {
    world.slow = true;
}

#[given("que la respuesta de los cambios en bloque llega tarde")]
fn late(world: &mut UiWorld) {
    world.slow_bulk_answers = true;
}

#[then("el cambio está de camino")]
fn on_its_way(world: &mut UiWorld) {
    assert!(bulk(world).is_sending());
    form(world);
}

fn done(world: &UiWorld) -> (usize, &[Refused], bool) {
    match bulk(world).said() {
        Some(BulkSaid::Changed { done, refused }) => (*done, refused, false),
        Some(BulkSaid::Deleted { done, refused }) => (*done, refused, true),
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[then(expr = "la lista dice que cambió {int} tareas")]
fn changed(world: &mut UiWorld, count: usize) {
    let (done, _, deleted) = done(world);
    assert_eq!((done, deleted), (count, false));
}

#[then(expr = "la lista dice que eliminó {int} tareas")]
fn deleted(world: &mut UiWorld, count: usize) {
    let (done, _, deleted) = done(world);
    assert_eq!((done, deleted), (count, true));
}

#[then("las rechazadas son:")]
fn refused_are(world: &mut UiWorld, step: &Step) {
    let expected: Vec<(String, Refusal)> = step
        .table
        .as_ref()
        .expect("a table")
        .rows
        .iter()
        .skip(1)
        .map(|row| {
            let reason = match row[1].as_str() {
                "no puede asignarse" => Refusal::Edit(IssueEditError::AssigneeNotAllowed),
                "tiene hijas" => Refusal::HasChildren,
                "sprint cerrado" => Refusal::Edit(IssueEditError::SprintUnavailable),
                "general" => Refusal::Other,
                other => panic!("no reason {other:?}"),
            };
            (row[0].clone(), reason)
        })
        .collect();
    let found: Vec<(String, Refusal)> = done(world)
        .1
        .iter()
        .map(|refused| (refused.key.clone(), refused.reason))
        .collect();
    assert_eq!(found, expected);
}

#[then("la lista dice que no sabe si se hizo")]
fn unsure(world: &mut UiWorld) {
    assert_eq!(bulk(world).said(), Some(&BulkSaid::Unreachable));
}

#[then("la lista dice que falló el sistema")]
fn system_failed(world: &mut UiWorld) {
    assert!(matches!(
        bulk(world).said(),
        Some(BulkSaid::Failed(Failure::System { .. }))
    ));
}

#[then("la lista no dice nada de los cambios en bloque")]
fn says_nothing(world: &mut UiWorld) {
    assert_eq!(bulk(world).said(), None);
}

#[then(expr = "los sprints se han pedido {int} veces")]
fn sprints_asked(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::ListSprints), times);
}

#[then("el diálogo de cambios en bloque dice que va muy rápido")]
fn too_fast(world: &mut UiWorld) {
    assert!(bulk(world).dialog().is_some());
    assert_eq!(bulk(world).error(), Some(BulkError::TooFast));
}

#[then(expr = "el diálogo de cambios en bloque dice {string}")]
fn says(world: &mut UiWorld, words: String) {
    let expected = match words.as_str() {
        "nada elegido" => BulkError::NoChange,
        "demasiadas" => BulkError::TooMany,
        "ninguna tarea" => BulkError::NoIssues,
        other => panic!("no notice {other:?}"),
    };
    assert!(bulk(world).dialog().is_some());
    assert_eq!(bulk(world).error(), Some(expected));
}

#[then("ve que el proyecto no está")]
fn not_found(world: &mut UiWorld) {
    assert!(matches!(
        world.app().screen(),
        Screen::Project(ProjectView::NotFound)
    ));
}

#[when(expr = "otra persona cambia en el servidor el título de {string} a {string}")]
fn retitled(world: &mut UiWorld, key: String, title: String) {
    world.server.with_project(KEY, |project| {
        let issue = project
            .issues
            .iter_mut()
            .find(|issue| issue.key == key)
            .expect("the issue");
        issue.title = title;
        issue.revision += 1;
    });
}
