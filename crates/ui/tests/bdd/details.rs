//! Steps of changing and deleting a project (E2-3, E2-4, D68).

use ceiba_ui::gateway::ProjectId;
use ceiba_ui::screens::create::{KeyError, NameError};
use ceiba_ui::screens::project::{
    DescriptionError, DetailsNotice, ProjectDialog, ProjectForm, ProjectPage, ProjectView,
};
use ceiba_ui::{Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, refusal};

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn form(world: &UiWorld) -> &ProjectForm {
    match page(world).dialog() {
        Some(ProjectDialog::Edit(form)) => form,
        other => panic!("expected the form of the project, got {other:?}"),
    }
}

#[when("pulsa «Editar proyecto»")]
async fn press_edit(world: &mut UiWorld) {
    world.send(Msg::EditProjectPressed).await;
}

#[when("pulsa «Eliminar proyecto»")]
async fn press_delete(world: &mut UiWorld) {
    world.send(Msg::DeleteProjectPressed).await;
}

#[when(
    expr = "escribe en el formulario del proyecto el nombre {string}, la clave {string} y la descripción {string}"
)]
async fn type_form(world: &mut UiWorld, name: String, key: String, description: String) {
    world.send(Msg::ProjectNameTyped(name)).await;
    world.send(Msg::ProjectKeyTyped(key)).await;
    world.send(Msg::ProjectDescriptionTyped(description)).await;
}

#[when("guarda el proyecto")]
#[when("confirma borrar el proyecto")]
async fn confirm(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[when(expr = "escribe {string} para confirmar que borra el proyecto")]
async fn type_key(world: &mut UiWorld, key: String) {
    world.send(Msg::DeletedKeyTyped(key)).await;
}

#[when(expr = "otro admin cambia el nombre del proyecto {string} a {string}")]
fn someone_renames(world: &mut UiWorld, key: String, name: String) {
    world.server.with_project(&key, |project| {
        project.name = name;
        project.revision += 1;
    });
}

#[when(expr = "sigue un enlace al backlog del proyecto con la clave {string}")]
async fn follow_key_link(world: &mut UiWorld, key: String) {
    world.go(Route::ProjectBacklog(ProjectId(key))).await;
}

#[given(expr = "que el servidor rechazará el próximo cambio del proyecto con el error {string}")]
fn edit_refused(world: &mut UiWorld, code: String) {
    world.server.fail_next(Call::EditProject, refusal(code));
}

#[given("que la respuesta de borrar el proyecto se perderá una vez")]
fn delete_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::DeleteProject);
}

#[then(expr = "el formulario del proyecto tiene el nombre {string} y la clave {string}")]
fn form_has(world: &mut UiWorld, name: String, key: String) {
    assert_eq!(form(world).name(), name);
    assert_eq!(form(world).key(), key);
}

#[then("el modal del proyecto se cierra")]
#[then("no se abre ningún modal del proyecto")]
fn no_dialog(world: &mut UiWorld) {
    assert_eq!(page(world).dialog(), None);
}

#[then(expr = "la cabecera muestra {string} con la clave {string} y la descripción {string}")]
fn head_shows(world: &mut UiWorld, name: String, key: String, description: String) {
    let project = page(world).project();
    assert_eq!((&project.name, &project.key), (&name, &key));
    assert_eq!(project.description.as_deref(), Some(description.as_str()));
}

#[then(expr = "la cabecera muestra {string} con la clave {string} y sin descripción")]
fn head_shows_without(world: &mut UiWorld, name: String, key: String) {
    let project = page(world).project();
    assert_eq!((&project.name, &project.key), (&name, &key));
    assert_eq!(project.description, None);
}

#[then("el formulario del proyecto pide el nombre y la clave")]
fn form_misses(world: &mut UiWorld) {
    assert_eq!(form(world).name_error(), Some(NameError::Missing));
    assert_eq!(form(world).key_error(), Some(&KeyError::Missing));
}

#[then("no se envía ningún cambio del proyecto")]
fn nothing_edited(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::EditProject), 0);
}

#[then("no se envía ninguna petición para borrar el proyecto")]
fn nothing_deleted(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::DeleteProject), 0);
}

#[then(expr = "el formulario del proyecto dice que la clave {string} ya está usada")]
fn key_taken(world: &mut UiWorld, key: String) {
    assert_eq!(form(world).key_error(), Some(&KeyError::Taken(key)));
}

#[then("el formulario del proyecto dice que la descripción es demasiado larga")]
fn description_too_long(world: &mut UiWorld) {
    assert_eq!(
        form(world).description_error(),
        Some(DescriptionError::TooLong)
    );
}

#[then("el formulario del proyecto avisa de que alguien lo cambió mientras tanto")]
fn form_changed(world: &mut UiWorld) {
    assert_eq!(form(world).notice(), Some(DetailsNotice::ChangedMeanwhile));
    assert!(!page(world).dialog().unwrap().is_sending());
}

#[then(expr = "la dirección es la del backlog del proyecto {string}")]
fn address_is(world: &mut UiWorld, key: String) {
    let id = world
        .server
        .with_project(&key, |project| project.id.clone());
    assert_eq!(world.app().route(), &Route::ProjectBacklog(id));
}

#[then("el modal dice que esa no es la clave del proyecto")]
fn wrong_key(world: &mut UiWorld) {
    assert!(matches!(
        page(world).dialog(),
        Some(ProjectDialog::Delete { mismatch: true, .. })
    ));
}

#[then("el modal de borrar avisa del fallo")]
fn delete_failed(world: &mut UiWorld) {
    assert!(matches!(
        page(world).dialog(),
        Some(ProjectDialog::Delete {
            failure: Some(_),
            pending: None,
            ..
        })
    ));
}

#[then(expr = "está en Mis proyectos y ya no ve el proyecto {string}")]
fn project_gone(world: &mut UiWorld, key: String) {
    match world.app().screen() {
        Screen::Projects(list) => {
            assert!(!list.visible().is_empty());
            assert!(list.visible().iter().all(|project| project.key != key));
        }
        other => panic!("expected my projects, got {other:?}"),
    }
}
