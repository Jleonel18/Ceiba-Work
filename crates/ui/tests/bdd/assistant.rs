//! Steps of connecting an assistant from «Mi cuenta» (E1-12, E14-7).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{AccessLevel, AccessTokenInfo, AccessTokenStatus, GatewayError};
use ceiba_ui::screens::account::{Loadable, PasswordField};
use ceiba_ui::screens::assistant::{Assistant, AssistantNotice, TokenNameError};
use ceiba_ui::screens::organization::CopyTarget;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::screens::account;
use crate::support::Call;

fn assistant(world: &UiWorld) -> &Assistant {
    account(world).assistant()
}

fn tokens(world: &UiWorld) -> &[AccessTokenInfo] {
    &assistant(world)
        .tokens()
        .loaded()
        .expect("the tokens")
        .tokens
}

fn told(token: &AccessTokenInfo) -> String {
    let access = match token.access {
        AccessLevel::Read => "read",
        AccessLevel::Write => "write",
    };
    let status = match token.status {
        AccessTokenStatus::Active => "active",
        AccessTokenStatus::PasswordChanged => "password_changed",
        AccessTokenStatus::Revoked => "revoked",
        AccessTokenStatus::Expired => "expired",
    };
    format!("{} {access} {status}", token.name)
}

#[given(expr = "que la organización usa el plugin {string}")]
fn uses_plugin(world: &mut UiWorld, plugin: String) {
    let chosen = &mut world.server.plugins.borrow_mut().chosen;
    if !chosen.contains(&plugin) {
        chosen.push(plugin);
    }
}

#[when("el servidor tarda en responder")]
fn slow_server(world: &mut UiWorld) {
    world.slow = true;
}

#[given("que el servidor falla una vez al dar los tokens")]
#[when("el servidor falla una vez al dar los tokens")]
fn load_fails(world: &mut UiWorld) {
    let lost = GatewayError::Unreachable;
    world.server.fail_next(Call::AccessTokens, lost);
}

#[when(expr = "escribe el nombre de token {string}")]
async fn types_name(world: &mut UiWorld, name: String) {
    world.send(Msg::TokenNameTyped(name)).await;
}

#[when(expr = "escribe un nombre de token de {int} caracteres")]
async fn types_long_name(world: &mut UiWorld, length: usize) {
    world.send(Msg::TokenNameTyped("a".repeat(length))).await;
}

#[when("elige que el asistente también haga cambios")]
async fn chooses_write(world: &mut UiWorld) {
    world.send(Msg::TokenAccessChosen(AccessLevel::Write)).await;
}

#[when("pulsa «Crear token»")]
async fn creates(world: &mut UiWorld) {
    world.send(Msg::CreateTokenPressed).await;
}

#[when(expr = "revoca el token {string}")]
async fn revokes(world: &mut UiWorld, name: String) {
    let mut tokens = tokens(world).iter();
    let id = tokens.find(|token| token.name == name).unwrap().id.clone();
    world.send(Msg::RevokeTokenPressed(id)).await;
}

#[when(expr = "cambia la contraseña de {string} a {string}")]
async fn changes_password(world: &mut UiWorld, current: String, new: String) {
    for (field, value) in [(PasswordField::Current, current), (PasswordField::New, new)] {
        world.send(Msg::PasswordTyped(field, value)).await;
    }
    world.send(Msg::ChangePasswordPressed).await;
}

#[when("copia el comando")]
async fn copies(world: &mut UiWorld) {
    let copy = Msg::CopyPressed(CopyTarget::AssistantCommand);
    world.send(copy).await;
}

#[then("no ve la sección para conectar un asistente")]
fn section_hidden(world: &mut UiWorld) {
    assert!(!assistant(world).is_shown());
}

#[then("ve la sección para conectar un asistente sin ningún token")]
fn section_empty(world: &mut UiWorld) {
    assert!(assistant(world).is_shown());
    assert_eq!(tokens(world), []);
}

#[then("no puede crear otro token")]
fn cannot_create(world: &mut UiWorld) {
    assert!(assistant(world).is_shown());
    assert!(!assistant(world).may_create());
}

#[then(expr = "ve los tokens {string}")]
fn sees_tokens(world: &mut UiWorld, expected: String) {
    let told: Vec<_> = tokens(world).iter().map(told).collect();
    assert_eq!(told.join(", "), expected);
}

fn command(world: &UiWorld) -> String {
    let token = &assistant(world).created().expect("a new token").token;
    format!(
        "claude mcp add --transport http ceiba https://ceiba.example/api/v1/mcp \
         --header \"Authorization: Bearer {token}\""
    )
}

#[then("ve el token nuevo con el comando para conectarlo")]
fn sees_command(world: &mut UiWorld) {
    assert_eq!(assistant(world).command(), Some(command(world)));
    assert!(!assistant(world).is_copied());
}

#[then("el portapapeles tiene el comando con el token")]
fn clipboard_has_command(world: &mut UiWorld) {
    assert_eq!(*world.clipboard.text.borrow(), Some(command(world)));
    assert!(assistant(world).is_copied());
}

#[then("no ve ningún token nuevo")]
fn no_new_token(world: &mut UiWorld) {
    assert_eq!(assistant(world).created(), None);
}

#[then("el nombre del token queda vacío")]
fn name_is_empty(world: &mut UiWorld) {
    assert_eq!(assistant(world).name(), "");
}

#[then("ve que falta el nombre del token")]
fn name_missing(world: &mut UiWorld) {
    let error = assistant(world).name_error();
    assert_eq!(error, Some(TokenNameError::Missing));
}

#[then("ve que el nombre del token no vale")]
fn name_invalid(world: &mut UiWorld) {
    let error = assistant(world).name_error();
    assert_eq!(error, Some(TokenNameError::Invalid));
}

#[then("no ve ningún error en el nombre del token")]
fn name_fine(world: &mut UiWorld) {
    assert_eq!(assistant(world).name_error(), None);
}

#[then("no se pide ningún token")]
fn none_asked(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::CreateAccessToken), 0);
}

#[then(expr = "ve el aviso de que {string} ya no entra")]
fn revoked(world: &mut UiWorld, name: String) {
    let expected = AssistantNotice::Revoked(name);
    assert_eq!(assistant(world).notice(), Some(&expected));
}

#[then("ve el aviso de que no se pudieron cargar los tokens")]
fn load_failed(world: &mut UiWorld) {
    assert!(assistant(world).is_shown());
    assert_eq!(*assistant(world).tokens(), Loadable::Failed);
}

#[when("pulsa el enlace para conectar su asistente")]
async fn follows_link(world: &mut UiWorld) {
    world.send(Msg::ConnectAssistantPressed).await;
}

#[then("está en Mi cuenta, en la sección para conectar un asistente")]
fn at_the_section(world: &mut UiWorld) {
    assert!(assistant(world).is_shown());
    assert!(assistant(world).is_wanted());
}

#[then("ve Mi cuenta desde el principio")]
fn at_the_start(world: &mut UiWorld) {
    assert!(!assistant(world).is_wanted());
}
