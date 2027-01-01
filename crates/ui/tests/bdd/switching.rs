//! Step definitions of switching between organizations (E18-3, D106).

use ceiba_ui::app::{Departure, DepartureKind, Session};
use ceiba_ui::gateway::{GatewayError, OrganizationId, OrganizationRole, ProjectId};
use ceiba_ui::screens::project::ProjectView;
use ceiba_ui::{Msg, Route, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::Call;

fn session(world: &UiWorld) -> &Session {
    world.app().session().expect("nobody is signed in")
}

fn organization(world: &UiWorld, name: &str) -> OrganizationId {
    world.server.organizations.borrow()[name].clone()
}

#[given(expr = "que {string} es admin de {string}")]
fn is_admin_of(world: &mut UiWorld, username: String, organization: String) {
    let mut roles = world.server.roles.borrow_mut();
    roles.insert((username, organization), OrganizationRole::Admin);
}

#[given(expr = "que los avisos son de {string}")]
fn notified_in(world: &mut UiWorld, organization: String) {
    *world.server.notified_in.borrow_mut() = Some(organization);
}

#[when(expr = "elige la organización {string}")]
async fn chooses(world: &mut UiWorld, name: String) {
    let id = organization(world, &name);
    world.send(Msg::OrganizationChosen(id)).await;
}

/// The membership of `username`, as someone else leaves it meanwhile.
fn expelled(world: &UiWorld, username: &str, organization: String, expelled: bool) {
    world.server.with_account(username, |account| {
        account.organizations.insert(organization, expelled)
    });
}

#[given(expr = "que el servidor falla una vez al buscar el proyecto en {string}")]
fn fails_in(world: &mut UiWorld, organization: String) {
    *world.server.fails_in.borrow_mut() = Some(organization);
}

#[given(expr = "que la búsqueda del proyecto en otras organizaciones tarda")]
fn slow_finds(world: &mut UiWorld) {
    world.slow_finds = true;
}

fn project(world: &UiWorld, key: &str) -> ProjectId {
    world.server.with_project(key, |project| project.id.clone())
}

#[when(expr = "abre la dirección del proyecto {string}")]
async fn opens_project(world: &mut UiWorld, key: String) {
    let id = project(world, &key);
    world.go(Route::Project(id)).await;
}

#[when(expr = "abre la dirección con la clave {string}")]
async fn opens_key(world: &mut UiWorld, key: String) {
    world.go(Route::Project(ProjectId(key))).await;
}

#[when(expr = "abre el enlace a los miembros del proyecto {string}")]
async fn opens_members(world: &mut UiWorld, key: String) {
    let id = project(world, &key);
    world.go(Route::ProjectMembers(id)).await;
}

#[then(expr = "ve los miembros del proyecto {string}")]
fn sees_members(world: &mut UiWorld, key: String) {
    let id = project(world, &key);
    assert_eq!(world.app().route(), &Route::ProjectMembers(id.clone()));
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => assert_eq!(page.project().id, id),
        other => panic!("expected the project, got {other:?}"),
    }
}

#[then(expr = "ve que el proyecto no existe")]
fn sees_no_project(world: &mut UiWorld) {
    let screen = world.app().screen();
    assert!(matches!(screen, Screen::Project(ProjectView::NotFound)));
}

#[then(expr = "ve que el proyecto no se pudo abrir")]
fn sees_failure(world: &mut UiWorld) {
    let screen = world.app().screen();
    assert!(matches!(screen, Screen::Project(ProjectView::Failed(_))));
}

#[when(expr = "en el servidor expulsan a {string} de {string}")]
fn is_expelled(world: &mut UiWorld, username: String, organization: String) {
    expelled(world, &username, organization, true);
}

#[when(expr = "en el servidor readmiten a {string} en {string}")]
fn is_readmitted(world: &mut UiWorld, username: String, organization: String) {
    expelled(world, &username, organization, false);
}

#[when(expr = "el servidor no puede decir a qué organizaciones pertenece")]
fn cannot_say(world: &mut UiWorld) {
    world.server.fail_next(Call::Me, GatewayError::Unreachable);
}

#[when(expr = "{string} inicia sesión en otra pestaña")]
fn signs_in_elsewhere(world: &mut UiWorld, username: String) {
    world.server.open_session(&username, None);
}

#[then(expr = "ve el aviso de que dejó de pertenecer a {string}")]
fn told_of_the_expulsion(world: &mut UiWorld, organization: String) {
    let expelled = Departure {
        organization,
        kind: DepartureKind::Expelled,
    };
    assert_eq!(world.app().no_longer_in(), Some(&expelled));
}

#[then(expr = "ya no ve el aviso de que dejó de pertenecer a una organización")]
fn no_longer_told(world: &mut UiWorld) {
    assert_eq!(world.app().no_longer_in(), None);
}

#[when(expr = "{string} abre la interfaz con su sesión en este navegador")]
async fn someone_else_opens(world: &mut UiWorld, username: String) {
    world.server.open_session(&username, None);
    world.reload().await;
}

#[then(expr = "el menú ofrece estas organizaciones:")]
fn offers(world: &mut UiWorld, step: &Step) {
    let session = session(world);
    let offered: Vec<Vec<String>> = session
        .organizations()
        .into_iter()
        .map(|one| {
            let role = match one.role {
                OrganizationRole::Owner => "owner",
                OrganizationRole::Admin => "admin",
                OrganizationRole::Member => "miembro",
            };
            let open = one.id == session.organization.id;
            vec![
                one.name.clone(),
                role.to_owned(),
                if open { "sí" } else { "" }.to_owned(),
            ]
        })
        .collect();
    let table = step.table.as_ref().expect("a table");
    assert_eq!(offered, table.rows[1..]);
}

#[then(expr = "el menú no ofrece cambiar de organización")]
fn offers_none(world: &mut UiWorld) {
    assert!(session(world).others.is_empty());
}

#[then(expr = "trabaja en {string} como admin")]
fn works_as_admin(world: &mut UiWorld, name: String) {
    let open = &session(world).organization;
    assert_eq!(open.name, name);
    assert_eq!(open.role, OrganizationRole::Admin);
}
