//! Step definitions of deactivating and reactivating one's own account
//! (E1-10, D103).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{Failure, GatewayError};
use ceiba_ui::screens::account::{Deactivation, DeactivationProblem};
use ceiba_ui::screens::login::LoginNotice;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::screens::{account, member_row, organization};
use crate::steps::login;
use crate::support::{Call, refusal};

fn window(world: &UiWorld) -> &Deactivation {
    account(world)
        .deactivation()
        .expect("the window is not open")
}

// On the server.

#[given(expr = "que {string} desactivó su cuenta")]
fn deactivated(world: &mut UiWorld, username: String) {
    world
        .server
        .with_account(&username, |account| account.deactivated = true);
}

#[then(regex = r#"^la cuenta de "([^"]*)" está (activa|desactivada) en el servidor$"#)]
fn on_server(world: &mut UiWorld, username: String, state: String) {
    let accounts = world.server.accounts.borrow();
    assert_eq!(accounts[&username].deactivated, state == "desactivada");
}

#[when(expr = "en el servidor {string} le pasa la propiedad a {string}")]
fn handed_over(world: &mut UiWorld, owner: String, recipient: String) {
    world.server.hand_over(&owner, &recipient);
}

#[given(
    regex = r#"^que el servidor responde a (desactivar|reactivar) la cuenta con el error "([a-z_]+)"$"#
)]
fn refuses(world: &mut UiWorld, call: String, code: String) {
    let call = if call == "desactivar" {
        Call::DeactivateAccount
    } else {
        Call::ReactivateAccount
    };
    world.server.fail_next(call, refusal(code));
}

#[given(expr = "que el servidor falla una vez al desactivar la cuenta")]
fn fails_once(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::DeactivateAccount, GatewayError::Unreachable);
}

#[then(regex = "^no se envía ninguna petición para (desactivar|reactivar) la cuenta$")]
fn none_sent(world: &mut UiWorld, call: String) {
    let call = if call == "desactivar" {
        Call::DeactivateAccount
    } else {
        Call::ReactivateAccount
    };
    assert_eq!(world.server.count(call), 0);
}

#[then(expr = "se envía una sola petición para desactivar la cuenta")]
async fn one_sent(world: &mut UiWorld) {
    world.release().await;
    assert_eq!(world.server.count(Call::DeactivateAccount), 1);
}

// «Mi cuenta».

#[when(expr = "pulsa «Desactivar mi cuenta»")]
async fn press_deactivate(world: &mut UiWorld) {
    world.send(Msg::DeactivateAccountPressed).await;
}

#[when(expr = "escribe la contraseña {string} en la ventana para desactivar")]
async fn type_password(world: &mut UiWorld, password: String) {
    world.send(Msg::DeactivationPasswordTyped(password)).await;
}

#[when(expr = "escribe su contraseña en la ventana para desactivar")]
async fn type_own_password(world: &mut UiWorld) {
    let session = world.app().session().expect("no session");
    let password = world.server.accounts.borrow()[&session.username]
        .password
        .clone();
    type_password(world, password).await;
}

#[when(expr = "confirma que desactiva su cuenta")]
async fn confirm(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[then(expr = "ve la ventana para desactivar su cuenta")]
fn sees_window(world: &mut UiWorld) {
    window(world);
}

#[then(expr = "no ve la ventana para desactivar su cuenta")]
fn no_window(world: &mut UiWorld) {
    assert_eq!(account(world).deactivation(), None);
}

#[then(expr = "la contraseña de la ventana para desactivar está vacía")]
fn empty_password(world: &mut UiWorld) {
    assert_eq!(window(world).password(), "");
}

#[then(
    regex = "^la ventana para desactivar (pide la contraseña|dice que la contraseña no es correcta|dice que hay que esperar|dice que el servidor no respondió)$"
)]
fn window_says(world: &mut UiWorld, what: String) {
    let problem = match what.as_str() {
        "pide la contraseña" => DeactivationProblem::PasswordMissing,
        "dice que la contraseña no es correcta" => DeactivationProblem::WrongPassword,
        "dice que hay que esperar" => DeactivationProblem::TooManyAttempts,
        _ => DeactivationProblem::Failed(Failure::Unreachable),
    };
    assert_eq!(window(world).problem(), Some(problem));
}

#[then(expr = "ve que antes tiene que transferir la propiedad de {string}")]
fn must_transfer(world: &mut UiWorld, name: String) {
    account(world);
    assert_eq!(
        world.app().transfer_before_deactivating(),
        Some(name.as_str())
    );
}

// The sign-in.

#[then(expr = "ve el aviso de que su cuenta quedó desactivada")]
fn notice_deactivated(world: &mut UiWorld) {
    assert_eq!(login(world).notice(), Some(LoginNotice::Deactivated));
    assert!(world.app().session().is_none());
}

#[then(expr = "ve que su cuenta está desactivada y puede reactivarla")]
fn offers_reactivation(world: &mut UiWorld) {
    assert!(login(world).offers_reactivation());
}

#[then(expr = "no puede reactivar ninguna cuenta")]
fn no_reactivation(world: &mut UiWorld) {
    assert!(!login(world).offers_reactivation());
}

#[when(expr = "pulsa «Reactivar y entrar»")]
async fn press_reactivate(world: &mut UiWorld) {
    world.send(Msg::ReactivatePressed).await;
}

#[then(expr = "ve en el inicio de sesión que algo cambió mientras tanto")]
fn changed_meanwhile(world: &mut UiWorld) {
    assert_eq!(
        login(world).notice(),
        Some(LoginNotice::Failed(Failure::ChangedMeanwhile))
    );
}

// «Organización».

#[then(regex = r#"^"([^"]*)" aparece como (activa|desactivada) en Organización$"#)]
fn listed_as(world: &mut UiWorld, username: String, state: String) {
    let page = organization(world);
    let row = member_row(page, &username);
    assert!(page.visible().contains(&row));
    assert_eq!(row.active, state == "activa");
}

#[then(regex = r#"^la fila de "([^"]*)" (no )?ofrece un código de un solo uso$"#)]
fn offers_code(world: &mut UiWorld, username: String, not: String) {
    let page = organization(world);
    assert_eq!(
        page.offers_reset_code(member_row(page, &username)),
        not.is_empty()
    );
}
