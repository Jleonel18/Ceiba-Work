//! Step definitions: the glue between the Gherkin sentences (Spanish) and
//! the use cases of the identity module.

use ceiba_identity::application::ports::AccountRepository;
use ceiba_identity::application::{RegisterAccount, RegisterAccountCommand, RegisterAccountError};
use ceiba_identity::domain::{
    Account, IdentityEvent, PasswordPolicyViolation, ServerRole, Username, UsernameViolation,
};
use cucumber::{given, then, when};

use crate::IdentityWorld;

async fn find_account(world: &IdentityWorld, username: &str) -> Option<Account> {
    // A text that is not a valid username cannot belong to any account.
    let username = Username::new(username).ok()?;
    world.accounts.find_by_username(&username).await.unwrap()
}

async fn account_named(world: &IdentityWorld, username: &str) -> Account {
    find_account(world, username)
        .await
        .unwrap_or_else(|| panic!("no account with username {username:?}"))
}

async fn register(
    world: &IdentityWorld,
    username: String,
    password: String,
) -> Result<(), RegisterAccountError> {
    RegisterAccount::new(&world.accounts, &world.hasher, &world.events)
        .execute(RegisterAccountCommand {
            username,
            password,
            team_code: None,
        })
        .await
}

#[given("un servidor nuevo sin cuentas")]
async fn fresh_server(world: &mut IdentityWorld) {
    assert_eq!(world.accounts.count().await.unwrap(), 0);
}

#[given(expr = "que {string} ya creó la primera cuenta")]
async fn first_account_already_created(world: &mut IdentityWorld, username: String) {
    register(world, username, "Clave-de-Prueba".to_owned())
        .await
        .unwrap();
}

#[when(
    expr = "una persona se registra sin código del equipo con el nombre de usuario {string} y la contraseña {string}"
)]
async fn register_without_team_code(world: &mut IdentityWorld, username: String, password: String) {
    world.registration = Some(register(world, username, password).await);
}

#[then(expr = "existe una cuenta activa con el nombre de usuario {string}")]
async fn active_account_exists(world: &mut IdentityWorld, username: String) {
    assert!(account_named(world, &username).await.is_active());
}

#[then(expr = "la cuenta {string} tiene el rol de servidor {string}")]
async fn account_has_server_role(world: &mut IdentityWorld, username: String, role: String) {
    let expected = match role.as_str() {
        "admin" => ServerRole::Admin,
        "user" => ServerRole::User,
        other => panic!("unknown server role {other:?}"),
    };
    assert_eq!(
        account_named(world, &username).await.server_role(),
        expected
    );
}

#[then(expr = "se emite el evento {string} para la cuenta {string}")]
async fn event_is_emitted(world: &mut IdentityWorld, event_name: String, username: String) {
    let emitted = world.events.published().into_iter().any(|event| {
        let IdentityEvent::AccountRegistered {
            username: subject, ..
        } = &event;
        event.name() == event_name && subject.as_str() == username
    });
    assert!(emitted, "event {event_name:?} for {username:?} not emitted");
}

#[then(expr = "la contraseña guardada de la cuenta {string} no es {string}")]
async fn stored_password_is_not_plaintext(
    world: &mut IdentityWorld,
    username: String,
    plaintext: String,
) {
    let account = account_named(world, &username).await;
    assert_ne!(account.password_hash().as_str(), plaintext);
}

#[then(expr = "el registro se rechaza porque la contraseña {}")]
async fn registration_is_rejected(world: &mut IdentityWorld, reason: String) {
    let violation = match reason.as_str() {
        "tiene menos de 8 caracteres" => PasswordPolicyViolation::TooShort,
        "no tiene una letra mayúscula" => PasswordPolicyViolation::MissingUppercase,
        "no tiene una letra minúscula" => PasswordPolicyViolation::MissingLowercase,
        "no tiene un símbolo especial" => PasswordPolicyViolation::MissingSymbol,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(
        world.registration,
        Some(Err(RegisterAccountError::Password(violation)))
    );
}

#[then(expr = "el registro se rechaza porque el nombre de usuario {}")]
async fn registration_is_rejected_by_username(world: &mut IdentityWorld, reason: String) {
    let violation = match reason.as_str() {
        "tiene menos de 3 caracteres" => UsernameViolation::TooShort,
        "tiene más de 32 caracteres" => UsernameViolation::TooLong,
        "tiene caracteres no permitidos" => UsernameViolation::InvalidCharacter,
        "no empieza por una letra" => UsernameViolation::InvalidStart,
        "no termina en letra o dígito" => UsernameViolation::InvalidEnd,
        "tiene caracteres especiales seguidos" => UsernameViolation::ConsecutiveSeparators,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(
        world.registration,
        Some(Err(RegisterAccountError::Username(violation)))
    );
}

#[then("el registro se rechaza porque falta el código del equipo")]
async fn registration_needs_team_code(world: &mut IdentityWorld) {
    assert_eq!(
        world.registration,
        Some(Err(RegisterAccountError::TeamCodeRequired))
    );
}

#[then(expr = "no existe la cuenta {string}")]
async fn account_does_not_exist(world: &mut IdentityWorld, username: String) {
    assert!(find_account(world, &username).await.is_none());
}

#[then("no existe ninguna cuenta")]
async fn no_account_exists(world: &mut IdentityWorld) {
    assert_eq!(world.accounts.count().await.unwrap(), 0);
}
