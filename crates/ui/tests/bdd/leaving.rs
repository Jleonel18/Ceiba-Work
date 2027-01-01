//! Step definitions of leaving the organization (E18-9, D109).

use ceiba_ui::app::{Departure, DepartureKind};
use ceiba_ui::gateway::{GatewayError, OrganizationRole};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::organization::{
    LeaveDialog, LeaveNotice, MemberFilter, OrganizationDialog, OrganizationNotice,
};
use ceiba_ui::{Msg, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::screens::{member_row, organization};
use crate::support::{Call, refusal};

fn window(world: &UiWorld) -> &LeaveDialog {
    match organization(world).dialog() {
        Some(OrganizationDialog::Leave(window)) => window,
        other => panic!("the window to leave is not open: {other:?}"),
    }
}

fn left(organization: String) -> Departure {
    Departure {
        organization,
        kind: DepartureKind::Left,
    }
}

// On the server.

#[given(expr = "que {string} salió antes de {string} en el servidor")]
#[when(expr = "{string} sale de {string} en otra pestaña")]
fn leaves_on_server(world: &mut UiWorld, username: String, organization: String) {
    world.server.leave(&username, &organization);
}

#[given(expr = "que la respuesta a la salida se pierde")]
fn answer_lost(world: &mut UiWorld) {
    let mut lost = world.server.lost.borrow_mut();
    lost.push(Call::LeaveOrganization);
}

#[given(expr = "que la petición de salir no llega al servidor")]
fn never_arrives(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::LeaveOrganization, GatewayError::Unreachable);
}

#[given(expr = "que el servidor responde a la salida con el error {string}")]
fn refused(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::LeaveOrganization, refusal(code));
}

#[given(expr = "que el servidor falla una vez al consultar mis proyectos")]
fn projects_fail(world: &mut UiWorld) {
    // The first list is that of «Mis proyectos» only if it is opened.
    world
        .server
        .fail_next(Call::ListProjects, GatewayError::Unreachable);
}

#[given(expr = "que {string} desactivó su cuenta en el servidor")]
fn deactivated(world: &mut UiWorld, username: String) {
    world
        .server
        .with_account(&username, |account| account.deactivated = true);
}

#[when(expr = "{string} pasa a ser owner en el servidor en lugar de {string}")]
fn becomes_owner(world: &mut UiWorld, username: String, before: String) {
    world.server.hand_over(&before, &username);
}

#[then(expr = "{string} salió de {string} en el servidor")]
fn is_out(world: &mut UiWorld, username: String, organization: String) {
    let gone = world.server.gone.borrow();
    assert!(gone.contains(&(username, organization)));
}

// The window.

#[when(expr = "pulsa «Salir de la organización»")]
async fn opens(world: &mut UiWorld) {
    world.send(Msg::LeaveOrganizationPressed).await;
}

#[when(expr = "confirma que sale")]
async fn confirms(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[then(regex = r"^la ventana de salir (no )?avisa de que es la única organización que tiene$")]
fn says_it_is_the_only_one(world: &mut UiWorld, not: String) {
    assert_eq!(window(world).is_the_only_one(), not.is_empty());
}

#[then(expr = "la ventana de salir dice que pasan al owner los proyectos {string}")]
fn names(world: &mut UiWorld, keys: String) {
    let projects = window(world).projects().loaded().expect("not loaded");
    let named: Vec<&str> = projects.iter().map(|one| one.key.as_str()).collect();
    assert_eq!(named.join(", "), keys);
}

#[then(expr = "la ventana de salir dice que no pasa ningún proyecto")]
fn names_none(world: &mut UiWorld) {
    assert_eq!(window(world).projects(), &Loadable::Loaded(Vec::new()));
}

#[then(expr = "la ventana de salir dice que no pudo consultar los proyectos")]
fn could_not_name(world: &mut UiWorld) {
    assert_eq!(window(world).projects(), &Loadable::Failed);
    assert!(window(world).is_ready());
}

#[then(regex = r"^la ventana de salir avisa de que algo (falló|cambió)$")]
fn says_why_not(world: &mut UiWorld, what: String) {
    let window = window(world);
    assert!(window.is_ready());
    match window.notice() {
        Some(LeaveNotice::Failed(_)) => assert_eq!(what, "falló"),
        Some(LeaveNotice::ChangedMeanwhile) => assert_eq!(what, "cambió"),
        None => panic!("the window says nothing"),
    }
}

#[then(expr = "no se envía ninguna petición para salir")]
fn nothing_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::LeaveOrganization), 0);
}

#[then(expr = "se envía una sola petición para salir")]
fn sent_once(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::LeaveOrganization), 1);
}

// Afterwards.

#[then(expr = "ve la pantalla de quien salió de {string}")]
fn sees_they_left(world: &mut UiWorld, organization: String) {
    let departure = Some(left(organization));
    let screen = world.app().screen();
    assert_eq!(screen, &Screen::NotInOrganization { departure });
    assert!(world.app().session().is_none());
}

#[then(expr = "ve la pantalla de quien no tiene organización")]
fn sees_there_is_none(world: &mut UiWorld) {
    let screen = world.app().screen();
    assert_eq!(screen, &Screen::NotInOrganization { departure: None });
}

#[then(expr = "ve el aviso de que salió de {string}")]
fn told(world: &mut UiWorld, organization: String) {
    assert_eq!(world.app().no_longer_in(), Some(&left(organization)));
}

#[then(expr = "ve el aviso de que antes tiene que transferir la propiedad")]
fn told_to_transfer(world: &mut UiWorld) {
    let page = organization(world);
    assert_eq!(page.notice(), Some(&OrganizationNotice::OwnerMustTransfer));
    assert_eq!(page.role(), OrganizationRole::Owner);
}

// The people who left.

#[then(expr = "el filtro «Salieron» tiene {int}")]
fn gone_count(world: &mut UiWorld, count: usize) {
    assert_eq!(organization(world).count(MemberFilter::Left), count);
}

#[then(expr = "ve a {string} entre quienes salieron, sin su correo")]
fn among_gone(world: &mut UiWorld, username: String) {
    let page = organization(world);
    assert_eq!(page.filter(), MemberFilter::Left);
    let shown = page.visible();
    assert_eq!(shown.len(), 1);
    assert_eq!((&shown[0].username, &shown[0].email), (&username, &None));
}

#[then(expr = "la fila de {string} solo ofrece impedir que vuelva")]
fn only_expels(world: &mut UiWorld, username: String) {
    let page = organization(world);
    let member = member_row(page, &username);
    assert!(page.has_actions(member));
    assert_eq!(page.role_offer(member), None);
    assert!(!page.offers_reset_code(member));
    assert!(!world.app().offers_ownership(&username));
}

#[when(expr = "elige «Impedir que vuelva» en la fila de {string}")]
async fn keeps_out(world: &mut UiWorld, username: String) {
    world.send(Msg::ExpelPressed(username)).await;
    assert!(matches!(
        organization(world).dialog(),
        Some(OrganizationDialog::Expel { left: true, .. })
    ));
}

#[then(expr = "ve el aviso de que {string} puede tener aún el código del equipo")]
fn told_about_the_code(world: &mut UiWorld, username: String) {
    let notice = organization(world).notice();
    assert_eq!(notice, Some(&OrganizationNotice::Expelled(username)));
}
