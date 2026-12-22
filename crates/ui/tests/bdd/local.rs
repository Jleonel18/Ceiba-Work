use ceiba_ui::gateway::{GatewayError, OrganizationRole};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::entry::{EntryField, EntryKind, EntryNotice};
use ceiba_ui::screens::project::{ProjectTab, ProjectView};
use ceiba_ui::{Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, DEFAULT_PASSWORD};

fn open_local_workspace(world: &UiWorld, organization: &str, username: &str) {
    world.server.add_organization(organization);
    world
        .server
        .add_account(username, organization, DEFAULT_PASSWORD);
    world.server.with_account(username, |account| {
        account.role = OrganizationRole::Owner;
    });
    *world.server.local_account.borrow_mut() = Some(username.to_owned());
}

#[given("un escritorio en modo local sin abrir")]
fn local_workspace_closed(world: &mut UiWorld) {
    world.server.local.set(true);
}

#[given(expr = "un escritorio en modo local abierto como {string}")]
fn local_workspace_open(world: &mut UiWorld, username: String) {
    world.server.local.set(true);
    open_local_workspace(world, "Mi taller", &username);
}

#[given(expr = "que otra ventana abre el espacio como {string} mientras tanto")]
fn other_window_opens_workspace(world: &mut UiWorld, username: String) {
    world.other_window_opens = Some(username);
}

#[when(expr = "escribe la organización {string} y el usuario {string} en el primer arranque")]
async fn writes_workspace(world: &mut UiWorld, organization: String, username: String) {
    world.typed_entry = vec![
        (EntryField::OrganizationName, organization.clone()),
        (EntryField::Username, username.clone()),
    ];
    world
        .send(Msg::EntryChanged(
            EntryField::OrganizationName,
            organization.clone(),
        ))
        .await;
    world
        .send(Msg::EntryChanged(EntryField::Username, username.clone()))
        .await;
    if let Some(other_username) = world.other_window_opens.take() {
        assert_eq!(other_username, username);
        open_local_workspace(world, &organization, &other_username);
    }
}

#[when("pulsa «Empezar»")]
async fn starts_workspace(world: &mut UiWorld) {
    world.send(Msg::EntrySubmitted).await;
}

#[then("ve la pantalla del primer arranque")]
fn sees_first_launch(world: &mut UiWorld) {
    match world.app().screen() {
        Screen::Entry(form) => assert_eq!(form.kind(), EntryKind::Workspace),
        other => panic!("expected the first-launch screen, got {other:?}"),
    }
    assert_eq!(world.app().route(), &Route::Setup);
}

#[then("ve Mis proyectos")]
fn sees_projects(world: &mut UiWorld) {
    assert!(matches!(world.app().screen(), Screen::Projects(_)));
    assert_eq!(world.app().route(), &Route::Projects);
}

#[then("no se pidió iniciar sesión")]
fn no_login_requested(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::LogIn), 0);
}

#[then("no se pidió cerrar la sesión")]
fn no_log_out_requested(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::LogOut), 0);
}

#[then("la interfaz está en modo local")]
fn interface_is_local(world: &mut UiWorld) {
    assert!(world.app().is_local());
}

#[then("la interfaz no está en modo local")]
fn interface_is_not_local(world: &mut UiWorld) {
    assert!(!world.app().is_local());
}

#[when(expr = "abre los miembros del proyecto {string}")]
async fn opens_project_members(world: &mut UiWorld, key: String) {
    let project = world
        .server
        .with_project(&key, |project| project.id.clone());
    world.go(Route::ProjectMembers(project)).await;
}

#[then(regex = r#"^ve el tablero del proyecto "([^"]*)"$"#)]
fn sees_project_board(world: &mut UiWorld, key: String) {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => {
            assert_eq!(page.project().key, key);
            assert_eq!(page.tab(), ProjectTab::Board);
            assert_eq!(
                world.app().route(),
                &Route::Project(page.project().id.clone())
            );
        }
        other => panic!("expected the board of project {key}, got {other:?}"),
    }
}

#[then(expr = "puede asignarla a {string}")]
fn can_assign_local_account(world: &mut UiWorld, username: String) {
    let members = match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => match page.members() {
            Loadable::Loaded(members) => members,
            other => panic!("project members are not loaded: {other:?}"),
        },
        other => panic!("expected an open project, got {other:?}"),
    };
    assert!(members.iter().any(|member| member.username == username));
}

#[then("no se pidieron los miembros del proyecto")]
fn no_project_members_requested(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ListProjectMembers), 0);
}

#[given(expr = "que el servidor responde una vez a los proyectos con el error {string}")]
fn listing_answers_once(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::ListProjects, crate::support::refusal(code));
}

#[given("que el servidor falla una vez al decir cuál es la cuenta")]
fn me_fails_once(world: &mut UiWorld) {
    world.server.fail_next(Call::Me, GatewayError::Unreachable);
}

#[then("ve la pantalla del primer arranque con el aviso de que algo salió mal")]
fn sees_first_launch_unexpected(world: &mut UiWorld) {
    match world.app().screen() {
        Screen::Entry(form) => {
            assert_eq!(form.kind(), EntryKind::Workspace);
            assert!(
                matches!(form.notice(), Some(EntryNotice::Failed(_))),
                "expected a failure, got {:?}",
                form.notice()
            );
        }
        other => panic!("expected the first-launch screen, got {other:?}"),
    }
    assert_eq!(world.app().route(), &Route::Setup);
}
