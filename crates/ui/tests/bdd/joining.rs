//! Step definitions of joining another organization (E18-2, D105).

use ceiba_ui::Msg;
use ceiba_ui::app::Screen;
use ceiba_ui::gateway::OrganizationRole;
use ceiba_ui::screens::join_organization::{JoinOrganizationDialog, JoinOrganizationNotice};
use ceiba_ui::screens::projects::ListStatus;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, refusal};

fn dialog(world: &UiWorld) -> &JoinOrganizationDialog {
    world
        .app()
        .join_organization()
        .expect("the window to join an organization is closed")
}

#[given(expr = "que el servidor responde al unirse a una organización con el error {string}")]
fn refused(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::JoinOrganization, refusal(code));
}

#[given(expr = "que la respuesta al unirse a una organización se pierde")]
fn answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::JoinOrganization);
}

#[when(expr = "pulsa «Unirse a otra organización»")]
async fn opens(world: &mut UiWorld) {
    world.send(Msg::JoinOrganizationPressed).await;
}

#[when(expr = "escribe el código de la organización {string}")]
async fn writes(world: &mut UiWorld, code: String) {
    world.send(Msg::JoinOrganizationCodeChanged(code)).await;
}

#[when(expr = "confirma que se une a la organización")]
async fn confirms(world: &mut UiWorld) {
    world.send(Msg::JoinOrganizationSubmitted).await;
}

#[when(expr = "cierra la ventana para unirse")]
async fn closes(world: &mut UiWorld) {
    world.send(Msg::JoinOrganizationClosed).await;
}

#[then(expr = "la ventana para unirse está cerrada")]
fn is_closed(world: &mut UiWorld) {
    assert_eq!(world.app().join_organization(), None);
}

#[then(expr = "la ventana para unirse avisa de que pertenecerá a dos organizaciones")]
fn warns_of_two(world: &mut UiWorld) {
    dialog(world);
    assert!(world.app().joins_a_second_organization());
}

#[then(expr = "la ventana para unirse no avisa de que pertenecerá a dos organizaciones")]
fn does_not_warn_of_two(world: &mut UiWorld) {
    dialog(world);
    assert!(!world.app().joins_a_second_organization());
}

#[then(expr = "la ventana para unirse pide el código")]
fn asks_for_the_code(world: &mut UiWorld) {
    assert!(dialog(world).is_missing());
}

#[then(expr = "el código de la ventana para unirse es {string}")]
fn code_is(world: &mut UiWorld, code: String) {
    assert_eq!(dialog(world).code(), code);
    assert!(!dialog(world).is_sending());
}

#[then(
    regex = r"^la ventana para unirse avisa (de que el código no es correcto|de que ya es miembro|de que fue expulsado de ella|de que algo falló)$"
)]
fn says(world: &mut UiWorld, notice: String) {
    let said = dialog(world).notice();
    match notice.as_str() {
        "de que el código no es correcto" => {
            assert_eq!(said, Some(JoinOrganizationNotice::WrongCode));
        }
        "de que ya es miembro" => assert_eq!(said, Some(JoinOrganizationNotice::AlreadyMember)),
        "de que fue expulsado de ella" => {
            assert_eq!(said, Some(JoinOrganizationNotice::Expelled));
        }
        _ => assert!(matches!(said, Some(JoinOrganizationNotice::Failed(_)))),
    }
}

#[then(expr = "no se envía ninguna petición para unirse a una organización")]
fn nothing_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::JoinOrganization), 0);
}

#[then(expr = "se envió una petición para unirse a una organización")]
fn sent_once(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::JoinOrganization), 1);
}

#[then(expr = "trabaja en {string} como miembro")]
fn works_in(world: &mut UiWorld, name: String) {
    let session = world.app().session().expect("nobody is signed in");
    assert_eq!(session.organization.name, name);
    assert_eq!(
        session.organization.id,
        world.server.organizations.borrow()[&name]
    );
    assert_eq!(session.organization.role, OrganizationRole::Member);
}

#[then(expr = "ve Mis proyectos sin ningún proyecto")]
fn no_projects(world: &mut UiWorld) {
    let Screen::Projects(list) = world.app().screen() else {
        panic!("not in «Mis proyectos»");
    };
    assert_eq!(list.status(), &ListStatus::Loaded(Vec::new()));
}
