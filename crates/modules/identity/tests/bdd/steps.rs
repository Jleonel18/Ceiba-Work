//! Step definitions: the glue between the Gherkin sentences (Spanish) and
//! the use cases of the identity module.

use std::time::Duration;

use ceiba_identity::application::ports::{AccountRepository, SessionRepository};
use ceiba_identity::application::{
    AccountSummary, Authenticate, AuthenticateError, Authenticated, ChangePassword,
    ChangePasswordCommand, ChangePasswordError, CompletePasswordReset,
    CompletePasswordResetCommand, CompletePasswordResetError, IssuePasswordReset,
    IssuePasswordResetError, IssuedPasswordReset, ListAccounts, ListAccountsError, ListSessions,
    LogIn, LogInCommand, LogInError, LogOut, LogOutError, PasswordChanged, RegisterAccount,
    RegisterAccountCommand, RegisterAccountError, ViewTeamCode, ViewTeamCodeError,
};
use ceiba_identity::domain::{
    Account, EmailViolation, IdentityEvent, PasswordPolicyViolation, ServerRole, SessionPolicy,
    SessionStatus, TeamCode, Username, UsernameViolation,
};
use ceiba_kernel::{Id, Timestamp};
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

/// The email of a scenario that does not care about it: one per username.
fn default_email(username: &str) -> String {
    format!("{username}@ejemplo.com")
}

async fn register(
    world: &IdentityWorld,
    team_code: Option<&str>,
    username: String,
    password: String,
) -> Result<(), RegisterAccountError> {
    let email = default_email(&username);
    register_with_email(world, team_code, username, email, password).await
}

async fn register_with_email(
    world: &IdentityWorld,
    team_code: Option<&str>,
    username: String,
    email: String,
    password: String,
) -> Result<(), RegisterAccountError> {
    RegisterAccount::new(
        &world.accounts,
        &world.hasher,
        &world.events,
        &world.clock,
        &world.ids,
        &world.team_codes,
    )
    .execute(RegisterAccountCommand {
        username,
        email,
        password,
        team_code: team_code.map(str::to_owned),
    })
    .await
}

#[given("un servidor nuevo sin cuentas")]
async fn fresh_server(world: &mut IdentityWorld) {
    assert_eq!(world.accounts.count().await.unwrap(), 0);
}

#[given(expr = "que {string} ya creó la primera cuenta")]
async fn first_account_already_created(world: &mut IdentityWorld, username: String) {
    register(world, None, username, "Clave-de-Prueba".to_owned())
        .await
        .unwrap();
}

#[given(expr = "que el próximo código del equipo generado es {string}")]
async fn next_generated_team_code(world: &mut IdentityWorld, team_code: String) {
    world.team_codes.queue(TeamCode::parse(&team_code).unwrap());
}

#[given(expr = "que {string} ya se registró con el código del equipo {string}")]
async fn already_registered_with_team_code(
    world: &mut IdentityWorld,
    username: String,
    team_code: String,
) {
    register(
        world,
        Some(&team_code),
        username,
        "Clave-de-Prueba".to_owned(),
    )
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
    world.registration = Some(register(world, None, username, password).await);
}

#[when(
    expr = "una persona se registra con el código del equipo {string}, el nombre de usuario {string} y la contraseña {string}"
)]
async fn register_with_team_code(
    world: &mut IdentityWorld,
    team_code: String,
    username: String,
    password: String,
) {
    world.registration = Some(register(world, Some(&team_code), username, password).await);
}

#[when(
    expr = "dos personas se registran a la vez con el código del equipo {string} y el nombre de usuario {string}"
)]
async fn two_register_with_one_username(
    world: &mut IdentityWorld,
    team_code: String,
    username: String,
) {
    let (first, second) = futures::join!(
        register(
            world,
            Some(&team_code),
            username.clone(),
            "Clave-de-Prueba".to_owned()
        ),
        register(
            world,
            Some(&team_code),
            username.clone(),
            "Clave-de-Prueba".to_owned()
        ),
    );
    world.simultaneous = vec![first, second];
}

#[when(expr = "{string} consulta el código del equipo")]
async fn view_team_code(world: &mut IdentityWorld, username: String) {
    let actor = account_named(world, &username).await.id();
    let result = ViewTeamCode::new(&world.accounts).execute(actor).await;
    world.team_code_view = Some(result.map(|team_code| team_code.to_string()));
}

#[then(expr = "obtiene el código del equipo {string}")]
async fn team_code_is_shown(world: &mut IdentityWorld, team_code: String) {
    assert_eq!(world.team_code_view, Some(Ok(team_code)));
}

#[then("la consulta se rechaza porque no es admin del servidor")]
async fn team_code_view_is_refused(world: &mut IdentityWorld) {
    assert_eq!(
        world.team_code_view,
        Some(Err(ViewTeamCodeError::NotServerAdmin))
    );
}

#[then(expr = "el código del equipo del servidor es {string}")]
async fn server_team_code_is(world: &mut IdentityWorld, team_code: String) {
    let stored = world.accounts.team_code().await.unwrap();
    assert_eq!(stored.map(|code| code.to_string()), Some(team_code));
}

#[then("el registro se rechaza porque el código del equipo no es correcto")]
async fn registration_has_wrong_team_code(world: &mut IdentityWorld) {
    assert_eq!(
        world.registration,
        Some(Err(RegisterAccountError::InvalidTeamCode))
    );
}

#[then("el otro registro se rechaza porque el nombre de usuario ya está en uso")]
async fn the_other_has_taken_username(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world.simultaneous.iter().filter(|r| r.is_err()).collect();
    assert_eq!(rejected, [&Err(RegisterAccountError::UsernameTaken)]);
}

#[then(expr = "existen {int} cuentas")]
async fn account_count_is(world: &mut IdentityWorld, expected: u64) {
    assert_eq!(world.accounts.count().await.unwrap(), expected);
}

#[when(expr = "{string} y {string} se registran a la vez sin código del equipo")]
async fn register_at_the_same_time(world: &mut IdentityWorld, first: String, second: String) {
    let (first, second) = futures::join!(
        register(world, None, first, "Clave-de-Prueba".to_owned()),
        register(world, None, second, "Clave-de-Prueba".to_owned()),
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
    let account_id = account_named(world, &username).await.id();
    let emitted = world
        .events
        .published()
        .iter()
        .any(|event| event.name() == event_name && event.account_id() == account_id);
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
    assert_eq!(event.account_id().as_id(), id.parse::<Id>().unwrap());
}

#[then(expr = "el evento {string} lleva el momento {string}")]
async fn event_carries_instant(world: &mut IdentityWorld, event_name: String, now: String) {
    let event = registered_event(world);
    assert_eq!(event.name(), event_name);
    assert_eq!(event.occurred_at(), instant(&now));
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
    let violation = |violation| RegisterAccountError::Username(violation);
    let expected = match reason.as_str() {
        "tiene menos de 3 caracteres" => violation(UsernameViolation::TooShort),
        "tiene más de 32 caracteres" => violation(UsernameViolation::TooLong),
        "tiene caracteres no permitidos" => violation(UsernameViolation::InvalidCharacter),
        "no empieza por una letra" => violation(UsernameViolation::InvalidStart),
        "no termina en letra o dígito" => violation(UsernameViolation::InvalidEnd),
        "tiene caracteres especiales seguidos" => {
            violation(UsernameViolation::ConsecutiveSeparators)
        }
        "ya está en uso" => RegisterAccountError::UsernameTaken,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.registration, Some(Err(expected)));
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

// ---------------------------------------------------------------------------
// Sessions (E1-3)
// ---------------------------------------------------------------------------

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

async fn log_in(
    world: &IdentityWorld,
    username: &str,
    device: &str,
    password: &str,
) -> Result<ceiba_identity::application::LoggedIn, LogInError> {
    LogIn::new(
        &world.accounts,
        &world.sessions,
        &world.hasher,
        &world.tokens,
        &world.events,
        &world.clock,
        &world.ids,
        world.session_policy,
    )
    .execute(LogInCommand {
        username: username.to_owned(),
        password: password.to_owned(),
        device: Some(device.to_owned()),
    })
    .await
}

async fn authenticate(
    world: &IdentityWorld,
    token: &str,
) -> Result<Authenticated, AuthenticateError> {
    Authenticate::new(
        &world.accounts,
        &world.sessions,
        &world.tokens,
        &world.events,
        &world.clock,
        &world.ids,
        world.session_policy,
    )
    .execute(token)
    .await
}

async fn log_out(world: &IdentityWorld, username: &str, device: &str) -> Result<(), LogOutError> {
    let actor = account_named(world, username).await.id();
    let (_token, session_id) = device_session(world, device);
    LogOut::new(&world.sessions, &world.events, &world.clock, &world.ids)
        .execute(actor, session_id)
        .await
}

fn device_session(
    world: &IdentityWorld,
    device: &str,
) -> (String, ceiba_identity::domain::SessionId) {
    world
        .devices
        .get(device)
        .cloned()
        .unwrap_or_else(|| panic!("no session from {device:?}"))
}

fn pass_days(world: &IdentityWorld, days: u64) {
    let now = ceiba_kernel::Clock::now(&world.clock);
    world
        .clock
        .set(now.saturating_add(DAY * u32::try_from(days).unwrap()));
}

fn status_text(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Active => "activa",
        SessionStatus::Revoked => "revocada",
        SessionStatus::Expired => "vencida",
    }
}

#[given("que las sesiones se renuevan con el uso")]
async fn sessions_renew_on_use(world: &mut IdentityWorld) {
    world.session_policy = SessionPolicy::renewed_on_use();
}

#[when(expr = "{string} inicia sesión desde {string} con la contraseña {string}")]
async fn logs_in(world: &mut IdentityWorld, username: String, device: String, password: String) {
    let result = log_in(world, &username, &device, &password).await;
    world.login = Some(match result {
        Ok(logged_in) => {
            world.devices.insert(
                device,
                (logged_in.token.expose().to_owned(), logged_in.session_id),
            );
            Ok(logged_in.expires_at)
        }
        Err(error) => Err(error),
    });
}

#[given(expr = "que {string} inició sesión desde {string}")]
async fn has_logged_in(world: &mut IdentityWorld, username: String, device: String) {
    let logged_in = log_in(world, &username, &device, "Clave-de-Prueba")
        .await
        .unwrap();
    world.devices.insert(
        device,
        (logged_in.token.expose().to_owned(), logged_in.session_id),
    );
}

#[then(expr = "recibe una sesión que vence el {string}")]
async fn gets_session_until(world: &mut IdentityWorld, expires_at: String) {
    assert_eq!(world.login, Some(Ok(instant(&expires_at))));
}

#[then(expr = "con la sesión del {string} se reconoce a {string}")]
async fn session_identifies(world: &mut IdentityWorld, device: String, username: String) {
    let (token, _session_id) = device_session(world, &device);
    let expected = account_named(world, &username).await.id();
    let authenticated = authenticate(world, &token).await.unwrap();
    assert_eq!(authenticated.account_id, expected);
}

#[when(expr = "{string} usa la sesión del {string}")]
async fn uses_session(world: &mut IdentityWorld, username: String, device: String) {
    session_identifies(world, device, username).await;
}

#[then(expr = "la sesión del {string} ya no sirve")]
async fn session_no_longer_works(world: &mut IdentityWorld, device: String) {
    let (token, _session_id) = device_session(world, &device);
    assert_eq!(
        authenticate(world, &token).await,
        Err(AuthenticateError::InvalidSession)
    );
}

#[then(expr = "el token {string} no sirve")]
async fn token_does_not_work(world: &mut IdentityWorld, token: String) {
    assert_eq!(
        authenticate(world, &token).await,
        Err(AuthenticateError::InvalidSession)
    );
}

#[then(expr = "la sesión guardada no contiene el token del {string}")]
async fn stored_session_hides_token(world: &mut IdentityWorld, device: String) {
    let (token, session_id) = device_session(world, &device);
    let stored = world
        .sessions
        .find_by_id(session_id)
        .await
        .unwrap()
        .unwrap();
    assert!(!stored.token_hash().as_str().contains(&token));
}

#[then("el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos")]
async fn login_is_rejected(world: &mut IdentityWorld) {
    assert_eq!(world.login, Some(Err(LogInError::InvalidCredentials)));
}

#[then(expr = "{string} no tiene ninguna sesión")]
async fn has_no_session(world: &mut IdentityWorld, username: String) {
    let account_id = account_named(world, &username).await.id();
    let sessions = world.sessions.list_by_account(account_id).await.unwrap();
    assert!(sessions.is_empty(), "{sessions:?}");
}

#[when(expr = "pasan {int} días")]
async fn days_pass(world: &mut IdentityWorld, days: u64) {
    pass_days(world, days);
}

#[given(expr = "que pasan {int} días")]
async fn days_have_passed(world: &mut IdentityWorld, days: u64) {
    pass_days(world, days);
}

#[when(expr = "{string} cierra la sesión del {string}")]
async fn closes_session(world: &mut IdentityWorld, username: String, device: String) {
    log_out(world, &username, &device).await.unwrap();
}

#[given(expr = "que {string} cerró la sesión del {string}")]
async fn has_closed_session(world: &mut IdentityWorld, username: String, device: String) {
    log_out(world, &username, &device).await.unwrap();
}

#[when(expr = "{string} intenta cerrar la sesión del {string}")]
async fn tries_to_close_session(world: &mut IdentityWorld, username: String, device: String) {
    world.logout = Some(log_out(world, &username, &device).await);
}

#[then("el cierre se rechaza porque la sesión no es suya")]
async fn logout_is_rejected(world: &mut IdentityWorld) {
    assert_eq!(world.logout, Some(Err(LogOutError::NotYourSession)));
}

#[when(expr = "{string} consulta sus sesiones")]
async fn lists_sessions(world: &mut IdentityWorld, username: String) {
    let actor = account_named(world, &username).await.id();
    let sessions = ListSessions::new(&world.sessions, &world.clock)
        .execute(actor)
        .await
        .unwrap();
    world.session_list = Some(sessions);
}

#[then("ve estas sesiones:")]
async fn sees_sessions(world: &mut IdentityWorld, step: &cucumber::gherkin::Step) {
    let table = step.table.as_ref().expect("a table of sessions");
    let expected: Vec<Vec<String>> = table.rows.iter().skip(1).cloned().collect();
    let seen: Vec<Vec<String>> = world
        .session_list
        .as_ref()
        .expect("the sessions were listed")
        .iter()
        .map(|session| {
            vec![
                session.device.clone().unwrap_or_default(),
                status_text(session.status).to_owned(),
                session.started_at.to_string(),
                session.expires_at.to_string(),
            ]
        })
        .collect();
    assert_eq!(seen, expected);
}

// ---------------------------------------------------------------------------
// Changing the password (E1-4)
// ---------------------------------------------------------------------------

/// As the HTTP adapter will do: the token says who asks and from where.
async fn authenticated_from(world: &IdentityWorld, username: &str, device: &str) -> Authenticated {
    let (token, _session_id) = device_session(world, device);
    let authenticated = authenticate(world, &token).await.unwrap();
    assert_eq!(
        authenticated.account_id,
        account_named(world, username).await.id()
    );
    authenticated
}

async fn change_password(
    world: &IdentityWorld,
    username: &str,
    device: &str,
    current: &str,
    new: &str,
) -> Result<PasswordChanged, ChangePasswordError> {
    let authenticated = authenticated_from(world, username, device).await;
    change_password_as(world, authenticated, current, new).await
}

async fn change_password_as(
    world: &IdentityWorld,
    authenticated: Authenticated,
    current: &str,
    new: &str,
) -> Result<PasswordChanged, ChangePasswordError> {
    ChangePassword::new(
        &world.accounts,
        &world.sessions,
        &world.hasher,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        authenticated.account_id,
        authenticated.session_id,
        ChangePasswordCommand {
            current_password: current.to_owned(),
            new_password: new.to_owned(),
        },
    )
    .await
}

#[when(expr = "{string} cambia su contraseña desde {string} de {string} a {string}")]
async fn changes_password(
    world: &mut IdentityWorld,
    username: String,
    device: String,
    current: String,
    new: String,
) {
    world.password_change = Some(change_password(world, &username, &device, &current, &new).await);
    assert!(world.password_change.as_ref().unwrap().is_ok());
}

#[when(expr = "{string} intenta cambiar su contraseña desde {string} de {string} a {string}")]
async fn tries_to_change_password(
    world: &mut IdentityWorld,
    username: String,
    device: String,
    current: String,
    new: String,
) {
    world.password_change = Some(change_password(world, &username, &device, &current, &new).await);
}

#[then(expr = "{string} puede iniciar sesión con la contraseña {string}")]
async fn can_log_in(world: &mut IdentityWorld, username: String, password: String) {
    let result = log_in(world, &username, "otro dispositivo", &password).await;
    assert!(result.is_ok(), "{:?}", result.err());
}

#[then(expr = "{string} no puede iniciar sesión con la contraseña {string}")]
async fn cannot_log_in(world: &mut IdentityWorld, username: String, password: String) {
    let result = log_in(world, &username, "otro dispositivo", &password).await;
    assert_eq!(result.err(), Some(LogInError::InvalidCredentials));
}

#[then("el cambio se rechaza porque la contraseña actual no es correcta")]
async fn change_has_wrong_current_password(world: &mut IdentityWorld) {
    assert_eq!(
        world.password_change,
        Some(Err(ChangePasswordError::WrongCurrentPassword))
    );
}

#[then(expr = "el cambio se rechaza porque la contraseña nueva {}")]
async fn change_is_rejected_by_new_password(world: &mut IdentityWorld, reason: String) {
    let violation = |violation| ChangePasswordError::Password(violation);
    let expected = match reason.as_str() {
        "tiene menos de 8 caracteres" => violation(PasswordPolicyViolation::TooShort),
        "no tiene una letra mayúscula" => violation(PasswordPolicyViolation::MissingUppercase),
        "no tiene una letra minúscula" => violation(PasswordPolicyViolation::MissingLowercase),
        "no tiene un símbolo especial" => violation(PasswordPolicyViolation::MissingSymbol),
        "es igual a la actual" => ChangePasswordError::SameAsCurrent,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.password_change, Some(Err(expected)));
}

#[then(expr = "se emiten {int} eventos {string} para la cuenta {string}")]
async fn events_are_emitted(
    world: &mut IdentityWorld,
    expected: usize,
    event_name: String,
    username: String,
) {
    let account_id = account_named(world, &username).await.id();
    let emitted = world
        .events
        .published()
        .iter()
        .filter(|event| event.name() == event_name && event.account_id() == account_id)
        .count();
    assert_eq!(emitted, expected);
}

#[then(expr = "no se emite el evento {string}")]
async fn event_is_not_emitted(world: &mut IdentityWorld, event_name: String) {
    let names: Vec<_> = world.events.published().iter().map(|e| e.name()).collect();
    assert!(!names.contains(&event_name.as_str()), "{names:?}");
}

#[when(
    expr = "{string} cambia su contraseña desde {string} de {string} a {string} mientras alguien inicia sesión desde {string} con la contraseña anterior"
)]
async fn changes_password_during_a_login(
    world: &mut IdentityWorld,
    username: String,
    device: String,
    current: String,
    new: String,
    other_device: String,
) {
    let authenticated = authenticated_from(world, &username, &device).await;
    // Both start before either finishes: the login checks the old password
    // and stores its session after the change has listed the sessions.
    let (changed, logged_in) = futures::join!(
        change_password_as(world, authenticated, &current, &new),
        log_in(world, &username, &other_device, &current),
    );
    assert_eq!(changed, Ok(PasswordChanged::CurrentSessionKept));
    let logged_in = logged_in.unwrap();
    // The race this scenario is about: the change did not close the session.
    let stored = world
        .sessions
        .find_by_id(logged_in.session_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.revoked_at(), None);
    world.devices.insert(
        other_device,
        (logged_in.token.expose().to_owned(), logged_in.session_id),
    );
}

#[when(
    expr = "{string} cambia su contraseña a la vez desde {string} a {string} y desde {string} a {string}"
)]
async fn changes_password_twice_at_once(
    world: &mut IdentityWorld,
    username: String,
    first_device: String,
    first_new: String,
    second_device: String,
    second_new: String,
) {
    let first = authenticated_from(world, &username, &first_device).await;
    let second = authenticated_from(world, &username, &second_device).await;
    let (first, second) = futures::join!(
        change_password_as(world, first, "Clave-de-Prueba", &first_new),
        change_password_as(world, second, "Clave-de-Prueba", &second_new),
    );
    world.simultaneous_changes = vec![first, second];
}

#[then("solo uno de los dos cambios se acepta")]
async fn only_one_change_is_accepted(world: &mut IdentityWorld) {
    let accepted = world
        .simultaneous_changes
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(accepted, 1, "results: {:?}", world.simultaneous_changes);
}

#[then("el otro cambio se rechaza porque la contraseña cambió mientras tanto")]
async fn the_other_change_is_stale(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world
        .simultaneous_changes
        .iter()
        .filter(|result| result.is_err())
        .collect();
    assert_eq!(rejected, [&Err(ChangePasswordError::ChangedMeanwhile)]);
}

#[then(expr = "se emite un solo evento {string} para la cuenta {string}")]
async fn one_event_is_emitted(world: &mut IdentityWorld, event_name: String, username: String) {
    events_are_emitted(world, 1, event_name, username).await;
}

#[then(expr = "{string} puede iniciar sesión con una sola de las contraseñas {string} y {string}")]
async fn can_log_in_with_one_of(
    world: &mut IdentityWorld,
    username: String,
    first: String,
    second: String,
) {
    let first = log_in(world, &username, "otro dispositivo", &first).await;
    let second = log_in(world, &username, "otro dispositivo", &second).await;
    assert!(
        first.is_ok() != second.is_ok(),
        "exactly one of the two passwords must work"
    );
}

#[then("el cambio indica que la sesión actual sigue abierta")]
async fn change_keeps_current_session(world: &mut IdentityWorld) {
    assert_eq!(
        world.password_change,
        Some(Ok(PasswordChanged::CurrentSessionKept))
    );
}

#[then("el cambio aceptado indica que hay que volver a iniciar sesión")]
async fn accepted_change_asks_to_log_in_again(world: &mut IdentityWorld) {
    let accepted: Vec<_> = world
        .simultaneous_changes
        .iter()
        .filter(|result| result.is_ok())
        .collect();
    assert_eq!(accepted, [&Ok(PasswordChanged::LogInAgain)]);
}

// ---------------------------------------------------------------------------
// Required email (D8) and seeing who has an account (E1-5)
// ---------------------------------------------------------------------------

#[given(expr = "que {string} ya creó la primera cuenta con el correo {string}")]
async fn first_account_with_email(world: &mut IdentityWorld, username: String, email: String) {
    register_with_email(world, None, username, email, "Clave-de-Prueba".to_owned())
        .await
        .unwrap();
}

#[given(
    expr = "que {string} ya se registró con el código del equipo {string} y el correo {string}"
)]
async fn registered_with_email(
    world: &mut IdentityWorld,
    username: String,
    team_code: String,
    email: String,
) {
    register_with_email(
        world,
        Some(&team_code),
        username,
        email,
        "Clave-de-Prueba".to_owned(),
    )
    .await
    .unwrap();
}

#[when(
    expr = "una persona se registra sin código del equipo con el nombre de usuario {string}, el correo {string} y la contraseña {string}"
)]
async fn register_with_email_without_team_code(
    world: &mut IdentityWorld,
    username: String,
    email: String,
    password: String,
) {
    world.registration = Some(register_with_email(world, None, username, email, password).await);
}

#[when(
    expr = "una persona se registra con el código del equipo {string}, el nombre de usuario {string}, el correo {string} y la contraseña {string}"
)]
async fn register_with_email_and_team_code(
    world: &mut IdentityWorld,
    team_code: String,
    username: String,
    email: String,
    password: String,
) {
    world.registration =
        Some(register_with_email(world, Some(&team_code), username, email, password).await);
}

#[then(expr = "la cuenta {string} tiene el correo {string}")]
async fn account_has_email(world: &mut IdentityWorld, username: String, email: String) {
    let account = account_named(world, &username).await;
    assert_eq!(account.email().map(|e| e.as_str()), Some(email.as_str()));
}

#[then(expr = "el registro se rechaza porque el correo {}")]
async fn registration_is_rejected_by_email(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "falta" => RegisterAccountError::Email(EmailViolation::Missing),
        "no tiene un formato válido" => RegisterAccountError::Email(EmailViolation::Malformed),
        "ya está en uso" => RegisterAccountError::EmailTaken,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.registration, Some(Err(expected)));
}

#[when(expr = "{string} consulta quién tiene cuenta")]
async fn lists_accounts(world: &mut IdentityWorld, username: String) {
    let actor = account_named(world, &username).await.id();
    world.account_list = Some(ListAccounts::new(&world.accounts).execute(actor).await);
}

#[when("alguien sin cuenta consulta quién tiene cuenta")]
async fn nobody_lists_accounts(world: &mut IdentityWorld) {
    let nobody = ceiba_identity::domain::AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH));
    world.account_list = Some(ListAccounts::new(&world.accounts).execute(nobody).await);
}

#[then("ve estas cuentas:")]
async fn sees_accounts(world: &mut IdentityWorld, step: &cucumber::gherkin::Step) {
    let table = step.table.as_ref().expect("a table of accounts");
    let expected: Vec<Vec<String>> = table.rows.iter().skip(1).cloned().collect();
    let listed: &Vec<AccountSummary> = world
        .account_list
        .as_ref()
        .expect("the accounts were listed")
        .as_ref()
        .expect("the accounts were listed without error");
    let seen: Vec<Vec<String>> = listed
        .iter()
        .map(|account| {
            vec![
                account.username.clone(),
                match account.server_role {
                    ServerRole::Admin => "admin".to_owned(),
                    ServerRole::User => "user".to_owned(),
                },
                if account.active {
                    "activa"
                } else {
                    "desactivada"
                }
                .to_owned(),
                account.email.clone().unwrap_or_default(),
            ]
        })
        .collect();
    assert_eq!(seen, expected);
}

#[then("la consulta de cuentas se rechaza")]
async fn account_list_is_refused(world: &mut IdentityWorld) {
    assert_eq!(world.account_list, Some(Err(ListAccountsError::NotAllowed)));
}

// ---------------------------------------------------------------------------
// Resetting a password with a one-time code (E1-6)
// ---------------------------------------------------------------------------

async fn issue_code(
    world: &IdentityWorld,
    admin: &str,
    username: &str,
) -> Result<IssuedPasswordReset, IssuePasswordResetError> {
    let actor = account_named(world, admin).await.id();
    IssuePasswordReset::new(
        &world.accounts,
        &world.password_resets,
        &world.tokens,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, username)
    .await
}

async fn use_code(
    world: &IdentityWorld,
    code: &str,
    new: &str,
) -> Result<(), CompletePasswordResetError> {
    CompletePasswordReset::new(
        &world.accounts,
        &world.password_resets,
        &world.sessions,
        &world.hasher,
        &world.tokens,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(CompletePasswordResetCommand {
        code: code.to_owned(),
        new_password: new.to_owned(),
    })
    .await
}

fn issued_code(world: &IdentityWorld) -> String {
    world.reset_code.clone().expect("an admin issued a code")
}

async fn remember_code(world: &mut IdentityWorld, admin: &str, username: &str) {
    let issued = issue_code(world, admin, username).await.unwrap();
    world.reset_code = Some(issued.code.expose().to_owned());
    world.reset_expiry = Some(issued.expires_at);
}

#[given(expr = "que {string} generó un código para restablecer la contraseña de {string}")]
async fn has_issued_code(world: &mut IdentityWorld, admin: String, username: String) {
    remember_code(world, &admin, &username).await;
}

#[when(expr = "{string} genera un código para restablecer la contraseña de {string}")]
async fn issues_code(world: &mut IdentityWorld, admin: String, username: String) {
    remember_code(world, &admin, &username).await;
}

#[when(expr = "{string} intenta generar un código para restablecer la contraseña de {string}")]
async fn tries_to_issue_code(world: &mut IdentityWorld, admin: String, username: String) {
    world.code_issue = Some(issue_code(world, &admin, &username).await.map(|_| ()));
}

#[then(expr = "el código vence el {string}")]
async fn code_expires_at(world: &mut IdentityWorld, expires_at: String) {
    assert_eq!(world.reset_expiry, Some(instant(&expires_at)));
}

#[given(expr = "que {string} usó el código para elegir la contraseña {string}")]
#[when(expr = "{string} usa el código para elegir la contraseña {string}")]
async fn uses_code(world: &mut IdentityWorld, _username: String, new: String) {
    use_code(world, &issued_code(world), &new).await.unwrap();
}

#[then(expr = "{string} puede usar el código para elegir la contraseña {string}")]
async fn can_still_use_code(world: &mut IdentityWorld, username: String, new: String) {
    uses_code(world, username, new).await;
}

#[when(expr = "{string} intenta usar el código para elegir la contraseña {string}")]
async fn tries_to_use_code(world: &mut IdentityWorld, _username: String, new: String) {
    world.code_use = Some(use_code(world, &issued_code(world), &new).await);
}

#[when(expr = "alguien intenta usar el código {string} para elegir la contraseña {string}")]
async fn tries_to_use_made_up_code(world: &mut IdentityWorld, code: String, new: String) {
    world.code_use = Some(use_code(world, &code, &new).await);
}

#[given(expr = "que {string} cambió su contraseña desde {string} de {string} a {string}")]
async fn has_changed_password(
    world: &mut IdentityWorld,
    username: String,
    device: String,
    current: String,
    new: String,
) {
    change_password(world, &username, &device, &current, &new)
        .await
        .unwrap();
}

#[then(expr = "el código se rechaza porque {}")]
async fn code_use_is_rejected(world: &mut IdentityWorld, reason: String) {
    let violation = |violation| CompletePasswordResetError::Password(violation);
    let expected = match reason.as_str() {
        "no sirve" => CompletePasswordResetError::InvalidCode,
        "la contraseña nueva tiene menos de 8 caracteres" => {
            violation(PasswordPolicyViolation::TooShort)
        }
        "la contraseña nueva no tiene una letra mayúscula" => {
            violation(PasswordPolicyViolation::MissingUppercase)
        }
        "la contraseña nueva no tiene una letra minúscula" => {
            violation(PasswordPolicyViolation::MissingLowercase)
        }
        "la contraseña nueva no tiene un símbolo especial" => {
            violation(PasswordPolicyViolation::MissingSymbol)
        }
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.code_use, Some(Err(expected)));
}

#[then(expr = "la generación del código se rechaza porque {}")]
async fn code_issue_is_rejected(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "no es admin del servidor" => IssuePasswordResetError::NotServerAdmin,
        "la cuenta no existe" => IssuePasswordResetError::AccountNotFound,
        "es su propia cuenta" => IssuePasswordResetError::OwnAccount,
        "la cuenta está desactivada" => IssuePasswordResetError::AccountDeactivated,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.code_issue, Some(Err(expected)));
}

/// There is no use case to deactivate an account until E1-7, so the scenario
/// stores the account as a deactivated one directly.
#[given(expr = "que la cuenta {string} está desactivada")]
async fn account_is_deactivated(world: &mut IdentityWorld, username: String) {
    let account = account_named(world, &username).await;
    let deactivated = Account::restore(
        account.id(),
        account.username().clone(),
        account.email().cloned(),
        account.password_hash().clone(),
        account.credential_version(),
        account.server_role(),
        false,
        account.created_at(),
        account.updated_at(),
    );
    let outcome = world.accounts.save(&deactivated, &[]).await.unwrap();
    assert_eq!(
        outcome,
        ceiba_identity::application::ports::SaveOutcome::Saved
    );
}

#[when(expr = "{string} usa el código dos veces a la vez, para elegir {string} y {string}")]
async fn uses_code_twice_at_once(
    world: &mut IdentityWorld,
    _username: String,
    first: String,
    second: String,
) {
    let code = issued_code(world);
    let (first, second) = futures::join!(
        use_code(world, &code, &first),
        use_code(world, &code, &second),
    );
    world.simultaneous_code_uses = vec![first, second];
}

#[then("solo uno de los dos usos del código se acepta")]
async fn only_one_code_use_is_accepted(world: &mut IdentityWorld) {
    let accepted = world
        .simultaneous_code_uses
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(accepted, 1, "results: {:?}", world.simultaneous_code_uses);
}

#[then("el otro uso se rechaza porque el código no sirve")]
async fn the_other_code_use_is_rejected(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world
        .simultaneous_code_uses
        .iter()
        .filter(|result| result.is_err())
        .collect();
    assert_eq!(rejected, [&Err(CompletePasswordResetError::InvalidCode)]);
}

#[when(expr = "{string} cierra la sesión del {string} dos veces a la vez")]
async fn closes_session_twice_at_once(world: &mut IdentityWorld, username: String, device: String) {
    let (first, second) = futures::join!(
        log_out(world, &username, &device),
        log_out(world, &username, &device),
    );
    first.unwrap();
    second.unwrap();
}
