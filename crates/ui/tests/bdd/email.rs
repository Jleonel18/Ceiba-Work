//! Steps of choosing what arrives by email (E15-3) and of the address of an
//! issue, where the emails lead (E15-2).

use ceiba_ui::gateway::{BoardIssue, EmailSettings, GatewayError, IssueId};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::email::{EmailNotice, Emails};
use ceiba_ui::screens::project::ProjectView;
use ceiba_ui::{Language, Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::screens::account;
use crate::support::Call;

fn emails(world: &UiWorld) -> &Emails {
    account(world).emails()
}

fn settings(world: &UiWorld) -> &EmailSettings {
    emails(world).settings().loaded().expect("the emails")
}

fn language(tag: &str) -> Language {
    [Language::Spanish, Language::English]
        .into_iter()
        .find(|known| known.tag() == tag)
        .unwrap()
}

#[given("que el servidor falla una vez al dar los correos")]
fn load_fails(world: &mut UiWorld) {
    let lost = GatewayError::Unreachable;
    world.server.fail_next(Call::Emails, lost);
}

#[given("que el servidor falla una vez al guardar los correos")]
fn save_fails(world: &mut UiWorld) {
    let lost = GatewayError::Unreachable;
    world.server.fail_next(Call::SaveEmails, lost);
}

#[when("el servidor tarda en guardar los correos")]
fn slow(world: &mut UiWorld) {
    world.slow = true;
}

#[when("el servidor contesta sobre los correos")]
async fn answers(world: &mut UiWorld) {
    world.release().await;
}

#[when(expr = "elige los correos en {string}")]
async fn chooses_language(world: &mut UiWorld, tag: String) {
    world.send(Msg::EmailLanguageChosen(language(&tag))).await;
}

#[when("deja de querer correos")]
async fn wants_none(world: &mut UiWorld) {
    world.send(Msg::EmailsWanted(false)).await;
}

#[when("vuelve a querer correos")]
async fn wants_them(world: &mut UiWorld) {
    world.send(Msg::EmailsWanted(true)).await;
}

#[then("no ve la sección de correos")]
fn section_hidden(world: &mut UiWorld) {
    assert!(!emails(world).is_shown());
}

#[then(expr = "ve que recibe correos en {string} en {string}")]
fn gets(world: &mut UiWorld, tag: String, address: String) {
    assert!(emails(world).is_shown());
    let settings = settings(world);
    assert!(settings.wanted);
    assert_eq!(settings.language, language(&tag));
    assert_eq!(settings.address.as_deref(), Some(address.as_str()));
}

#[then("ve que no recibe correos")]
fn gets_none(world: &mut UiWorld) {
    assert!(emails(world).is_shown());
    assert!(!settings(world).wanted);
}

#[then("ve que el servidor aún no puede enviarlos")]
fn cannot_send(world: &mut UiWorld) {
    assert!(!settings(world).can_send);
}

#[then("ve que los correos se guardaron")]
fn saved(world: &mut UiWorld) {
    assert!(!emails(world).is_saving());
    assert_eq!(emails(world).notice(), Some(EmailNotice::Saved));
}

#[then("ve que los correos no se guardaron")]
fn not_saved(world: &mut UiWorld) {
    let notice = emails(world).notice();
    assert!(matches!(notice, Some(EmailNotice::Failed(_))));
}

#[then(expr = "el servidor guardó los correos {int} veces y no los quiere, en {string}")]
fn server_saved(world: &mut UiWorld, times: usize, tag: String) {
    assert_eq!(world.server.count(Call::SaveEmails), times);
    assert_eq!(world.server.emails.get(), Some((false, language(&tag))));
}

#[then("ve que los correos no se cargaron")]
fn load_failed(world: &mut UiWorld) {
    assert!(emails(world).is_shown());
    assert_eq!(*emails(world).settings(), Loadable::Failed);
}

/// The address of an issue of the project of this key.
fn address(world: &UiWorld, project: &str, issue: impl Fn(&BoardIssue) -> bool) -> Route {
    world.server.with_project(project, |project| {
        let found = project.issues.iter().find(|one| issue(one));
        let gone = IssueId("gone".to_owned());
        Route::Issue(
            project.id.clone(),
            found.map_or(gone, |found| found.id.clone()),
        )
    })
}

#[when(expr = "abre el enlace de la tarea {string}")]
async fn opens_link(world: &mut UiWorld, key: String) {
    let project = key.split('-').next().unwrap();
    let route = address(world, project, |issue| issue.key == key);
    world.go(route).await;
}

#[when(expr = "abre el enlace de una tarea eliminada del proyecto {string}")]
async fn opens_dead_link(world: &mut UiWorld, project: String) {
    let route = address(world, &project, |_| false);
    world.go(route).await;
}

#[when(expr = "{string} entra con su contraseña")]
async fn signs_in(world: &mut UiWorld, username: String) {
    let password = world.server.accounts.borrow()[&username].password.clone();
    world.send(Msg::UsernameChanged(username)).await;
    world.send(Msg::PasswordChanged(password)).await;
    world.send(Msg::LogInPressed).await;
}

#[then(expr = "ve el tablero del proyecto {string} sin ninguna tarea abierta")]
fn only_board(world: &mut UiWorld, project: String) {
    let id = world
        .server
        .with_project(&project, |project| project.id.clone());
    assert_eq!(*world.app().route(), Route::Project(id));
    let Screen::Project(ProjectView::Loaded(page)) = world.app().screen() else {
        panic!("expected an open project");
    };
    assert!(page.board().panel().is_none());
}
