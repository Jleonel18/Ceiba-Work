//! Steps of the versions in the interface (E7-1, D84).

use ceiba_ui::gateway::{BoardIssue, IssueId, IssueType, Version, VersionState};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::screens::versions::{VersionForm, VersionFormError, VersionNotice};
use ceiba_ui::{Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::release_version;

const KEY: &str = "PC";

pub(crate) fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

/// The version with that name, as the server keeps it.
fn stored(world: &UiWorld, name: &str) -> Version {
    world.server.with_project(KEY, |project| {
        project
            .versions
            .iter()
            .find(|version| version.name == name)
            .cloned()
            .unwrap_or_else(|| panic!("no version {name:?}"))
    })
}

/// The version with that name, as the tab shows it.
pub(crate) fn shown<'a>(world: &'a UiWorld, name: &str) -> &'a Version {
    page(world)
        .versions()
        .in_order()
        .into_iter()
        .find(|version| version.name == name)
        .unwrap_or_else(|| panic!("no version {name:?} on the tab"))
}

fn form(world: &UiWorld) -> &VersionForm {
    page(world).versions().form().expect("the dialog is open")
}

fn issue<'a>(world: &'a UiWorld, title: &str) -> &'a BoardIssue {
    page(world)
        .board()
        .issues()
        .iter()
        .find(|issue| issue.title == title)
        .unwrap_or_else(|| panic!("no issue {title:?}"))
}

fn add(world: &UiWorld, key: &str, name: &str) -> String {
    let id = world.server.new_id();
    world.server.with_project(key, |project| {
        project.versions.push(Version {
            id: id.clone(),
            name: name.to_owned(),
            description: None,
            release_date: None,
            state: VersionState::Unreleased,
            released_at: None,
            revision: 1,
        });
    });
    id
}

#[given(expr = "que el proyecto {string} tiene las versiones {string} y {string}")]
fn has_two(world: &mut UiWorld, key: String, first: String, second: String) {
    add(world, &key, &first);
    add(world, &key, &second);
}

#[given(expr = "que el proyecto {string} tiene la versión {string}")]
fn has_one(world: &mut UiWorld, key: String, name: String) {
    add(world, &key, &name);
}

#[given(expr = "que el proyecto {string} tiene la versión publicada {string}")]
fn has_released(world: &mut UiWorld, key: String, name: String) {
    let id = add(world, &key, &name);
    world.server.with_project(&key, |project| {
        // The oldest of all: the tab still shows it last.
        let version = project.versions.pop().expect("the version");
        project.versions.insert(0, version);
        release_version(project, &id, None);
    });
}

#[given(expr = "que el proyecto {string} tiene una tarea {string}")]
fn has_issue(world: &mut UiWorld, key: String, title: String) {
    let id = IssueId(world.server.new_id());
    world.server.with_project(&key, |project| {
        let number = project.next_issue;
        project.next_issue += 1;
        let status = project
            .workflow
            .as_ref()
            .and_then(|workflow| workflow.statuses.first())
            .map(|status| status.id.clone())
            .expect("a status");
        project.issues.push(BoardIssue {
            id,
            key: format!("{key}-{number}"),
            number,
            issue_type: IssueType::Task,
            title,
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
            rank: "i".to_owned(),
        });
    });
}

#[given(expr = "que abre la pestaña «Versiones» del proyecto {string}")]
#[when(expr = "abre la pestaña «Versiones» del proyecto {string}")]
pub(crate) async fn opens_tab(world: &mut UiWorld, key: String) {
    world.go(Route::Projects).await;
    let id = world
        .server
        .with_project(&key, |project| project.id.clone());
    world.send(Msg::Navigate(Route::ProjectVersions(id))).await;
}

#[given(expr = "que abre la edición de la tarea {string} del proyecto {string}")]
#[when(expr = "abre la edición de la tarea {string} del proyecto {string}")]
async fn opens_issue(world: &mut UiWorld, title: String, key: String) {
    world.go(Route::Projects).await;
    let id = world
        .server
        .with_project(&key, |project| project.id.clone());
    world.send(Msg::Navigate(Route::Project(id))).await;
    let issue = issue(world, &title).id.clone();
    world.send(Msg::IssueOpened(issue)).await;
    world.send(Msg::IssueEditPressed).await;
}

#[when(expr = "crea la versión {string} con la descripción {string} y la fecha {string}")]
async fn creates_whole(world: &mut UiWorld, name: String, description: String, date: String) {
    world.send(Msg::NewVersionPressed).await;
    world.send(Msg::VersionNameTyped(name)).await;
    world.send(Msg::VersionDescriptionTyped(description)).await;
    world.send(Msg::VersionDateTyped(date)).await;
    world.send(Msg::VersionSubmitted).await;
}

#[when(expr = "crea la versión {string}")]
async fn creates(world: &mut UiWorld, name: String) {
    world.send(Msg::NewVersionPressed).await;
    world.send(Msg::VersionNameTyped(name)).await;
    world.send(Msg::VersionSubmitted).await;
}

#[given(expr = "que abre el diálogo de la versión {string} y escribe el nombre {string}")]
async fn types_name(world: &mut UiWorld, name: String, typed: String) {
    let id = shown(world, &name).id.clone();
    world.send(Msg::EditVersionPressed(id)).await;
    world.send(Msg::VersionNameTyped(typed)).await;
}

#[when(expr = "edita la versión {string} y la llama {string}")]
async fn renames(world: &mut UiWorld, name: String, typed: String) {
    types_name(world, name, typed).await;
    world.send(Msg::VersionSubmitted).await;
}

#[when("guarda la versión")]
async fn saves(world: &mut UiWorld) {
    world.send(Msg::VersionSubmitted).await;
}

#[given(expr = "que otra persona pone a la versión {string} la descripción {string}")]
fn described_by_other(world: &mut UiWorld, name: String, description: String) {
    world.server.with_project(KEY, |project| {
        let version = project
            .versions
            .iter_mut()
            .find(|version| version.name == name)
            .expect("the version");
        version.description = Some(description);
        version.revision += 1;
    });
}

#[given(expr = "que otra persona publica la versión {string}")]
fn released_by_other(world: &mut UiWorld, name: String) {
    let id = stored(world, &name).id;
    world.server.with_project(KEY, |project| {
        release_version(project, &id, None);
    });
}

#[given(expr = "que pulsa «Publicar» en la versión {string}")]
#[when(expr = "pulsa «Publicar» en la versión {string}")]
async fn presses_release(world: &mut UiWorld, name: String) {
    let id = shown(world, &name).id.clone();
    world.send(Msg::ReleaseVersionPressed(id)).await;
}

#[when(expr = "elige llevar lo abierto a {string} y confirma la publicación")]
async fn chooses_and_confirms(world: &mut UiWorld, name: String) {
    let id = stored(world, &name).id;
    world.send(Msg::ReleaseDestinationChosen(Some(id))).await;
    world.send(Msg::ReleaseConfirmed).await;
}

#[when("confirma la publicación")]
async fn confirms(world: &mut UiWorld) {
    world.send(Msg::ReleaseConfirmed).await;
}

#[when("cancela la publicación")]
async fn cancels(world: &mut UiWorld) {
    world.send(Msg::ReleaseCancelled).await;
    // Nothing is left to confirm.
    world.send(Msg::ReleaseConfirmed).await;
}

#[when(expr = "elige la versión {string} y guarda la tarea")]
async fn puts_issue(world: &mut UiWorld, name: String) {
    let id = stored(world, &name).id;
    world.send(Msg::IssueVersionChosen(Some(id))).await;
    world.send(Msg::IssueEditSubmitted).await;
}

fn names(versions: Vec<&Version>) -> String {
    let names: Vec<&str> = versions
        .into_iter()
        .map(|version| version.name.as_str())
        .collect();
    names.join(", ")
}

#[then(expr = "ve las versiones {string} en ese orden")]
fn sees(world: &mut UiWorld, expected: String) {
    assert_eq!(names(page(world).versions().in_order()), expected);
}

#[then(expr = "ve la versión {string} con la descripción {string} y la fecha {string}")]
fn sees_whole(world: &mut UiWorld, name: String, description: String, date: String) {
    let version = shown(world, &name);
    assert_eq!(version.description, Some(description));
    assert_eq!(version.release_date, Some(date));
}

#[then("el diálogo de la versión está cerrado")]
fn dialog_closed(world: &mut UiWorld) {
    assert_eq!(page(world).versions().form(), None);
}

#[then("el diálogo de la versión sigue abierto y dice que ya hay otra con ese nombre")]
fn name_taken(world: &mut UiWorld) {
    let form = form(world);
    assert_eq!(form.error(), Some(VersionFormError::NameTaken));
    assert!(!form.is_sending());
}

#[then(
    expr = "el diálogo de la versión dice que alguien la cambió, con el nombre {string} y la descripción {string}"
)]
fn changed_meanwhile(world: &mut UiWorld, name: String, description: String) {
    let form = form(world);
    assert_eq!(form.notice(), Some(VersionNotice::ChangedMeanwhile));
    assert_eq!(form.name(), name);
    assert_eq!(form.description(), description);
}

#[then(expr = "la confirmación de publicar {string} ofrece llevar lo abierto a {string}")]
fn offers(world: &mut UiWorld, name: String, destination: String) {
    let versions = page(world).versions();
    let releasing = versions.releasing().expect("the confirmation is open");
    assert_eq!(releasing.version().name, name);
    assert_eq!(releasing.move_to(), None);
    assert_eq!(names(versions.destinations()), destination);
}

#[then(expr = "la versión {string} aparece publicada")]
fn is_released(world: &mut UiWorld, name: String) {
    let version = shown(world, &name);
    assert_eq!(version.state, VersionState::Released);
    assert!(version.released_at.is_some());
}

#[then(expr = "se envió una sola publicación que lleva lo abierto a {string}")]
fn sent_once(world: &mut UiWorld, name: String) {
    let destination = stored(world, &name).id;
    let requests = world.server.release_requests.borrow();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].2, Some(destination));
}

#[then("no se envía ninguna publicación")]
fn sent_none(world: &mut UiWorld) {
    assert!(world.server.release_requests.borrow().is_empty());
}

#[then("ve el aviso de que la versión ya está publicada")]
fn already_released(world: &mut UiWorld) {
    assert_eq!(
        page(world).versions().notice(),
        Some(VersionNotice::AlreadyReleased)
    );
}

#[then("no hay ninguna confirmación de publicar")]
fn no_confirmation(world: &mut UiWorld) {
    assert_eq!(page(world).versions().releasing(), None);
}

#[then("no puede gestionar las versiones")]
async fn cannot_manage(world: &mut UiWorld) {
    assert!(!page(world).manages_planning());
    let id = shown(world, "1.0").id.clone();
    world.send(Msg::NewVersionPressed).await;
    world.send(Msg::EditVersionPressed(id.clone())).await;
    world.send(Msg::ReleaseVersionPressed(id)).await;
    assert_eq!(page(world).versions().form(), None);
    assert_eq!(page(world).versions().releasing(), None);
}

#[then(expr = "la tarea {string} está en la versión {string}")]
fn issue_is_in(world: &mut UiWorld, title: String, name: String) {
    let issue = issue(world, &title);
    let version = page(world).board().version_of(issue).expect("a version");
    assert_eq!(
        page(world)
            .versions()
            .find(version)
            .map(|version| &version.name),
        Some(&name)
    );
}

#[then(expr = "el panel ofrece las versiones {string}")]
fn panel_offers(world: &mut UiWorld, expected: String) {
    let board = page(world).board();
    let panel = board.panel().expect("the panel is open");
    assert!(panel.form().is_some());
    let issue = board.issue(panel.issue()).expect("the issue");
    assert_eq!(names(page(world).version_options(issue)), expected);
}
