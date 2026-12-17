//! Steps of the errors a person understands (E19-3): the kind of a failure
//! comes from the HTTP status, and a failure of the system carries the
//! identifier of its request as the code to report it.

use ceiba_ui::gateway::{Failure, GatewayError, RequestId};
use ceiba_ui::screens::board::IssueFormNotice;
use ceiba_ui::screens::create::CreateNotice;
use ceiba_ui::screens::login::LoginNotice;
use ceiba_ui::screens::organization::CopyTarget;
use ceiba_ui::{Msg, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::Call;

/// The call a scenario names.
fn call(words: &str) -> Call {
    match words {
        "a crear el proyecto" => Call::CreateProject,
        "al inicio de sesión" => Call::LogIn,
        "a la siguiente creación de una tarea" => Call::CreateIssue,
        other => panic!("unknown call {other:?}"),
    }
}

fn request_id(text: &str) -> RequestId {
    RequestId::parse(text).expect("a well-formed request identifier")
}

/// A failure of the system with this code, if any, and whether its outcome
/// is unknown (an answer that could not be read).
fn system(id: Option<&str>, outcome_unknown: bool) -> Failure {
    Failure::System {
        request_id: id.map(request_id),
        outcome_unknown,
    }
}

#[given(
    regex = r#"^que el servidor responde (a crear el proyecto|al inicio de sesión|a la siguiente creación de una tarea) con el estado (\d{3}) y el error "([a-z_]+)"$"#
)]
fn answers_with_status(world: &mut UiWorld, words: String, status: u16, code: String) {
    world
        .server
        .fail_next(call(&words), GatewayError::refused(status, code));
}

#[given(
    regex = r#"^que el servidor responde (a crear el proyecto|al inicio de sesión|a la siguiente creación de una tarea) con el estado (\d{3}), el error "([a-z_]+)" y el identificador "([0-9a-f]+)"$"#
)]
fn answers_with_id(world: &mut UiWorld, words: String, status: u16, code: String, id: String) {
    world.server.fail_next(
        call(&words),
        GatewayError::refused(status, code).with_request_id(Some(request_id(&id))),
    );
}

#[given(
    regex = r#"^que el servidor responde (a crear el proyecto|al inicio de sesión|a la siguiente creación de una tarea) con el estado (\d{3}), un cuerpo que no se puede leer y el identificador "([0-9a-f]+)"$"#
)]
fn unreadable_with_id(world: &mut UiWorld, words: String, status: u16, id: String) {
    world.server.fail_next(
        call(&words),
        GatewayError::refused(status, GatewayError::UNREADABLE)
            .with_request_id(Some(request_id(&id))),
    );
}

#[given(
    regex = r"^que el servidor responde (a crear el proyecto|al inicio de sesión|a la siguiente creación de una tarea) con el estado (\d{3}), un cuerpo que no se puede leer y sin identificador$"
)]
fn unreadable_without_id(world: &mut UiWorld, words: String, status: u16) {
    world.server.fail_next(
        call(&words),
        GatewayError::refused(status, GatewayError::UNREADABLE),
    );
}

#[given(regex = r"^que el servidor no responde (a crear el proyecto|al inicio de sesión)$")]
fn no_answer(world: &mut UiWorld, words: String) {
    world
        .server
        .fail_next(call(&words), GatewayError::Unreachable);
}

#[when("pulsa «Copiar código» en el aviso")]
async fn copy_failure_code(world: &mut UiWorld) {
    // The button belongs to the notice: it copies the code the notice shows.
    let Some(CreateNotice::Failed(Failure::System {
        request_id: Some(id),
        ..
    })) = create_notice(world)
    else {
        panic!("no code on the notice: {:?}", create_notice(world));
    };
    world
        .send(Msg::CopyPressed(CopyTarget::FailureCode(id)))
        .await;
    assert!(world.app().failure_code_copied(id));
}

/// The kind the words of a scenario name.
fn kind(words: &str) -> Failure {
    match words {
        "un dato que puede corregir" => Failure::Invalid,
        "que no tiene permiso" => Failure::NotAllowed,
        "que eso ya no existe" => Failure::NotFound,
        "que alguien lo cambió antes" => Failure::ChangedMeanwhile,
        "que no pudo llegar al servidor" => Failure::Unreachable,
        other => panic!("unknown kind {other:?}"),
    }
}

fn create_notice(world: &UiWorld) -> Option<CreateNotice> {
    world
        .app()
        .create_dialog()
        .expect("the dialog to create a project is not open")
        .notice()
}

fn login_notice(world: &UiWorld) -> Option<LoginNotice> {
    match world.app().screen() {
        Screen::Login(form) => form.notice(),
        other => panic!("expected the login screen, got {other:?}"),
    }
}

fn issue_notice(world: &UiWorld) -> Option<IssueFormNotice> {
    match world.app().screen() {
        Screen::Project(ceiba_ui::screens::project::ProjectView::Loaded(page)) => page
            .board()
            .creating()
            .expect("the modal of a new issue is not open")
            .notice(),
        other => panic!("expected a project, got {other:?}"),
    }
}

#[then(
    regex = r"^ve dentro del modal el aviso de (un dato que puede corregir|que no tiene permiso|que eso ya no existe|que alguien lo cambió antes|que no pudo llegar al servidor)$"
)]
fn create_kind(world: &mut UiWorld, words: String) {
    assert_eq!(
        create_notice(world),
        Some(CreateNotice::Failed(kind(&words)))
    );
}

#[then("ve dentro del modal el aviso de un fallo del sistema")]
fn create_system(world: &mut UiWorld) {
    assert!(
        matches!(
            create_notice(world),
            Some(CreateNotice::Failed(Failure::System { .. }))
        ),
        "expected a failure of the system, got {:?}",
        create_notice(world)
    );
}

#[then(expr = "ve dentro del modal el aviso de un fallo del sistema con el código {string}")]
fn create_system_with_code(world: &mut UiWorld, id: String) {
    assert_eq!(
        create_notice(world),
        Some(CreateNotice::Failed(system(Some(&id), false)))
    );
}

#[then("ve dentro del modal el aviso de un fallo del sistema sin código")]
fn create_system_without_code(world: &mut UiWorld) {
    assert_eq!(
        create_notice(world),
        Some(CreateNotice::Failed(system(None, true)))
    );
}

#[then("no ve ningún aviso dentro del modal")]
fn create_no_notice(world: &mut UiWorld) {
    assert_eq!(create_notice(world), None);
}

#[then(expr = "ve el aviso de un fallo del sistema con el código {string}")]
fn login_system_with_code(world: &mut UiWorld, id: String) {
    assert_eq!(
        login_notice(world),
        Some(LoginNotice::Failed(system(Some(&id), false)))
    );
}

#[then("ve el aviso de que no pudo llegar al servidor")]
fn login_unreachable(world: &mut UiWorld) {
    assert_eq!(
        login_notice(world),
        Some(LoginNotice::Failed(Failure::Unreachable))
    );
}

#[then(expr = "el modal de la tarea avisa de un fallo del sistema con el código {string}")]
fn issue_system_with_code(world: &mut UiWorld, id: String) {
    assert_eq!(
        issue_notice(world),
        Some(IssueFormNotice::Failed(system(Some(&id), false)))
    );
}

#[then(
    expr = "ve dentro del modal el aviso de un fallo del sistema que quizá se hizo, con el código {string}"
)]
fn create_unknown_with_code(world: &mut UiWorld, id: String) {
    assert_eq!(
        create_notice(world),
        Some(CreateNotice::Failed(system(Some(&id), true)))
    );
}

#[then(expr = "el modal de la tarea avisa de que quizá se creó, con el código {string}")]
fn issue_unknown_with_code(world: &mut UiWorld, id: String) {
    assert_eq!(
        issue_notice(world),
        Some(IssueFormNotice::Failed(system(Some(&id), true)))
    );
}
