//! Step definitions of switching between organizations (E18-3, D106).

use ceiba_ui::Msg;
use ceiba_ui::app::Session;
use ceiba_ui::gateway::{OrganizationId, OrganizationRole};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;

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

#[when(expr = "en el servidor expulsan a {string} de {string}")]
fn is_expelled(world: &mut UiWorld, username: String, organization: String) {
    expelled(world, &username, organization, true);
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
