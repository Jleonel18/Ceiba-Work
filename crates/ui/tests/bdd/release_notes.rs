//! Steps of the release notes (E7-2, D85).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{GatewayError, IssueType, StatusId};
use ceiba_ui::screens::release_notes::{NotesView, ReleaseNotes};
use ceiba_ui::screens::versions::Versions;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, FakeProject};
use crate::versions::{opens_tab, page, shown};

const PROJECT: &str = "Portal de clientes";

fn versions(world: &UiWorld) -> &Versions {
    page(world).versions()
}

fn notes(world: &UiWorld) -> ReleaseNotes {
    match page(world).release_notes() {
        Some(NotesView::Ready(notes)) => *notes,
        other => panic!("expected the notes, got {other:?}"),
    }
}

/// The notes as the page writes them in Spanish.
fn markdown(world: &UiWorld) -> String {
    let heading = |issue_type| match issue_type {
        IssueType::Epic => "Épicas",
        IssueType::Story => "Historias",
        IssueType::Task => "Tareas",
        IssueType::Bug => "Errores",
        IssueType::Subtask => panic!("subtasks go with their parent"),
    };
    notes(world).markdown(PROJECT, heading, None)
}

fn keys(world: &UiWorld) -> Vec<String> {
    let groups = notes(world).groups.into_iter();
    groups
        .flat_map(|group| group.issues)
        .map(|issue| issue.key)
        .collect()
}

fn status_named(project: &FakeProject, name: &str) -> StatusId {
    let workflow = project.workflow.as_ref().expect("a workflow");
    let status = workflow.statuses.iter().find(|status| status.name == name);
    status.expect("the status").id.clone()
}

#[given(expr = "que en el proyecto {string} las tareas {string} están en la versión {string}")]
fn issues_in_version(world: &mut UiWorld, key: String, issues: String, name: String) {
    world.server.with_project(&key, |project| {
        let version = project.versions.iter().find(|version| version.name == name);
        let id = version.expect("the version").id.clone();
        for wanted in issues.split(", ") {
            let mut all = project.issues.iter_mut();
            let issue = all.find(|issue| issue.key == wanted).expect("the issue");
            issue.version = Some(id.clone());
        }
    });
}

#[given(expr = "que otra persona deja la tarea {string} del proyecto {string} en {string}")]
fn moved_by_other(world: &mut UiWorld, issue: String, key: String, status: String) {
    world.server.with_project(&key, |project| {
        let status = status_named(project, &status);
        let mut all = project.issues.iter_mut();
        let issue = all
            .find(|candidate| candidate.key == issue)
            .expect("the issue");
        issue.status = status;
        issue.revision += 1;
    });
}

#[given(expr = "que la versión {string} tiene la descripción {string}")]
fn described(world: &mut UiWorld, name: String, description: String) {
    world.server.with_project("PC", |project| {
        let mut all = project.versions.iter_mut();
        let version = all.find(|version| version.name == name);
        version.expect("the version").description = Some(description);
    });
}

#[given("que el servidor tarda en mover lo abierto de una versión publicada")]
fn moves_late(world: &mut UiWorld) {
    world.server.versions_move_late.set(true);
}

#[given("que el navegador no deja copiar")]
fn refuses_copy(world: &mut UiWorld) {
    world.clipboard.refuses.set(true);
}

#[given("que el servidor no puede leer las tareas")]
fn issues_unreadable(world: &mut UiWorld) {
    let error = GatewayError::Unreachable;
    world.server.fail_next(Call::ListIssues, error);
}

#[when(expr = "abre las notas de la versión {string} del proyecto {string}")]
async fn opens_from_tab(world: &mut UiWorld, name: String, key: String) {
    opens_tab(world, key).await;
    opens(world, name).await;
}

#[given(expr = "que abre las notas de la versión {string}")]
#[when(expr = "abre las notas de la versión {string}")]
async fn opens(world: &mut UiWorld, name: String) {
    let id = shown(world, &name).id.clone();
    world.send(Msg::ReleaseNotesPressed(id)).await;
}

#[given("que cierra las notas")]
async fn closes(world: &mut UiWorld) {
    world.send(Msg::ReleaseNotesClosed).await;
    assert_eq!(page(world).release_notes(), None);
}

#[when("copia las notas")]
async fn copies(world: &mut UiWorld) {
    let text = markdown(world);
    world.send(Msg::CopyReleaseNotesPressed(text)).await;
}

#[when("el servidor vuelve a leer las tareas y reintenta las notas")]
async fn retries(world: &mut UiWorld) {
    world.send(Msg::RetryReleaseNotesPressed).await;
}

#[then("las notas tienen estas tareas:")]
fn has_issues(world: &mut UiWorld, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.iter().skip(1);
    let expected: Vec<Vec<String>> = rows.cloned().collect();
    let mut seen = Vec::new();
    for group in notes(world).groups {
        let name = match group.issue_type {
            IssueType::Epic => "épica",
            IssueType::Story => "historia",
            IssueType::Task => "tarea",
            IssueType::Bug => "error",
            IssueType::Subtask => "subtarea",
        };
        for issue in group.issues {
            seen.push(vec![name.to_owned(), issue.key, issue.title]);
        }
    }
    assert_eq!(seen, expected);
}

#[then(regex = r"^las notas son un borrador con (\d+) tareas? sin terminar$")]
fn is_draft(world: &mut UiWorld, left: usize) {
    let notes = notes(world);
    assert!(notes.is_draft());
    assert_eq!(notes.left, left);
}

#[then("las notas no son un borrador")]
fn is_final(world: &mut UiWorld) {
    let notes = notes(world);
    assert!(!notes.is_draft());
    assert_eq!(notes.left, 0);
}

#[then(expr = "las notas incluyen {string}")]
fn includes(world: &mut UiWorld, key: String) {
    let keys = keys(world);
    assert!(keys.contains(&key), "{key} is not in {keys:?}");
}

#[then(expr = "las notas no incluyen {string}")]
fn leaves_out(world: &mut UiWorld, key: String) {
    let keys = keys(world);
    assert!(!keys.contains(&key), "{key} is in {keys:?}");
}

#[then("las notas están vacías")]
fn is_empty(world: &mut UiWorld) {
    assert!(notes(world).is_empty());
}

#[then("el portapapeles está vacío")]
fn nothing_copied(world: &mut UiWorld) {
    assert_eq!(*world.clipboard.text.borrow(), None);
}

#[then("ve que las notas se copiaron")]
fn copied(world: &mut UiWorld) {
    let text = markdown(world);
    assert_eq!(versions(world).notes_copied(&text), Some(true));
}

#[then("ve que las notas no se pudieron copiar")]
fn not_copied(world: &mut UiWorld) {
    let text = markdown(world);
    assert_eq!(versions(world).notes_copied(&text), Some(false));
}

#[then("el portapapeles tiene estas notas:")]
fn clipboard_has(world: &mut UiWorld, step: &Step) {
    let expected = step.docstring.as_ref().expect("the notes").trim();
    let copied = world.clipboard.text.borrow();
    assert_eq!(copied.as_deref().map(str::trim), Some(expected));
}

#[then("ve que las notas no se pudieron cargar")]
fn failed(world: &mut UiWorld) {
    assert_eq!(page(world).release_notes(), Some(NotesView::Failed));
}
