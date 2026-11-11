//! Step definitions: the glue between the Gherkin sentences (Spanish) and
//! the use cases of the identity module.

use ceiba_identity::application::ports::{AccountRepository, SaveOutcome};
use ceiba_identity::application::{RegisterAccount, RegisterAccountCommand, RegisterAccountError};
use ceiba_identity::domain::{
    Account, AccountId, IdentityEvent, PasswordHash, PasswordPolicyViolation, ServerRole, Username,
    UsernameViolation,
};
use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};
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

/// Reads an instant written as in the scenarios: `2026-11-10T15:00:00Z`.
fn instant(text: &str) -> Timestamp {
    Timestamp::parse_rfc3339(text).unwrap()
}

/// The only `AccountRegistered` event of the scenario.
fn registered_event(world: &IdentityWorld) -> IdentityEvent {
    let published = world.events.published();
    assert_eq!(published.len(), 1, "expected exactly one event");
    published.into_iter().next().unwrap()
}

/// A brand-new account, not saved yet, with its own identifier.
fn new_account(world: &IdentityWorld, username: &str) -> Account {
    let (account, _event) = Account::register(
        AccountId::new(world.ids.generate()),
        Username::new(username).unwrap(),
        PasswordHash::new("hashed:Clave-de-Prueba"),
        ServerRole::User,
        world.clock.now(),
    );
    account
}

async fn register(
    world: &IdentityWorld,
    username: String,
    password: String,
) -> Result<(), RegisterAccountError> {
    RegisterAccount::new(
        &world.accounts,
        &world.hasher,
        &world.events,
        &world.clock,
        &world.ids,
    )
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

#[given(expr = "que el próximo identificador generado es {string}")]
async fn next_generated_id(world: &mut IdentityWorld, id: String) {
    world.ids.queue(id.parse().unwrap());
}

#[given(expr = "que el reloj marca {string}")]
async fn clock_shows(world: &mut IdentityWorld, now: String) {
    world.clock.set(instant(&now));
}

#[when(
    expr = "una persona se registra sin código del equipo con el nombre de usuario {string} y la contraseña {string}"
)]
async fn register_without_team_code(world: &mut IdentityWorld, username: String, password: String) {
    world.registration = Some(register(world, username, password).await);
}

#[when(expr = "{string} y {string} se registran a la vez sin código del equipo")]
async fn register_at_the_same_time(world: &mut IdentityWorld, first: String, second: String) {
    let (first, second) = futures::join!(
        register(world, first, "Clave-de-Prueba".to_owned()),
        register(world, second, "Clave-de-Prueba".to_owned()),
    );
    world.simultaneous = vec![first, second];
}

#[then("solo uno de los dos registros se acepta")]
async fn only_one_is_accepted(world: &mut IdentityWorld) {
    let accepted = world.simultaneous.iter().filter(|r| r.is_ok()).count();
    assert_eq!(accepted, 1, "results: {:?}", world.simultaneous);
}

#[then("el otro registro se rechaza porque falta el código del equipo")]
async fn the_other_needs_team_code(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world.simultaneous.iter().filter(|r| r.is_err()).collect();
    assert_eq!(rejected, [&Err(RegisterAccountError::TeamCodeRequired)]);
}

#[then("existe una sola cuenta")]
async fn exactly_one_account(world: &mut IdentityWorld) {
    assert_eq!(world.accounts.count().await.unwrap(), 1);
}

#[then(expr = "se emite un solo evento {string}")]
async fn exactly_one_event(world: &mut IdentityWorld, event_name: String) {
    let names: Vec<_> = world.events.published().iter().map(|e| e.name()).collect();
    assert_eq!(names, [event_name.as_str()]);
}

#[when(expr = "se intenta guardar otra cuenta con el nombre de usuario {string}")]
async fn save_another_account(world: &mut IdentityWorld, username: String) {
    let account = new_account(world, &username);
    world.saves = vec![world.accounts.save(&account).await.unwrap()];
}

#[when(expr = "se intentan guardar a la vez dos cuentas con el nombre de usuario {string}")]
async fn save_two_accounts_at_the_same_time(world: &mut IdentityWorld, username: String) {
    let first = new_account(world, &username);
    let second = new_account(world, &username);
    assert_ne!(first.id(), second.id());
    let (first, second) = futures::join!(world.accounts.save(&first), world.accounts.save(&second));
    world.saves = vec![first.unwrap(), second.unwrap()];
}

#[then("solo uno de los dos guardados se acepta")]
async fn only_one_save_is_accepted(world: &mut IdentityWorld) {
    let saved = world.saves.iter().filter(|o| **o == SaveOutcome::Saved);
    assert_eq!(saved.count(), 1, "outcomes: {:?}", world.saves);
}

#[then(regex = "^el (?:otro )?guardado se rechaza porque el nombre de usuario ya está en uso$")]
async fn save_is_rejected_as_taken(world: &mut IdentityWorld) {
    let taken = world
        .saves
        .iter()
        .filter(|o| **o == SaveOutcome::UsernameTaken);
    assert_eq!(taken.count(), 1, "outcomes: {:?}", world.saves);
}

#[then(expr = "existen {int} cuentas")]
async fn account_count_is(world: &mut IdentityWorld, expected: u64) {
    assert_eq!(world.accounts.count().await.unwrap(), expected);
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

#[then(expr = "la cuenta {string} tiene el identificador {string}")]
async fn account_has_id(world: &mut IdentityWorld, username: String, id: String) {
    let account = account_named(world, &username).await;
    assert_eq!(account.id().as_id(), id.parse::<Id>().unwrap());
}

#[then(expr = "el evento {string} lleva el identificador {string}")]
async fn event_carries_id(world: &mut IdentityWorld, event_name: String, id: String) {
    let event = registered_event(world);
    assert_eq!(event.name(), event_name);
    let IdentityEvent::AccountRegistered { account_id, .. } = event;
    assert_eq!(account_id.as_id(), id.parse::<Id>().unwrap());
}

#[then(expr = "el evento {string} lleva el momento {string}")]
async fn event_carries_instant(world: &mut IdentityWorld, event_name: String, now: String) {
    let event = registered_event(world);
    assert_eq!(event.name(), event_name);
    let IdentityEvent::AccountRegistered { occurred_at, .. } = event;
    assert_eq!(occurred_at, instant(&now));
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
