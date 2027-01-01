//! Step definitions of changing the name of the organization (E18-8, D108).

use ceiba_ui::Msg;
use ceiba_ui::gateway::GatewayError;
use ceiba_ui::screens::create::NameError;
use ceiba_ui::screens::organization::{
    OrganizationDialog, OrganizationNotice, RenameForm, RenameNotice,
};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::screens::organization;
use crate::support::{Call, refusal};

fn form(world: &UiWorld) -> &RenameForm {
    match organization(world).dialog() {
        Some(OrganizationDialog::Rename(form)) => form,
        other => panic!("the window of the name is not open: {other:?}"),
    }
}

#[given(expr = "que el servidor responde al cambio de nombre con el error {string}")]
fn refused(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::RenameOrganization, refusal(code));
}

#[given(expr = "que la respuesta al cambio de nombre se pierde")]
fn answer_lost(world: &mut UiWorld) {
    let mut lost = world.server.lost.borrow_mut();
    lost.push(Call::RenameOrganization);
}

#[when(expr = "el servidor falla una vez al decir quién soy")]
fn me_fails(world: &mut UiWorld) {
    world.server.fail_next(Call::Me, GatewayError::Unreachable);
}

#[when(expr = "en el servidor la organización {string} pasa a llamarse {string}")]
fn renamed_on_server(world: &mut UiWorld, before: String, after: String) {
    world.server.rename(&before, &after);
}

#[when(expr = "pulsa «Cambiar nombre»")]
async fn opens(world: &mut UiWorld) {
    world.send(Msg::RenameOrganizationPressed).await;
}

#[when(expr = "escribe el nombre nuevo {string}")]
async fn writes(world: &mut UiWorld, name: String) {
    world.send(Msg::OrganizationNameChanged(name)).await;
}

#[when(expr = "guarda el nombre de la organización")]
async fn saves(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[then(expr = "la ventana del nombre tiene escrito {string}")]
fn is_written(world: &mut UiWorld, name: String) {
    assert_eq!(form(world).name(), name);
}

#[then(
    regex = r"^la ventana del nombre (no avisa de nada|avisa de que falta|avisa de que es demasiado largo|avisa de que alguien lo cambió|avisa de que algo falló)$"
)]
fn says(world: &mut UiWorld, what: String) {
    let form = form(world);
    assert!(!form.is_sending());
    let (error, notice) = (form.name_error(), form.notice());
    match what.as_str() {
        "no avisa de nada" => assert_eq!((error, notice), (None, None)),
        "avisa de que falta" => assert_eq!(error, Some(NameError::Missing)),
        "avisa de que es demasiado largo" => assert_eq!(error, Some(NameError::TooLong)),
        "avisa de que alguien lo cambió" => {
            assert_eq!(notice, Some(&RenameNotice::ChangedMeanwhile(None)));
        }
        _ => assert!(matches!(notice, Some(RenameNotice::Failed(_)))),
    }
}

#[then(expr = "la ventana del nombre avisa de que ahora se llama {string}")]
fn says_the_name(world: &mut UiWorld, name: String) {
    let changed = RenameNotice::ChangedMeanwhile(Some(name));
    assert_eq!(form(world).notice(), Some(&changed));
}

#[then(expr = "ve el aviso de que la organización cambió de nombre")]
fn told(world: &mut UiWorld) {
    let notice = organization(world).notice();
    assert_eq!(notice, Some(&OrganizationNotice::Renamed));
}

#[then(expr = "la organización abierta se llama {string}")]
fn is_named(world: &mut UiWorld, name: String) {
    let session = world.app().session().expect("nobody is signed in");
    assert_eq!(session.organization.name, name);
}

#[then(expr = "en el servidor la organización se llama {string}")]
fn is_named_on_server(world: &mut UiWorld, name: String) {
    let organizations = world.server.organizations.borrow();
    assert_eq!(organizations.keys().collect::<Vec<_>>(), [&name]);
}

#[then(expr = "no se envía ninguna petición para cambiar el nombre")]
fn nothing_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::RenameOrganization), 0);
}

#[then(expr = "se envía una sola petición para cambiar el nombre")]
fn sent_once(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::RenameOrganization), 1);
}
