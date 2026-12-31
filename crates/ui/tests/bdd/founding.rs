//! Step definitions of founding one's own organization (E18-1, D107).

use ceiba_ui::Msg;
use ceiba_ui::gateway::OrganizationRole;
use ceiba_ui::screens::create::NameError;
use ceiba_ui::screens::found_organization::{FoundOrganizationDialog, FoundOrganizationNotice};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, refusal};

fn dialog(world: &UiWorld) -> &FoundOrganizationDialog {
    world
        .app()
        .found_organization()
        .expect("the window to found an organization is closed")
}

#[given(expr = "que el servidor no deja crear organizaciones")]
#[when(expr = "el servidor deja de permitir crear organizaciones")]
fn server_does_not_allow(world: &mut UiWorld) {
    world.server.no_founding.set(true);
}

#[given(expr = "que el servidor responde al crear una organización con el error {string}")]
fn refused(world: &mut UiWorld, code: String) {
    world.server.fail_next(Call::FoundAnother, refusal(code));
}

#[given(expr = "que la respuesta al crear una organización se pierde")]
fn answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::FoundAnother);
}

#[when(expr = "pulsa «Crear una organización»")]
async fn opens(world: &mut UiWorld) {
    world.send(Msg::FoundOrganizationPressed).await;
}

#[when(expr = "escribe el nombre de su organización {string}")]
async fn writes(world: &mut UiWorld, name: String) {
    world.send(Msg::FoundOrganizationNameChanged(name)).await;
}

#[when(expr = "confirma que crea la organización")]
async fn confirms(world: &mut UiWorld) {
    world.send(Msg::FoundOrganizationSubmitted).await;
}

#[when(expr = "cierra la ventana para crear una organización")]
async fn closes(world: &mut UiWorld) {
    world.send(Msg::FoundOrganizationClosed).await;
}

#[then(expr = "la ventana para crear una organización está cerrada")]
fn is_closed(world: &mut UiWorld) {
    assert_eq!(world.app().found_organization(), None);
}

#[then(expr = "el nombre de la ventana para crear una organización es {string}")]
fn name_is(world: &mut UiWorld, name: String) {
    assert_eq!(dialog(world).name(), name);
    assert!(!dialog(world).is_sending());
}

#[then(
    regex = r"^la ventana para crear una organización avisa (de que falta el nombre|de que el nombre es demasiado largo|de que ya tiene el máximo|de que quizá ya se creó|de que algo falló)$"
)]
fn says(world: &mut UiWorld, what: String) {
    let (error, notice) = (dialog(world).name_error(), dialog(world).notice());
    match what.as_str() {
        "de que falta el nombre" => assert_eq!(error, Some(NameError::Missing)),
        "de que el nombre es demasiado largo" => assert_eq!(error, Some(NameError::TooLong)),
        "de que ya tiene el máximo" => {
            assert_eq!(notice, Some(FoundOrganizationNotice::LimitReached));
        }
        "de que quizá ya se creó" => {
            assert_eq!(notice, Some(FoundOrganizationNotice::OutcomeUnknown));
        }
        _ => assert!(matches!(notice, Some(FoundOrganizationNotice::Failed(_)))),
    }
}

#[then(expr = "no se envía ninguna petición para crear una organización")]
fn nothing_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::FoundAnother), 0);
}

#[then(expr = "se envió una petición para crear una organización")]
fn sent_once(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::FoundAnother), 1);
}

#[then(expr = "trabaja en {string} como owner")]
fn works_as_owner(world: &mut UiWorld, name: String) {
    let session = world.app().session().expect("nobody is signed in");
    assert_eq!(session.organization.name, name);
    assert_eq!(session.organization.role, OrganizationRole::Owner);
    let id = &world.server.organizations.borrow()[&name];
    assert_eq!(&session.organization.id, id);
}

#[then(expr = "ve el aviso de que {string} es suya")]
fn told(world: &mut UiWorld, name: String) {
    assert_eq!(world.app().just_founded(), Some(name.as_str()));
}

#[then(expr = "ya no ve el aviso de que la organización es suya")]
fn no_longer_told(world: &mut UiWorld) {
    assert_eq!(world.app().just_founded(), None);
}

#[then(expr = "se ofrece crear una organización")]
fn offered(world: &mut UiWorld) {
    assert!(world.app().offers_founding());
}

#[then(expr = "no se ofrece crear una organización")]
fn not_offered(world: &mut UiWorld) {
    assert!(!world.app().offers_founding());
}
