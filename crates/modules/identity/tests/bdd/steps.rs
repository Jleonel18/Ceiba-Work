//! Step definitions: the glue between the Gherkin sentences (Spanish) and
//! the use cases of the identity module.

use std::time::Duration;

use ceiba_identity::application::ports::{
    AccountRepository, FoundAnotherOutcome, FoundingOutcome, JoinOutcome, KnownDeviceRepository,
    OrganizationRepository, RegisterMemberOutcome, SaveMemberOutcome, SaveOrganizationOutcome,
    SaveOutcome, SessionRepository, SessionTokens, StorageError, TransferOutcome,
};
use ceiba_identity::application::{
    Authenticate, AuthenticateError, Authenticated, ChangePassword, ChangePasswordCommand,
    ChangePasswordError, CompletePasswordReset, CompletePasswordResetCommand,
    CompletePasswordResetError, ForgetEndedPasswordResets, ForgetEndedSessions, FoundOrganization,
    FoundOrganizationCommand, FoundOrganizationError, IssuePasswordReset, IssuePasswordResetError,
    IssuedPasswordReset, ListMembers, ListMembersError, ListSessions, LogIn, LogInCommand,
    LogInError, LogOut, LogOutError, MemberSummary, OpenLocalWorkspace, OpenLocalWorkspaceCommand,
    PasswordChanged, RegisterWithTeamCode, RegisterWithTeamCodeCommand, ViewTeamCode,
    ViewTeamCodeError,
};
use ceiba_identity::application::{ChangeOrganizationRole, ChangeOrganizationRoleError};
use ceiba_identity::application::{
    CheckOrganizationPermission, ExpelMember, ExpelMemberError, FindMemberStanding,
    FindOrganizationOwner, MemberStanding, ReadmitMember, ReadmitMemberError, RegenerateTeamCode,
    RegenerateTeamCodeError,
};
use ceiba_identity::application::{
    ForgetIdleLoginAttempts, ListMyOrganizations, OrganizationSummary, ViewMyAccount,
};
use ceiba_identity::domain::{
    Account, AccountId, Email, EmailViolation, IdentityEvent, KnownDevice, Organization,
    OrganizationAction, OrganizationId, OrganizationMember, OrganizationName,
    OrganizationNameViolation, OrganizationRole, OwnershipTransfer, OwnershipTransferId,
    PasswordHash, PasswordPolicyViolation, SessionPolicy, SessionStatus, TeamCode, Username,
    UsernameViolation,
};
use ceiba_identity::testing::{InMemoryOrganizationRepository, InMemoryPasswordResetRepository};
use ceiba_kernel::{Clock, Id, Timestamp};
use cucumber::{given, then, when};

use crate::ownership::accept_ownership;
use crate::{IdentityWorld, Rejection};

async fn find_account(world: &IdentityWorld, username: &str) -> Option<Account> {
    // A text that is not a valid username cannot belong to any account.
    let username = Username::new(username).ok()?;
    world.accounts.find_by_username(&username).await.unwrap()
}

pub(crate) async fn account_named(world: &IdentityWorld, username: &str) -> Account {
    find_account(world, username)
        .await
        .unwrap_or_else(|| panic!("no account with username {username:?}"))
}

/// The organizations of the scenario's storage, which also holds its
/// accounts.
pub(crate) fn organizations(world: &IdentityWorld) -> InMemoryOrganizationRepository {
    world.accounts.organizations()
}

/// The codes to reset a password of the scenario's storage, which also
/// holds its accounts and organizations.
fn password_resets(world: &IdentityWorld) -> InMemoryPasswordResetRepository {
    world.accounts.password_resets()
}

/// The organization the scenario is about: the one the first account
/// founded.
pub(crate) fn organization(world: &IdentityWorld) -> OrganizationId {
    world.organization.expect("an organization was founded")
}

/// Reads an instant written as in the scenarios: `2026-11-10T15:00:00Z`.
pub(crate) fn instant(text: &str) -> Timestamp {
    Timestamp::parse_rfc3339(text).unwrap()
}

/// The only published event with this name.
fn only_event(world: &IdentityWorld, name: &str) -> IdentityEvent {
    let matching: Vec<_> = world
        .events
        .published()
        .into_iter()
        .filter(|event| event.name() == name)
        .collect();
    assert_eq!(matching.len(), 1, "expected exactly one {name:?} event");
    matching.into_iter().next().unwrap()
}

/// The email of a scenario that does not care about it: one per username.
fn default_email(username: &str) -> String {
    format!("{username}@ejemplo.com")
}

/// The password of the accounts the scenarios create in passing.
pub(crate) const PASSWORD: &str = "Clave-de-Prueba";

async fn found(
    world: &mut IdentityWorld,
    organization_name: &str,
    username: &str,
    email: &str,
    password: &str,
) -> Result<(), Rejection> {
    let result = found_organization(world, organization_name, username, email, password).await;
    if let Ok(founded) = &result {
        world.organization = Some(founded.organization_id);
    }
    result.map(|_| ()).map_err(Rejection::from)
}

async fn found_organization(
    world: &IdentityWorld,
    organization_name: &str,
    username: &str,
    email: &str,
    password: &str,
) -> Result<ceiba_identity::application::FoundedOrganization, FoundOrganizationError> {
    let organizations = organizations(world);
    FoundOrganization::new(
        &organizations,
        &world.hasher,
        &world.events,
        &world.clock,
        &world.ids,
        &world.team_codes,
    )
    .execute(FoundOrganizationCommand {
        username: username.to_owned(),
        email: email.to_owned(),
        password: password.to_owned(),
        organization_name: organization_name.to_owned(),
    })
    .await
}

async fn register(
    world: &IdentityWorld,
    team_code: &str,
    username: &str,
    email: &str,
    password: &str,
) -> Result<(), Rejection> {
    let organizations = organizations(world);
    RegisterWithTeamCode::new(
        &organizations,
        &world.hasher,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(RegisterWithTeamCodeCommand {
        team_code: team_code.to_owned(),
        username: username.to_owned(),
        email: email.to_owned(),
        password: password.to_owned(),
    })
    .await
    .map(|_| ())
    .map_err(Rejection::from)
}

#[given("un servidor nuevo sin cuentas")]
async fn fresh_server(world: &mut IdentityWorld) {
    assert_eq!(world.accounts.account_count(), 0);
    assert_eq!(organizations(world).organization_count(), 0);
}

#[given(expr = "que {string} ya creó la primera cuenta")]
async fn first_account_already_created(world: &mut IdentityWorld, username: String) {
    let email = default_email(&username);
    found(world, "Ceiba", &username, &email, PASSWORD)
        .await
        .unwrap();
}

#[given(expr = "que {string} ya creó la primera cuenta con el correo {string}")]
async fn first_account_with_email(world: &mut IdentityWorld, username: String, email: String) {
    found(world, "Ceiba", &username, &email, PASSWORD)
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
    let email = default_email(&username);
    register(world, &team_code, &username, &email, PASSWORD)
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
    register(world, &team_code, &username, &email, PASSWORD)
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
    expr = "una persona funda la organización {string} con el nombre de usuario {string} y la contraseña {string}"
)]
async fn founds_organization(
    world: &mut IdentityWorld,
    organization_name: String,
    username: String,
    password: String,
) {
    let email = default_email(&username);
    world.registration = Some(found(world, &organization_name, &username, &email, &password).await);
}

#[when(
    expr = "una persona funda la organización {string} con el nombre de usuario {string}, el correo {string} y la contraseña {string}"
)]
async fn founds_organization_with_email(
    world: &mut IdentityWorld,
    organization_name: String,
    username: String,
    email: String,
    password: String,
) {
    world.registration = Some(found(world, &organization_name, &username, &email, &password).await);
}

#[when(expr = "{string} y {string} fundan a la vez una organización")]
async fn found_at_the_same_time(world: &mut IdentityWorld, first: String, second: String) {
    let (first_email, second_email) = (default_email(&first), default_email(&second));
    let (one, other) = futures::join!(
        found_organization(world, "Ceiba", &first, &first_email, PASSWORD),
        found_organization(world, "Otra", &second, &second_email, PASSWORD),
    );
    for founded in [&one, &other].into_iter().flatten() {
        world.organization = Some(founded.organization_id);
    }
    world.simultaneous = [one, other]
        .into_iter()
        .map(|result| result.map(|_| ()).map_err(Rejection::from))
        .collect();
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
    let email = default_email(&username);
    world.registration = Some(register(world, &team_code, &username, &email, &password).await);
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
    world.registration = Some(register(world, &team_code, &username, &email, &password).await);
}

#[when(
    expr = "dos personas se registran a la vez con el código del equipo {string} y el nombre de usuario {string}"
)]
async fn two_register_with_one_username(
    world: &mut IdentityWorld,
    team_code: String,
    username: String,
) {
    let email = default_email(&username);
    let (first, second) = futures::join!(
        register(world, &team_code, &username, &email, PASSWORD),
        // Another email, so only the username clashes.
        register(world, &team_code, &username, "otro@ejemplo.com", PASSWORD),
    );
    world.simultaneous = vec![first, second];
}

#[then(expr = "existe la organización {string}")]
async fn organization_exists(world: &mut IdentityWorld, name: String) {
    let found = organizations(world)
        .find_by_id(organization(world))
        .await
        .unwrap()
        .expect("the organization is stored");
    assert_eq!(found.name().as_str(), name);
}

#[then("existe una sola organización")]
async fn exactly_one_organization(world: &mut IdentityWorld) {
    assert_eq!(organizations(world).organization_count(), 1);
}

fn role_named(text: &str) -> OrganizationRole {
    match text {
        "owner" => OrganizationRole::Owner,
        "admin" => OrganizationRole::Admin,
        "miembro" => OrganizationRole::Member,
        other => panic!("unknown role {other:?}"),
    }
}

fn role_text(role: OrganizationRole) -> &'static str {
    match role {
        OrganizationRole::Owner => "owner",
        OrganizationRole::Admin => "admin",
        OrganizationRole::Member => "miembro",
    }
}

#[then(expr = "{string} es {word} de la organización")]
async fn has_role(world: &mut IdentityWorld, username: String, role: String) {
    let account_id = account_named(world, &username).await.id();
    let member = organizations(world)
        .find_member(organization(world), account_id)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{username:?} is not a member"));
    assert_eq!(member.role(), role_named(&role));
}

#[then(expr = "la organización tiene {int} miembro(s)")]
async fn member_count_is(world: &mut IdentityWorld, expected: usize) {
    let members = organizations(world)
        .list_members(organization(world))
        .await
        .unwrap();
    assert_eq!(members.len(), expected);
}

/// Stores the member's next revision with the new role directly, without the
/// use case of E18-4: the scenarios that start with an admin care neither who
/// appointed them nor about that event.
#[given(expr = "que {string} es admin de la organización")]
async fn is_admin(world: &mut IdentityWorld, username: String) {
    let account_id = account_named(world, &username).await.id();
    let organizations = organizations(world);
    let member = organizations
        .find_member(organization(world), account_id)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{username:?} is not a member"));
    let admin = OrganizationMember::restore(
        member.organization_id(),
        member.account_id(),
        OrganizationRole::Admin,
        member.absence(),
        member.revision() + 1,
        member.admission_revision(),
        member.created_at(),
        world.clock.now(),
    );
    let outcome = organizations.save_member(&admin, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
}

/// An organization other than the scenario's, founded by `owner`. The
/// scenario stores it directly, with the members it is given.
pub(crate) fn other_organization(
    world: &IdentityWorld,
    owner: AccountId,
) -> (Organization, OrganizationMember) {
    let (organization, owner, _) = Organization::found(
        OrganizationId::new(Id::new_v7(world.clock.now())),
        Id::new_v7(world.clock.now()),
        OrganizationName::new("Otra").unwrap(),
        TeamCode::parse("BBBB-CCCC-DDDD").unwrap(),
        owner,
        world.clock.now(),
    );
    (organization, owner)
}

#[given(expr = "que {string} solo pertenece a otra organización")]
async fn only_in_another_organization(world: &mut IdentityWorld, username: String) {
    let (account, _) = Account::register(
        AccountId::new(Id::new_v7(world.clock.now())),
        Id::new_v7(world.clock.now()),
        Username::new(&username).unwrap(),
        Email::new(&default_email(&username)).unwrap(),
        PasswordHash::new("hash"),
        world.clock.now(),
    );
    // An account is born in its first organization: here, the other one.
    world.accounts.insert_account_directly(&account);
    let (other, owner) = other_organization(world, account.id());
    organizations(world).insert_directly(&other, &[owner]);
}

#[given(expr = "que {string} también es miembro de otra organización")]
async fn also_member_of_another_organization(world: &mut IdentityWorld, username: String) {
    let account_id = account_named(world, &username).await.id();
    let someone_else = AccountId::new(Id::new_v7(world.clock.now()));
    let (other, owner) = other_organization(world, someone_else);
    let (member, _) = other
        .admit_with_code(
            other.team_code(),
            account_id,
            Id::new_v7(world.clock.now()),
            world.clock.now(),
        )
        .unwrap();
    organizations(world).insert_directly(&other, &[owner, member]);
}

#[given(expr = "que {string} también es owner de otra organización")]
async fn also_owner_of_another_organization(world: &mut IdentityWorld, username: String) {
    let account_id = account_named(world, &username).await.id();
    let (other, owner) = other_organization(world, account_id);
    organizations(world).insert_directly(&other, &[owner]);
}

#[when(expr = "{string} consulta el código del equipo")]
async fn view_team_code(world: &mut IdentityWorld, username: String) {
    let actor = account_named(world, &username).await.id();
    let organizations = organizations(world);
    let result = ViewTeamCode::new(&world.accounts, &organizations)
        .execute(actor, organization(world))
        .await;
    world.team_code_view = Some(result.map(|team_code| team_code.to_string()));
}

#[then(expr = "obtiene el código del equipo {string}")]
async fn team_code_is_shown(world: &mut IdentityWorld, team_code: String) {
    assert_eq!(world.team_code_view, Some(Ok(team_code)));
}

#[then("la consulta se rechaza porque no tiene permiso")]
async fn team_code_view_is_refused(world: &mut IdentityWorld) {
    assert_eq!(
        world.team_code_view,
        Some(Err(ViewTeamCodeError::NotAllowed))
    );
}

#[then(expr = "el código del equipo de la organización es {string}")]
async fn organization_team_code_is(world: &mut IdentityWorld, team_code: String) {
    let found = organizations(world)
        .find_by_id(organization(world))
        .await
        .unwrap()
        .expect("the organization is stored");
    assert_eq!(found.team_code().to_string(), team_code);
}

#[then("el registro se rechaza porque el código del equipo no es correcto")]
async fn registration_has_wrong_team_code(world: &mut IdentityWorld) {
    assert_eq!(world.registration, Some(Err(Rejection::InvalidTeamCode)));
}

#[then("el registro se rechaza porque está cerrado")]
async fn registration_is_closed(world: &mut IdentityWorld) {
    assert_eq!(world.registration, Some(Err(Rejection::Closed)));
}

#[then("el otro registro se rechaza porque está cerrado")]
async fn the_other_is_closed(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world.simultaneous.iter().filter(|r| r.is_err()).collect();
    assert_eq!(rejected, [&Err(Rejection::Closed)]);
}

#[then("el otro registro se rechaza porque el nombre de usuario ya está en uso")]
async fn the_other_has_taken_username(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world.simultaneous.iter().filter(|r| r.is_err()).collect();
    assert_eq!(rejected, [&Err(Rejection::UsernameTaken)]);
}

#[then(expr = "existen {int} cuentas")]
async fn account_count_is(world: &mut IdentityWorld, expected: usize) {
    assert_eq!(world.accounts.account_count(), expected);
}

#[then("solo uno de los dos registros se acepta")]
async fn only_one_is_accepted(world: &mut IdentityWorld) {
    let accepted = world.simultaneous.iter().filter(|r| r.is_ok()).count();
    assert_eq!(accepted, 1, "results: {:?}", world.simultaneous);
}

#[then("existe una sola cuenta")]
async fn exactly_one_account(world: &mut IdentityWorld) {
    assert_eq!(world.accounts.account_count(), 1);
}

#[then(expr = "se emite un solo evento {string}")]
async fn exactly_one_event(world: &mut IdentityWorld, event_name: String) {
    only_event(world, &event_name);
}

#[then(expr = "existe una cuenta activa con el nombre de usuario {string}")]
async fn active_account_exists(world: &mut IdentityWorld, username: String) {
    assert!(account_named(world, &username).await.is_active());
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
    let event = only_event(world, &event_name);
    assert_eq!(event.account_id().as_id(), id.parse::<Id>().unwrap());
}

#[then(expr = "el evento {string} lleva el momento {string}")]
async fn event_carries_instant(world: &mut IdentityWorld, event_name: String, now: String) {
    let event = only_event(world, &event_name);
    assert_eq!(event.occurred_at(), instant(&now));
}

#[then(expr = "la contraseña guardada de la cuenta {string} no es {string}")]
async fn stored_password_is_not_plaintext(
    world: &mut IdentityWorld,
    username: String,
    plaintext: String,
) {
    let account = account_named(world, &username).await;
    let stored = account.password_hash().expect("the account has a password");
    assert_ne!(stored.as_str(), plaintext);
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
        Some(Err(Rejection::Password(violation)))
    );
}

#[then(expr = "el registro se rechaza porque el nombre de usuario {}")]
async fn registration_is_rejected_by_username(world: &mut IdentityWorld, reason: String) {
    let violation = Rejection::Username;
    let expected = match reason.as_str() {
        "tiene menos de 3 caracteres" => violation(UsernameViolation::TooShort),
        "tiene más de 32 caracteres" => violation(UsernameViolation::TooLong),
        "tiene caracteres no permitidos" => violation(UsernameViolation::InvalidCharacter),
        "no empieza por una letra" => violation(UsernameViolation::InvalidStart),
        "no termina en letra o dígito" => violation(UsernameViolation::InvalidEnd),
        "tiene caracteres especiales seguidos" => {
            violation(UsernameViolation::ConsecutiveSeparators)
        }
        "ya está en uso" => Rejection::UsernameTaken,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.registration, Some(Err(expected)));
}

#[then(expr = "el registro se rechaza porque el nombre de la organización {}")]
async fn registration_is_rejected_by_organization_name(world: &mut IdentityWorld, reason: String) {
    let violation = match reason.as_str() {
        "falta" => OrganizationNameViolation::Missing,
        "tiene más de 80 caracteres" => OrganizationNameViolation::TooLong,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(
        world.registration,
        Some(Err(Rejection::OrganizationName(violation)))
    );
}

#[then(expr = "no existe la cuenta {string}")]
async fn account_does_not_exist(world: &mut IdentityWorld, username: String) {
    assert!(find_account(world, &username).await.is_none());
}

#[then("no existe ninguna cuenta")]
async fn no_account_exists(world: &mut IdentityWorld) {
    assert_eq!(world.accounts.account_count(), 0);
}

// ---------------------------------------------------------------------------
// Sessions (E1-3)
// ---------------------------------------------------------------------------

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// A login from `device`, carrying the mark of known device it keeps, if
/// any, as a browser sends its cookie.
async fn log_in(
    world: &IdentityWorld,
    username: &str,
    device: &str,
    password: &str,
) -> Result<ceiba_identity::application::LoggedIn, LogInError> {
    let mark = world.device_marks.get(device).map(String::as_str);
    log_in_with_mark(world, username, device, mark, password).await
}

/// A login from a device that carries no mark of known device: anybody,
/// anywhere.
async fn log_in_anonymously(
    world: &IdentityWorld,
    username: &str,
    password: &str,
) -> Result<ceiba_identity::application::LoggedIn, LogInError> {
    log_in_with_mark(world, username, "portátil", None, password).await
}

async fn log_in_with_mark(
    world: &IdentityWorld,
    username: &str,
    device: &str,
    mark: Option<&str>,
    password: &str,
) -> Result<ceiba_identity::application::LoggedIn, LogInError> {
    log_in_use_case(world)
        .execute(log_in_command(username, device, mark, password))
        .await
}

pub(crate) fn log_in_command(
    username: &str,
    device: &str,
    mark: Option<&str>,
    password: &str,
) -> LogInCommand {
    LogInCommand {
        username: username.to_owned(),
        password: password.to_owned(),
        device: Some(device.to_owned()),
        device_token: mark.map(str::to_owned),
    }
}

pub(crate) type WorldLogIn<'w> = LogIn<
    'w,
    ceiba_identity::testing::InMemoryAccountRepository,
    ceiba_identity::testing::InMemorySessionRepository,
    ceiba_identity::testing::InMemoryLoginAttemptRepository,
    ceiba_identity::testing::InMemoryKnownDeviceRepository,
    crate::support::CountingPasswordHasher,
    ceiba_identity::testing::FakeSessionTokens,
    crate::support::RecordingEventPublisher,
    crate::support::FixedClock,
    crate::support::QueuedIdGenerator,
>;

pub(crate) fn log_in_use_case(world: &IdentityWorld) -> WorldLogIn<'_> {
    LogIn::new(
        &world.accounts,
        &world.sessions,
        &world.login_attempts,
        &world.known_devices,
        &world.hasher,
        &world.tokens,
        &world.events,
        &world.clock,
        &world.ids,
        world.session_policy,
        world.throttle_policy,
    )
}

/// Keeps what a successful login handed out to `device`: its session and,
/// when it got one, its new mark of known device.
pub(crate) fn remember_login(
    world: &mut IdentityWorld,
    device: String,
    logged_in: &ceiba_identity::application::LoggedIn,
) {
    if let Some(mark) = &logged_in.device_token {
        world
            .device_marks
            .insert(device.clone(), mark.expose().to_owned());
    }
    world.devices.insert(
        device,
        (logged_in.token.expose().to_owned(), logged_in.session_id),
    );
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

pub(crate) fn device_session(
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
    let checks_before = world.hasher.checks();
    world.login_at = Some(world.clock.now());
    let result = log_in(world, &username, &device, &password).await;
    world.password_checks = Some(world.hasher.checks() - checks_before);
    world.login = Some(match result {
        Ok(logged_in) => {
            remember_login(world, device, &logged_in);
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
    remember_login(world, device, &logged_in);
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
    assert!(
        matches!(
            world.login,
            Some(Err(LogInError::InvalidCredentials { .. }))
        ),
        "{:?}",
        world.login
    );
}

#[then(expr = "el rechazo dice que la cuenta era la de {string}")]
async fn rejection_names_account(world: &mut IdentityWorld, username: String) {
    let account = account_named(world, &username).await.id();
    assert_eq!(
        world.login,
        Some(Err(LogInError::InvalidCredentials {
            account: Some(account)
        }))
    );
}

#[then("el rechazo no dice ninguna cuenta")]
async fn rejection_names_no_account(world: &mut IdentityWorld) {
    assert_eq!(
        world.login,
        Some(Err(LogInError::InvalidCredentials { account: None }))
    );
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
pub(crate) async fn authenticated_from(
    world: &IdentityWorld,
    username: &str,
    device: &str,
) -> Authenticated {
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
    let mark = world.device_marks.get(device).cloned();
    change_password_as(world, authenticated, mark, current, new).await
}

async fn change_password_as(
    world: &IdentityWorld,
    authenticated: Authenticated,
    mark: Option<String>,
    current: &str,
    new: &str,
) -> Result<PasswordChanged, ChangePasswordError> {
    ChangePassword::new(
        &world.accounts,
        &world.sessions,
        &world.login_attempts,
        &world.known_devices,
        &world.hasher,
        &world.tokens,
        &world.events,
        &world.clock,
        &world.ids,
        world.throttle_policy,
    )
    .execute(
        authenticated.account_id,
        authenticated.session_id,
        ChangePasswordCommand {
            current_password: current.to_owned(),
            new_password: new.to_owned(),
            device_token: mark,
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
    let error = result.err();
    assert!(
        matches!(error, Some(LogInError::InvalidCredentials { .. })),
        "{error:?}"
    );
}

/// Fails `times` times to give the current password, from the session of
/// `device`, with the mark `mark` if there is one.
async fn fail_the_current_password(
    world: &IdentityWorld,
    username: &str,
    device: &str,
    mark: Option<String>,
    times: usize,
) {
    for _ in 0..times {
        let authenticated = authenticated_from(world, username, device).await;
        let result = change_password_as(
            world,
            authenticated,
            mark.clone(),
            WRONG_PASSWORD,
            "Otra-Clave-Nueva",
        )
        .await;
        assert_eq!(result, Err(ChangePasswordError::WrongCurrentPassword));
    }
}

#[given(
    expr = "que {string} falló {int} veces seguidas la contraseña actual desde {string} al cambiarla"
)]
async fn failed_the_current_password(
    world: &mut IdentityWorld,
    username: String,
    times: usize,
    device: String,
) {
    let mark = world.device_marks.get(&device).cloned();
    fail_the_current_password(world, &username, &device, mark, times).await;
}

#[given(
    expr = "que {string} falló {int} veces seguidas la contraseña actual sin dispositivo conocido al cambiarla"
)]
async fn failed_the_current_password_without_mark(
    world: &mut IdentityWorld,
    username: String,
    times: usize,
) {
    fail_the_current_password(world, &username, "portátil", None, times).await;
}

#[given(
    expr = "que {string} acierta la contraseña actual desde {string} con una nueva que no cumple las reglas"
)]
async fn gives_the_current_password(world: &mut IdentityWorld, username: String, device: String) {
    let result = change_password(world, &username, &device, PASSWORD, "corta").await;
    assert!(
        matches!(result, Err(ChangePasswordError::Password(_))),
        "{result:?}"
    );
}

#[then(expr = "el cambio se rechaza porque hay demasiados intentos hasta el {string}")]
async fn change_has_too_many_attempts(world: &mut IdentityWorld, retry_at: String) {
    assert_eq!(
        world.password_change,
        Some(Err(ChangePasswordError::TooManyAttempts {
            retry_at: instant(&retry_at)
        }))
    );
}

#[when("el sistema olvida las sesiones terminadas")]
async fn forgets_ended_sessions(world: &mut IdentityWorld) {
    ForgetEndedSessions::new(&world.sessions, &world.clock)
        .execute()
        .await
        .unwrap();
}

#[then(expr = "{string} tiene guardada solo la sesión del {string}")]
async fn only_that_session_is_stored(world: &mut IdentityWorld, username: String, device: String) {
    let account = account_named(world, &username).await.id();
    let stored = world.sessions.list_by_account(account).await.unwrap();
    let devices: Vec<_> = stored
        .iter()
        .map(|session| session.device().map(|device| device.as_str()))
        .collect();
    assert_eq!(devices, [Some(device.as_str())]);
}

#[then(expr = "{string} no tiene guardada ninguna sesión")]
async fn no_session_is_stored(world: &mut IdentityWorld, username: String) {
    let account = account_named(world, &username).await.id();
    assert!(
        world
            .sessions
            .list_by_account(account)
            .await
            .unwrap()
            .is_empty()
    );
}

#[when("el sistema olvida los códigos terminados para restablecer la contraseña")]
async fn forgets_ended_codes(world: &mut IdentityWorld) {
    ForgetEndedPasswordResets::new(&password_resets(world), &world.clock)
        .execute()
        .await
        .unwrap();
}

#[then(expr = "quedan guardados {int} códigos para restablecer la contraseña")]
async fn codes_are_stored(world: &mut IdentityWorld, count: usize) {
    assert_eq!(password_resets(world).stored_resets().len(), count);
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
        change_password_as(world, authenticated, None, &current, &new),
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
        change_password_as(world, first, None, "Clave-de-Prueba", &first_new),
        change_password_as(world, second, None, "Clave-de-Prueba", &second_new),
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
// Required email (D8) and seeing who belongs to the organization (E1-5)
// ---------------------------------------------------------------------------

#[then(expr = "la cuenta {string} tiene el correo {string}")]
async fn account_has_email(world: &mut IdentityWorld, username: String, email: String) {
    let account = account_named(world, &username).await;
    assert_eq!(account.email().map(|e| e.as_str()), Some(email.as_str()));
}

#[then(expr = "el registro se rechaza porque el correo {}")]
async fn registration_is_rejected_by_email(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "falta" => Rejection::Email(EmailViolation::Missing),
        "no tiene un formato válido" => Rejection::Email(EmailViolation::Malformed),
        "ya está en uso" => Rejection::EmailTaken,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.registration, Some(Err(expected)));
}

async fn list_members(
    world: &IdentityWorld,
    actor: AccountId,
) -> Result<Vec<MemberSummary>, ListMembersError> {
    let organizations = organizations(world);
    ListMembers::new(&world.accounts, &organizations)
        .execute(actor, organization(world))
        .await
}

#[when(expr = "{string} consulta quién pertenece a la organización")]
async fn lists_members(world: &mut IdentityWorld, username: String) {
    let actor = account_named(world, &username).await.id();
    world.member_list = Some(list_members(world, actor).await);
}

#[when("alguien sin cuenta consulta quién pertenece a la organización")]
async fn nobody_lists_members(world: &mut IdentityWorld) {
    let nobody = AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH));
    world.member_list = Some(list_members(world, nobody).await);
}

#[then("ve estos miembros:")]
async fn sees_members(world: &mut IdentityWorld, step: &cucumber::gherkin::Step) {
    let table = step.table.as_ref().expect("a table of members");
    let expected: Vec<Vec<String>> = table.rows.iter().skip(1).cloned().collect();
    let listed: &Vec<MemberSummary> = world
        .member_list
        .as_ref()
        .expect("the members were listed")
        .as_ref()
        .expect("the members were listed without error");
    let seen: Vec<Vec<String>> = listed
        .iter()
        .map(|member| {
            vec![
                member.username.clone(),
                role_text(member.role).to_owned(),
                if member.expelled {
                    "expulsada"
                } else if member.left {
                    "salió"
                } else if member.active {
                    "activa"
                } else {
                    "desactivada"
                }
                .to_owned(),
                member.email.clone().unwrap_or_default(),
            ]
        })
        .collect();
    assert_eq!(seen, expected);
}

#[then("la consulta de miembros se rechaza")]
async fn member_list_is_refused(world: &mut IdentityWorld) {
    assert_eq!(world.member_list, Some(Err(ListMembersError::NotAllowed)));
}

// ---------------------------------------------------------------------------
// Resetting a password with a one-time code (E1-6)
// ---------------------------------------------------------------------------

async fn issue_code(
    world: &IdentityWorld,
    admin: &str,
    username: &str,
) -> Result<IssuedPasswordReset, IssuePasswordResetError> {
    issue_code_with(world, &organizations(world), admin, username).await
}

async fn issue_code_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    admin: &str,
    username: &str,
) -> Result<IssuedPasswordReset, IssuePasswordResetError> {
    let actor = account_named(world, admin).await.id();
    IssuePasswordReset::new(
        &world.accounts,
        organizations,
        &password_resets(world),
        &world.tokens,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world), username)
    .await
}

async fn use_code(
    world: &IdentityWorld,
    code: &str,
    new: &str,
) -> Result<(), CompletePasswordResetError> {
    use_code_with(world, &organizations(world), code, new).await
}

pub(crate) async fn use_code_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    code: &str,
    new: &str,
) -> Result<(), CompletePasswordResetError> {
    CompletePasswordReset::new(
        &world.accounts,
        organizations,
        &password_resets(world),
        &world.sessions,
        &world.login_attempts,
        &world.known_devices,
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

pub(crate) fn issued_code(world: &IdentityWorld) -> String {
    world.reset_code.clone().expect("someone issued a code")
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

#[when(
    expr = "{string} acepta la propiedad justo después de que se compruebe su código para elegir la contraseña {string}"
)]
async fn accepts_while_using_code(world: &mut IdentityWorld, username: String, new: String) {
    let result = {
        let world = &*world;
        let organizations =
            InterruptedOrganizations::new(world, &username, Meanwhile::AcceptsOwnership).await;
        use_code_with(world, &organizations, &issued_code(world), &new).await
    };
    world.code_use = Some(result);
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
        "no tiene permiso" => IssuePasswordResetError::NotAllowed,
        "pertenece a otra organización" => IssuePasswordResetError::BelongsToAnotherOrganization,
        "es owner de una organización" => IssuePasswordResetError::TargetIsOwner,
        "la cuenta no existe" => IssuePasswordResetError::AccountNotFound,
        "es su propia cuenta" => IssuePasswordResetError::OwnAccount,
        "la cuenta está desactivada" => IssuePasswordResetError::AccountDeactivated,
        "algo cambió mientras tanto" => IssuePasswordResetError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.code_issue, Some(Err(expected)));
}

/// The scenarios about something else start from an account that is already
/// deactivated, also that of an Owner, as in a server converted by the
/// migration 0008. How a person deactivates it is in `activation.rs`.
#[given(expr = "que la cuenta {string} está desactivada")]
async fn account_is_deactivated(world: &mut IdentityWorld, username: String) {
    deactivate(world, &username).await;
}

/// Stores the account inactive directly, whoever it is.
async fn deactivate(world: &IdentityWorld, username: &str) {
    let account = account_named(world, username).await;
    let deactivated = Account::restore(
        account.id(),
        account.username().clone(),
        account.email().cloned(),
        account.password_hash().cloned(),
        account.credential_version(),
        false,
        account.created_at(),
        account.updated_at(),
    );
    let outcome = world.accounts.save(&deactivated, &[]).await.unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    // As deactivating does (E1-10): every membership of the account takes a new revision,
    // so the copies other modules keep see the change (D25).
    let organizations = organizations(world);
    for mut member in organizations.memberships_of(account.id()).await.unwrap() {
        member.account_activation_changed(account.updated_at());
        let outcome = organizations.save_member(&member, None, &[]).await.unwrap();
        assert_eq!(outcome, SaveMemberOutcome::Saved);
    }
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

// ---------------------------------------------------------------------------
// Expelling and readmitting a member (E1-7)
// ---------------------------------------------------------------------------

async fn expel(world: &IdentityWorld, actor: &str, username: &str) -> Result<(), ExpelMemberError> {
    expel_with(world, &organizations(world), actor, username).await
}

/// Expels through `organizations`: the scenario's storage, or one that
/// changes something in the middle of the use case.
pub(crate) async fn expel_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    actor: &str,
    username: &str,
) -> Result<(), ExpelMemberError> {
    let actor = account_named(world, actor).await.id();
    ExpelMember::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world), username)
    .await
}

async fn readmit(
    world: &IdentityWorld,
    actor: &str,
    username: &str,
) -> Result<(), ReadmitMemberError> {
    readmit_with(world, &organizations(world), actor, username).await
}

async fn readmit_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    actor: &str,
    username: &str,
) -> Result<(), ReadmitMemberError> {
    let actor = account_named(world, actor).await.id();
    ReadmitMember::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world), username)
    .await
}

#[given(expr = "que {string} expulsó a {string}")]
#[when(expr = "{string} expulsa a {string}")]
async fn expels(world: &mut IdentityWorld, actor: String, username: String) {
    expel(world, &actor, &username).await.unwrap();
}

#[when(expr = "{string} intenta expulsar a {string}")]
async fn tries_to_expel(world: &mut IdentityWorld, actor: String, username: String) {
    world.expulsion = Some(expel(world, &actor, &username).await);
}

#[then(expr = "la expulsión se rechaza porque {}")]
async fn expulsion_is_refused(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "no tiene permiso" => ExpelMemberError::NotAllowed,
        "es el owner" => ExpelMemberError::TargetIsOwner,
        "es su propia cuenta" => ExpelMemberError::OwnAccount,
        "la cuenta no existe" => ExpelMemberError::AccountNotFound,
        "ya está expulsado" | "ya está expulsada" => ExpelMemberError::AlreadyExpelled,
        "algo cambió mientras tanto" => ExpelMemberError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.expulsion, Some(Err(expected)));
}

#[given(expr = "que {string} readmitió a {string}")]
#[when(expr = "{string} readmite a {string}")]
async fn readmits(world: &mut IdentityWorld, actor: String, username: String) {
    readmit(world, &actor, &username).await.unwrap();
}

#[when(expr = "{string} intenta readmitir a {string}")]
async fn tries_to_readmit(world: &mut IdentityWorld, actor: String, username: String) {
    world.readmission = Some(readmit(world, &actor, &username).await);
}

#[then(expr = "la readmisión se rechaza porque {}")]
async fn readmission_is_refused(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "no tiene permiso" => ReadmitMemberError::NotAllowed,
        "la cuenta no existe" => ReadmitMemberError::AccountNotFound,
        "es su propia cuenta" => ReadmitMemberError::OwnAccount,
        "no está expulsado" | "no está expulsada" => ReadmitMemberError::NotExpelled,
        "algo cambió mientras tanto" => ReadmitMemberError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.readmission, Some(Err(expected)));
}

async fn is_expelled(world: &IdentityWorld, username: &str) -> bool {
    let account_id = account_named(world, username).await.id();
    organizations(world)
        .find_member(organization(world), account_id)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{username:?} is not a member"))
        .is_expelled()
}

#[then(expr = "{string} está expulsado/expulsada de la organización")]
async fn expelled(world: &mut IdentityWorld, username: String) {
    assert!(
        is_expelled(world, &username).await,
        "{username:?} is not expelled"
    );
}

#[then(expr = "{string} no está expulsado/expulsada de la organización")]
async fn not_expelled(world: &mut IdentityWorld, username: String) {
    assert!(
        !is_expelled(world, &username).await,
        "{username:?} is expelled"
    );
}

#[then(expr = "{string} no puede consultar el código del equipo")]
async fn cannot_view_team_code(world: &mut IdentityWorld, username: String) {
    let actor = account_named(world, &username).await.id();
    let organizations = organizations(world);
    let result = ViewTeamCode::new(&world.accounts, &organizations)
        .execute(actor, organization(world))
        .await;
    assert_eq!(result.map(|_| ()), Err(ViewTeamCodeError::NotAllowed));
}

#[then(expr = "{string} no puede expulsar a {string}")]
async fn cannot_expel(world: &mut IdentityWorld, actor: String, username: String) {
    assert_eq!(
        expel(world, &actor, &username).await,
        Err(ExpelMemberError::NotAllowed)
    );
}

pub(crate) async fn regenerate_team_code(
    world: &IdentityWorld,
    username: &str,
) -> Result<String, RegenerateTeamCodeError> {
    regenerate_team_code_with(world, &organizations(world), username).await
}

async fn regenerate_team_code_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    username: &str,
) -> Result<String, RegenerateTeamCodeError> {
    let actor = account_named(world, username).await.id();
    RegenerateTeamCode::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
        &world.team_codes,
    )
    .execute(actor, organization(world))
    .await
    .map(|team_code| team_code.to_string())
}

#[given(expr = "que {string} regeneró el código del equipo")]
async fn regenerated_team_code(world: &mut IdentityWorld, username: String) {
    regenerate_team_code(world, &username).await.unwrap();
}

#[when(expr = "{string} regenera el código del equipo")]
#[when(expr = "{string} intenta regenerar el código del equipo")]
async fn regenerates_team_code(world: &mut IdentityWorld, username: String) {
    world.team_code_regeneration = Some(regenerate_team_code(world, &username).await);
}

#[then(expr = "obtiene el código del equipo nuevo {string}")]
async fn new_team_code_is_shown(world: &mut IdentityWorld, team_code: String) {
    assert_eq!(world.team_code_regeneration, Some(Ok(team_code)));
}

#[then(expr = "la regeneración se rechaza porque {}")]
async fn regeneration_is_refused(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "no tiene permiso" => RegenerateTeamCodeError::NotAllowed,
        "el código cambió mientras tanto" => RegenerateTeamCodeError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.team_code_regeneration, Some(Err(expected)));
}

#[when(expr = "{string} y {string} regeneran a la vez el código del equipo")]
async fn regenerate_at_once(world: &mut IdentityWorld, first: String, second: String) {
    // Both read the organization before either saves it.
    let (first, second) = futures::join!(
        regenerate_team_code(world, &first),
        regenerate_team_code(world, &second),
    );
    world.simultaneous_regenerations = vec![first, second];
}

#[then("solo una de las dos regeneraciones se acepta")]
async fn only_one_regeneration_is_accepted(world: &mut IdentityWorld) {
    let accepted = world
        .simultaneous_regenerations
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(
        accepted, 1,
        "results: {:?}",
        world.simultaneous_regenerations
    );
}

#[then("la otra regeneración se rechaza porque el código cambió mientras tanto")]
async fn the_other_regeneration_is_stale(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world
        .simultaneous_regenerations
        .iter()
        .filter(|result| result.is_err())
        .collect();
    assert_eq!(rejected, [&Err(RegenerateTeamCodeError::Changed)]);
}

#[then("el código del equipo de la organización es el de la regeneración aceptada")]
async fn team_code_is_the_accepted_one(world: &mut IdentityWorld) {
    let accepted = world
        .simultaneous_regenerations
        .iter()
        .find_map(|result| result.clone().ok())
        .expect("one regeneration was accepted");
    organization_team_code_is(world, accepted).await;
}

#[when(expr = "{string} expulsa a {string} mientras {string} regenera el código del equipo")]
async fn expels_during_a_regeneration(
    world: &mut IdentityWorld,
    actor: String,
    expelled: String,
    regenerator: String,
) {
    // The expulsion is polled first: it reaches its save before the
    // regeneration, which has already authorized its actor, saves its own.
    let (expulsion, regeneration) = futures::join!(
        expel(world, &actor, &expelled),
        regenerate_team_code(world, &regenerator),
    );
    expulsion.unwrap();
    world.team_code_regeneration = Some(regeneration);
}

#[when(
    expr = "{string} regenera el código del equipo mientras una persona se registra con el código del equipo {string} y el nombre de usuario {string}"
)]
async fn regenerates_during_a_registration(
    world: &mut IdentityWorld,
    actor: String,
    team_code: String,
    username: String,
) {
    // The regeneration is polled first: the registration validates the
    // previous code before the new one is saved, and saves afterwards.
    let email = default_email(&username);
    let (regeneration, registration) = futures::join!(
        regenerate_team_code(world, &actor),
        register(world, &team_code, &username, &email, PASSWORD),
    );
    world.team_code_regeneration = Some(regeneration);
    world.registration = Some(registration);
}

#[when(expr = "la cuenta {string} se desactiva mientras {string} regenera el código del equipo")]
async fn deactivated_during_a_regeneration(
    world: &mut IdentityWorld,
    deactivated: String,
    regenerator: String,
) {
    // The deactivation is polled first: it reaches its save before the
    // regeneration, which has already authorized its actor, saves its own.
    let ((), regeneration) = futures::join!(
        deactivate(world, &deactivated),
        regenerate_team_code(world, &regenerator),
    );
    world.team_code_regeneration = Some(regeneration);
}

async fn allowed_to(world: &IdentityWorld, username: &str, action: OrganizationAction) -> bool {
    let actor = account_named(world, username).await.id();
    let organizations = organizations(world);
    CheckOrganizationPermission::new(&world.accounts, &organizations)
        .execute(actor, organization(world), action)
        .await
        .unwrap()
}

#[then(expr = "{string} puede crear proyectos en la organización")]
async fn can_create_projects(world: &mut IdentityWorld, username: String) {
    assert!(allowed_to(world, &username, OrganizationAction::CreateProjects).await);
}

#[then(expr = "{string} no puede crear proyectos en la organización")]
async fn cannot_create_projects(world: &mut IdentityWorld, username: String) {
    assert!(!allowed_to(world, &username, OrganizationAction::CreateProjects).await);
}

#[then(expr = "{string} puede trabajar en los proyectos de la organización")]
async fn can_use_projects(world: &mut IdentityWorld, username: String) {
    assert!(allowed_to(world, &username, OrganizationAction::UseProjects).await);
}

#[then(expr = "{string} no puede trabajar en los proyectos de la organización")]
async fn cannot_use_projects(world: &mut IdentityWorld, username: String) {
    assert!(!allowed_to(world, &username, OrganizationAction::UseProjects).await);
}

#[then(expr = "el owner de la organización es {string}")]
async fn owner_is(world: &mut IdentityWorld, username: String) {
    let expected = account_named(world, &username).await.id();
    let organizations = organizations(world);
    let owner = FindOrganizationOwner::new(&organizations)
        .execute(organization(world))
        .await
        .unwrap();
    assert_eq!(owner, Some(expected));
}

#[then("una organización que no existe no tiene owner")]
async fn unknown_organization_has_no_owner(world: &mut IdentityWorld) {
    let organizations = organizations(world);
    let unknown = OrganizationId::new(Id::new_v7(Timestamp::UNIX_EPOCH));
    let owner = FindOrganizationOwner::new(&organizations)
        .execute(unknown)
        .await
        .unwrap();
    assert_eq!(owner, None);
}

async fn standing_of(world: &IdentityWorld, username: &str) -> Option<MemberStanding> {
    let account = account_named(world, username).await.id();
    let organizations = organizations(world);
    FindMemberStanding::new(&world.accounts, &organizations)
        .execute(account, organization(world))
        .await
        .unwrap()
}

#[then(
    expr = "{string} puede trabajar en la organización, con la revisión {int} y admitido desde la revisión {int}"
)]
async fn may_work_with_revision(
    world: &mut IdentityWorld,
    username: String,
    revision: u32,
    admission_revision: u32,
) {
    let standing = standing_of(world, &username).await;
    assert_eq!(
        standing,
        Some(MemberStanding {
            may_use_projects: true,
            revision,
            admission_revision,
        })
    );
}

#[then(
    expr = "{string} no puede trabajar en la organización, con la revisión {int} y admitido desde la revisión {int}"
)]
async fn may_not_work_with_revision(
    world: &mut IdentityWorld,
    username: String,
    revision: u32,
    admission_revision: u32,
) {
    let standing = standing_of(world, &username).await;
    assert_eq!(
        standing,
        Some(MemberStanding {
            may_use_projects: false,
            revision,
            admission_revision,
        })
    );
}

#[then(expr = "{string} no tiene situación en la organización")]
async fn has_no_standing(world: &mut IdentityWorld, username: String) {
    assert_eq!(standing_of(world, &username).await, None);
}

// E3-3: the table of each role, and exactly one Owner.

fn organization_action_from_text(text: &str) -> OrganizationAction {
    match text {
        "ver quién pertenece" => OrganizationAction::ViewMembers,
        "ver los correos de los miembros" => OrganizationAction::ViewMemberEmails,
        "ver el código del equipo" => OrganizationAction::ViewTeamCode,
        "regenerar el código del equipo" => OrganizationAction::RegenerateTeamCode,
        "generar códigos de restablecimiento" => OrganizationAction::IssuePasswordReset,
        "expulsar y readmitir miembros" => OrganizationAction::ExpelMembers,
        "crear proyectos" => OrganizationAction::CreateProjects,
        "trabajar en sus proyectos" => OrganizationAction::UseProjects,
        "elegir los plugins" => OrganizationAction::ManagePlugins,
        "conectar la IA" => OrganizationAction::ConfigureAi,
        "administrar cualquier proyecto" => OrganizationAction::AdministerProjects,
        "nombrar y quitar admins" => OrganizationAction::ManageAdmins,
        "transferir la propiedad" => OrganizationAction::TransferOwnership,
        "cambiar el nombre" => OrganizationAction::Rename,
        "salir por su cuenta" => OrganizationAction::Leave,
        "responder a una transferencia" => OrganizationAction::AnswerOwnershipTransfer,
        other => panic!("unknown action {other:?}"),
    }
}

// A regular expression: «puede» or «no puede», and an action of several
// words, sit in the middle of the sentence.
#[then(regex = r#"^el sistema responde que "([^"]*)" (puede|no puede) (.+) en la organización$"#)]
async fn system_answers(
    world: &mut IdentityWorld,
    username: String,
    answer: String,
    action: String,
) {
    let action = organization_action_from_text(&action);
    let allowed = allowed_to(world, &username, action).await;
    assert_eq!(allowed, answer == "puede", "{username:?} {action:?}");
}

#[then("la organización tiene exactamente un owner")]
async fn exactly_one_owner(world: &mut IdentityWorld) {
    // Every member as stored, expelled ones too.
    let owners = organizations(world)
        .list_members(organization(world))
        .await
        .unwrap()
        .into_iter()
        .filter(|member| member.role() == OrganizationRole::Owner)
        .count();
    assert_eq!(owners, 1);
}

// ---------------------------------------------------------------------------
// Meanwhile: the actor loses the authority between the authorization and the
// save (E1-6, E1-7)
// ---------------------------------------------------------------------------

/// What happens to the actor right after it is authorized.
#[derive(Debug, Clone)]
pub(crate) enum Meanwhile {
    /// The account with this username expels the watched account.
    ExpelledBy(String),
    /// The account with this username removes the actor as an admin.
    RemovedAsAdminBy(String),
    /// The actor's account is deactivated.
    Deactivated,
    /// The watched account accepts the ownership it was offered (E18-5).
    AcceptsOwnership,
    /// The watched account joins another organization with this code (E18-2).
    JoinsWith(String),
    /// The watched account leaves the organization (E18-9).
    Leaves,
    /// The team code of the other organization is regenerated by its Owner.
    OtherCodeRegenerated,
}

/// The organizations of the scenario's storage, which change the actor's
/// standing right after the use case reads the actor's membership to
/// authorize it: between the authorization and the save, every time, with
/// no race to win. A scenario may watch the member being changed instead of
/// the actor, to change it right after it is read.
pub(crate) struct InterruptedOrganizations<'w> {
    world: &'w IdentityWorld,
    inner: InMemoryOrganizationRepository,
    /// The watched account and what happens to it; taken the first time its
    /// membership is read.
    pending: std::sync::Mutex<Option<(AccountId, String, Meanwhile)>>,
}

impl<'w> InterruptedOrganizations<'w> {
    pub(crate) async fn new(world: &'w IdentityWorld, actor: &str, meanwhile: Meanwhile) -> Self {
        let actor_id = account_named(world, actor).await.id();
        Self {
            world,
            inner: organizations(world),
            pending: std::sync::Mutex::new(Some((actor_id, actor.to_owned(), meanwhile))),
        }
    }

    async fn interrupt_if_due(&self, account_id: AccountId) {
        let due = {
            let mut pending = self.pending.lock().unwrap();
            if pending.as_ref().is_some_and(|(id, _, _)| *id == account_id) {
                pending.take()
            } else {
                None
            }
        };
        match due {
            Some((_, actor, Meanwhile::ExpelledBy(by))) => {
                expel(self.world, &by, &actor).await.unwrap();
            }
            Some((_, actor, Meanwhile::RemovedAsAdminBy(by))) => {
                change_role(self.world, &by, &actor, OrganizationRole::Member)
                    .await
                    .unwrap();
            }
            Some((_, actor, Meanwhile::Deactivated)) => deactivate(self.world, &actor).await,
            Some((_, actor, Meanwhile::AcceptsOwnership)) => {
                accept_ownership(self.world, &actor).await;
            }
            Some((_, actor, Meanwhile::JoinsWith(code))) => {
                crate::joining::join(self.world, &actor, &code)
                    .await
                    .unwrap();
            }
            Some((_, actor, Meanwhile::Leaves)) => {
                crate::leaving::leave(self.world, &actor).await.unwrap();
            }
            Some((_, _, Meanwhile::OtherCodeRegenerated)) => {
                crate::joining::regenerate_other_code(self.world).await;
            }
            None => {}
        }
    }
}

impl OrganizationRepository for InterruptedOrganizations<'_> {
    async fn save_founding(
        &self,
        account: &Account,
        organization: &Organization,
        owner: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<FoundingOutcome, StorageError> {
        self.inner
            .save_founding(account, organization, owner, events)
            .await
    }

    async fn register_member(
        &self,
        account: &Account,
        member: &OrganizationMember,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> Result<RegisterMemberOutcome, StorageError> {
        self.inner
            .register_member(account, member, team_code, events)
            .await
    }

    async fn save_another_founding(
        &self,
        account: &Account,
        organization: &Organization,
        owner: &OrganizationMember,
        max_owned: u32,
        events: &[IdentityEvent],
    ) -> Result<FoundAnotherOutcome, StorageError> {
        // Founding reads no membership: the change comes right before.
        self.interrupt_if_due(account.id()).await;
        self.inner
            .save_another_founding(account, organization, owner, max_owned, events)
            .await
    }

    async fn save_joined_member(
        &self,
        account: &Account,
        member: &OrganizationMember,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> Result<JoinOutcome, StorageError> {
        self.inner
            .save_joined_member(account, member, team_code, events)
            .await
    }

    async fn find_by_id(&self, id: OrganizationId) -> Result<Option<Organization>, StorageError> {
        self.inner.find_by_id(id).await
    }

    async fn has_any(&self) -> Result<bool, StorageError> {
        self.inner.has_any().await
    }

    async fn save_organization(
        &self,
        organization: &Organization,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<SaveOrganizationOutcome, StorageError> {
        self.inner
            .save_organization(organization, actor, events)
            .await
    }

    async fn find_by_team_code(
        &self,
        team_code: &TeamCode,
    ) -> Result<Option<Organization>, StorageError> {
        self.inner.find_by_team_code(team_code).await
    }

    async fn find_member(
        &self,
        organization_id: OrganizationId,
        account_id: AccountId,
    ) -> Result<Option<OrganizationMember>, StorageError> {
        let found = self.inner.find_member(organization_id, account_id).await;
        self.interrupt_if_due(account_id).await;
        found
    }

    async fn list_members(
        &self,
        organization_id: OrganizationId,
    ) -> Result<Vec<OrganizationMember>, StorageError> {
        self.inner.list_members(organization_id).await
    }

    async fn memberships_of(
        &self,
        account_id: AccountId,
    ) -> Result<Vec<OrganizationMember>, StorageError> {
        let found = self.inner.memberships_of(account_id).await;
        self.interrupt_if_due(account_id).await;
        found
    }

    async fn save_member(
        &self,
        member: &OrganizationMember,
        actor: Option<&OrganizationMember>,
        events: &[IdentityEvent],
    ) -> Result<SaveMemberOutcome, StorageError> {
        self.inner.save_member(member, actor, events).await
    }

    async fn find_ownership_transfer(
        &self,
        organization_id: OrganizationId,
    ) -> Result<Option<OwnershipTransfer>, StorageError> {
        self.inner.find_ownership_transfer(organization_id).await
    }

    async fn save_ownership_offer(
        &self,
        transfer: &OwnershipTransfer,
        replaced: Option<OwnershipTransferId>,
        owner: &OrganizationMember,
        recipient: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        self.inner
            .save_ownership_offer(transfer, replaced, owner, recipient, events)
            .await
    }

    async fn end_ownership_transfer(
        &self,
        transfer: OwnershipTransferId,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        self.inner
            .end_ownership_transfer(transfer, actor, events)
            .await
    }

    async fn save_ownership_handover(
        &self,
        transfer: OwnershipTransferId,
        previous_owner: &OrganizationMember,
        new_owner: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        self.inner
            .save_ownership_handover(transfer, previous_owner, new_owner, events)
            .await
    }
}

/// The result of an action whose actor lost the authority meanwhile.
enum Interrupted {
    Expulsion(Result<(), ExpelMemberError>),
    Readmission(Result<(), ReadmitMemberError>),
    CodeIssue(Result<(), IssuePasswordResetError>),
    Regeneration(Result<String, RegenerateTeamCodeError>),
    RoleChange(Result<(), ChangeOrganizationRoleError>),
}

/// `actor` starts `action` on `target`, and `meanwhile` happens to it right
/// after it is authorized.
async fn act_meanwhile(
    world: &mut IdentityWorld,
    actor: &str,
    action: &str,
    target: &str,
    meanwhile: Meanwhile,
) {
    let interrupted = {
        let world = &*world;
        let organizations = InterruptedOrganizations::new(world, actor, meanwhile).await;
        match action {
            "expulsar a" => {
                Interrupted::Expulsion(expel_with(world, &organizations, actor, target).await)
            }
            "readmitir a" => {
                Interrupted::Readmission(readmit_with(world, &organizations, actor, target).await)
            }
            "generar un código para restablecer la contraseña de" => Interrupted::CodeIssue(
                issue_code_with(world, &organizations, actor, target)
                    .await
                    .map(|_| ()),
            ),
            "quitar como admin a" => Interrupted::RoleChange(
                change_role_with(
                    world,
                    &organizations,
                    actor,
                    target,
                    OrganizationRole::Member,
                )
                .await,
            ),
            "regenerar el código del equipo" => Interrupted::Regeneration(
                regenerate_team_code_with(world, &organizations, actor).await,
            ),
            other => panic!("unknown action {other:?}"),
        }
    };
    match interrupted {
        Interrupted::Expulsion(result) => world.expulsion = Some(result),
        Interrupted::Readmission(result) => world.readmission = Some(result),
        Interrupted::CodeIssue(result) => world.code_issue = Some(result),
        Interrupted::Regeneration(result) => world.team_code_regeneration = Some(result),
        Interrupted::RoleChange(result) => world.role_change = Some(result),
    }
}

#[when(
    regex = r#"^"([^"]*)" expulsa a "([^"]*)" justo después de que "([^"]*)" empiece a (expulsar a|readmitir a|generar un código para restablecer la contraseña de) "([^"]*)"$"#
)]
async fn expelled_right_after_authorization(
    world: &mut IdentityWorld,
    expelled_by: String,
    expelled: String,
    actor: String,
    action: String,
    target: String,
) {
    assert_eq!(expelled, actor, "the scenario expels the one who acts");
    act_meanwhile(
        world,
        &actor,
        &action,
        &target,
        Meanwhile::ExpelledBy(expelled_by),
    )
    .await;
}

#[when(
    regex = r#"^la cuenta "([^"]*)" se desactiva justo después de que "([^"]*)" empiece a (expulsar a|readmitir a|generar un código para restablecer la contraseña de) "([^"]*)"$"#
)]
async fn deactivated_right_after_authorization(
    world: &mut IdentityWorld,
    deactivated: String,
    actor: String,
    action: String,
    target: String,
) {
    assert_eq!(
        deactivated, actor,
        "the scenario deactivates the one who acts"
    );
    act_meanwhile(world, &actor, &action, &target, Meanwhile::Deactivated).await;
}

#[then(expr = "no se emite el evento {string} para la cuenta {string}")]
async fn event_is_not_emitted_for(world: &mut IdentityWorld, event_name: String, username: String) {
    let account_id = account_named(world, &username).await.id();
    let emitted = world
        .events
        .published()
        .iter()
        .any(|event| event.name() == event_name && event.account_id() == account_id);
    assert!(!emitted, "event {event_name:?} for {username:?} emitted");
}

#[then(expr = "no se guarda ningún código para restablecer la contraseña de {string}")]
async fn no_code_is_stored_for(world: &mut IdentityWorld, username: String) {
    let account_id = account_named(world, &username).await.id();
    let stored = password_resets(world).stored_resets();
    assert!(
        stored.iter().all(|reset| reset.account_id() != account_id),
        "{stored:?}"
    );
    let issued = password_resets(world)
        .stored_events()
        .iter()
        .any(|event| event.name() == "PasswordResetIssued");
    assert!(!issued, "a PasswordResetIssued event is stored");
}

#[when(expr = "{string} y {string} se expulsan a la vez el uno al otro")]
async fn expel_each_other_at_once(world: &mut IdentityWorld, first: String, second: String) {
    // Both authorize and read the other before either saves.
    let (first, second) =
        futures::join!(expel(world, &first, &second), expel(world, &second, &first),);
    world.simultaneous_expulsions = vec![first, second];
}

#[then("solo una de las dos expulsiones se acepta")]
async fn only_one_expulsion_is_accepted(world: &mut IdentityWorld) {
    let accepted = world
        .simultaneous_expulsions
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(accepted, 1, "results: {:?}", world.simultaneous_expulsions);
}

#[then("la otra expulsión se rechaza porque algo cambió mientras tanto")]
async fn the_other_expulsion_is_stale(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world
        .simultaneous_expulsions
        .iter()
        .filter(|result| result.is_err())
        .collect();
    assert_eq!(rejected, [&Err(ExpelMemberError::Changed)]);
}

#[then(expr = "solo uno de {string} y {string} está expulsado de la organización")]
async fn only_one_of_them_is_expelled(world: &mut IdentityWorld, first: String, second: String) {
    let first = is_expelled(world, &first).await;
    let second = is_expelled(world, &second).await;
    assert!(first != second, "expelled: {first} and {second}");
}

// ---------------------------------------------------------------------------
// Limiting the login attempts (E1-11)
// ---------------------------------------------------------------------------

/// A password nobody in the scenarios has.
const WRONG_PASSWORD: &str = "Clave-de-Otra";

fn pass(world: &IdentityWorld, duration: Duration) {
    world.clock.set(world.clock.now().saturating_add(duration));
}

/// `times` attempts in a row with a wrong password, as `username`.
async fn fail_in_a_row(world: &mut IdentityWorld, username: &str, times: usize) {
    let mut results = Vec::with_capacity(times);
    for _ in 0..times {
        let result = log_in_anonymously(world, username, WRONG_PASSWORD).await;
        results.push(result.map(|logged_in| logged_in.expires_at));
    }
    world.attempt_results = results;
}

#[given(expr = "que {string} falló {int} veces seguidas al iniciar sesión")]
#[when(expr = "{string} falla {int} veces seguidas al iniciar sesión")]
async fn fails_in_a_row(world: &mut IdentityWorld, username: String, times: usize) {
    fail_in_a_row(world, &username, times).await;
}

#[given(
    expr = "que {string} falló {int} veces seguidas al iniciar sesión, esperando cada vez que hizo falta"
)]
async fn failed_waiting_each_time(world: &mut IdentityWorld, username: String, times: usize) {
    let mut failed = 0;
    while failed < times {
        match log_in_anonymously(world, &username, WRONG_PASSWORD).await {
            Err(LogInError::InvalidCredentials { .. }) => failed += 1,
            // An attempt during the wait does not count: wait, and try again.
            Err(LogInError::TooManyAttempts { retry_at }) => world.clock.set(retry_at),
            other => panic!("unexpected result {:?}", other.map(|l| l.expires_at)),
        }
    }
}

#[then(expr = "los {int} intentos se rechazan porque el usuario o la contraseña no son correctos")]
async fn attempts_have_wrong_credentials(world: &mut IdentityWorld, times: usize) {
    assert_eq!(world.attempt_results.len(), times);
    assert!(
        world
            .attempt_results
            .iter()
            .all(|result| matches!(result, Err(LogInError::InvalidCredentials { .. }))),
        "{:?}",
        world.attempt_results
    );
}

#[then(expr = "el inicio de sesión se rechaza porque hay demasiados intentos hasta el {string}")]
async fn too_many_attempts_until(world: &mut IdentityWorld, retry_at: String) {
    assert_eq!(
        world.login,
        Some(Err(LogInError::TooManyAttempts {
            retry_at: instant(&retry_at)
        }))
    );
}

#[then(
    expr = "el inicio de sesión se rechaza porque hay demasiados intentos durante {int} minutos"
)]
async fn too_many_attempts_for(world: &mut IdentityWorld, minutes: i64) {
    let Some(Err(LogInError::TooManyAttempts { retry_at })) = world.login else {
        panic!("not rejected for too many attempts: {:?}", world.login);
    };
    let login_at = world.login_at.expect("someone tried to log in");
    let waited = retry_at.as_unix_millis() - login_at.as_unix_millis();
    assert_eq!(waited, minutes * 60 * 1000, "it waits until {retry_at}");
}

#[then("durante ese intento no se comprobó ninguna contraseña")]
async fn no_password_was_checked(world: &mut IdentityWorld) {
    assert_eq!(world.password_checks, Some(0));
}

#[given(expr = "que pasan {int} segundos")]
async fn seconds_pass(world: &mut IdentityWorld, seconds: u64) {
    pass(world, Duration::from_secs(seconds));
}

#[given(expr = "que pasan {int} minutos")]
async fn minutes_pass(world: &mut IdentityWorld, minutes: u64) {
    pass(world, Duration::from_secs(minutes * 60));
}

#[when(expr = "{string} falla {int} veces a la vez al iniciar sesión")]
async fn fails_at_once(world: &mut IdentityWorld, username: String, times: usize) {
    let checks_before = world.hasher.checks();
    let attempts = (0..times).map(|_| log_in_anonymously(world, &username, WRONG_PASSWORD));
    let results = futures::future::join_all(attempts).await;
    world.password_checks = Some(world.hasher.checks() - checks_before);
    world.attempt_results = results
        .into_iter()
        .map(|result| result.map(|logged_in| logged_in.expires_at))
        .collect();
}

#[then(
    expr = "{int} de esos intentos se rechazan porque el usuario o la contraseña no son correctos"
)]
async fn some_attempts_have_wrong_credentials(world: &mut IdentityWorld, expected: usize) {
    let rejected = world
        .attempt_results
        .iter()
        .filter(|result| matches!(result, Err(LogInError::InvalidCredentials { .. })))
        .count();
    assert_eq!(rejected, expected, "results: {:?}", world.attempt_results);
}

#[then(expr = "{int} de esos intentos se rechazan porque hay demasiados intentos")]
async fn some_attempts_are_too_many(world: &mut IdentityWorld, expected: usize) {
    let rejected = world
        .attempt_results
        .iter()
        .filter(|result| matches!(result, Err(LogInError::TooManyAttempts { .. })))
        .count();
    assert_eq!(rejected, expected, "results: {:?}", world.attempt_results);
}

#[then(expr = "en total se comprobaron {int} contraseñas")]
async fn passwords_were_checked(world: &mut IdentityWorld, expected: usize) {
    assert_eq!(world.password_checks, Some(expected));
}

#[when(
    expr = "{string} inicia sesión con la contraseña buena a la vez que alguien falla con su nombre"
)]
async fn logs_in_while_someone_fails(world: &mut IdentityWorld, username: String) {
    let (good, bad) = futures::join!(
        log_in_anonymously(world, &username, PASSWORD),
        log_in_anonymously(world, &username, WRONG_PASSWORD),
    );
    assert!(
        matches!(bad, Err(LogInError::InvalidCredentials { .. })),
        "the failed attempt: {:?}",
        bad.map(|logged_in| logged_in.expires_at)
    );
    world.login = Some(good.map(|logged_in| logged_in.expires_at));
}

#[then(expr = "{string} recibe una sesión")]
async fn gets_a_session(world: &mut IdentityWorld, _username: String) {
    assert!(matches!(world.login, Some(Ok(_))), "{:?}", world.login);
}

#[then(expr = "{string} puede volver a iniciar sesión sin esperar")]
async fn can_log_in_again(world: &mut IdentityWorld, username: String) {
    let result = log_in(world, &username, "portátil", PASSWORD).await;
    assert!(result.is_ok(), "{:?}", result.err());
}

#[when("el sistema olvida los intentos antiguos")]
async fn forgets_idle_attempts(world: &mut IdentityWorld) {
    ForgetIdleLoginAttempts::new(&world.login_attempts, &world.clock, world.throttle_policy)
        .execute()
        .await
        .unwrap();
}

#[then("no queda guardado ningún intento de inicio de sesión")]
async fn no_attempt_is_stored(world: &mut IdentityWorld) {
    assert_eq!(world.login_attempts.stored_count(), 0);
}

// ---------------------------------------------------------------------------
// Known devices (E1-11)
// ---------------------------------------------------------------------------

/// The stored device whose mark `device` keeps, if it keeps one.
async fn known_device_of(world: &IdentityWorld, device: &str) -> Option<KnownDevice> {
    let mark = world.device_marks.get(device)?;
    world
        .known_devices
        .find_by_token_hash(&world.tokens.hash(mark))
        .await
        .unwrap()
}

/// Whether `device` keeps a mark that counts for `username` now.
async fn is_known_device(world: &IdentityWorld, device: &str, username: &str) -> bool {
    let account_id = account_named(world, username).await.id();
    known_device_of(world, device).await.is_some_and(|known| {
        known.account_id() == account_id && known.is_valid_at(world.clock.now())
    })
}

#[then(expr = "el {string} queda como dispositivo conocido de {string}")]
async fn device_is_known(world: &mut IdentityWorld, device: String, username: String) {
    assert!(
        world.device_marks.contains_key(&device),
        "{device:?} got no mark"
    );
    assert!(is_known_device(world, &device, &username).await);
}

#[then(expr = "el {string} no es un dispositivo conocido de {string}")]
#[then(expr = "el {string} ya no es un dispositivo conocido de {string}")]
async fn device_is_not_known(world: &mut IdentityWorld, device: String, username: String) {
    assert!(!is_known_device(world, &device, &username).await);
}

#[then(expr = "la marca del {string} no se guarda en texto plano")]
async fn stored_device_hides_mark(world: &mut IdentityWorld, device: String) {
    let mark = world.device_marks.get(&device).expect("a mark").clone();
    let stored = known_device_of(world, &device)
        .await
        .expect("a stored device");
    assert!(!stored.token_hash().as_str().contains(&mark));
}

#[given(
    expr = "que alguien falló {int} veces seguidas al iniciar sesión como {string} desde un dispositivo desconocido"
)]
async fn someone_failed_from_an_unknown_device(
    world: &mut IdentityWorld,
    times: usize,
    username: String,
) {
    fail_in_a_row(world, &username, times).await;
    assert!(
        world
            .attempt_results
            .iter()
            .all(|result| matches!(result, Err(LogInError::InvalidCredentials { .. }))),
        "{:?}",
        world.attempt_results
    );
}

#[when(expr = "{string} falla {int} veces seguidas al iniciar sesión desde {string}")]
async fn fails_in_a_row_from(
    world: &mut IdentityWorld,
    username: String,
    times: usize,
    device: String,
) {
    let mut results = Vec::with_capacity(times);
    for _ in 0..times {
        let result = log_in(world, &username, &device, WRONG_PASSWORD).await;
        results.push(result.map(|logged_in| logged_in.expires_at));
    }
    world.attempt_results = results;
}

#[when(expr = "{string} falla {int} veces a la vez al iniciar sesión desde {string}")]
async fn fails_at_once_from(
    world: &mut IdentityWorld,
    username: String,
    times: usize,
    device: String,
) {
    let attempts = (0..times).map(|_| log_in(world, &username, &device, WRONG_PASSWORD));
    let results = futures::future::join_all(attempts).await;
    world.attempt_results = results
        .into_iter()
        .map(|result| result.map(|logged_in| logged_in.expires_at))
        .collect();
}

#[when(
    expr = "{string} inicia sesión con la marca de dispositivo {string} y la contraseña {string}"
)]
async fn logs_in_with_mark(
    world: &mut IdentityWorld,
    username: String,
    mark: String,
    password: String,
) {
    world.login_at = Some(world.clock.now());
    let result = log_in_with_mark(world, &username, "navegador", Some(&mark), &password).await;
    world.login = Some(result.map(|logged_in| logged_in.expires_at));
}

#[then("el inicio de sesión se rechaza porque hay demasiados intentos")]
async fn too_many_attempts(world: &mut IdentityWorld) {
    assert!(
        matches!(world.login, Some(Err(LogInError::TooManyAttempts { .. }))),
        "{:?}",
        world.login
    );
}

#[then(expr = "{string} tiene {int} dispositivo(s) conocido(s)")]
async fn has_known_devices(world: &mut IdentityWorld, username: String, expected: usize) {
    let account_id = account_named(world, &username).await.id();
    let devices = world.known_devices.list_of(account_id).await.unwrap();
    assert_eq!(devices.len(), expected, "{devices:?}");
}

#[given(expr = "que {string} inició sesión desde {int} dispositivos distintos, uno cada día")]
async fn logged_in_from_many_devices(world: &mut IdentityWorld, username: String, count: usize) {
    for number in 1..=count {
        let device = format!("dispositivo-{number}");
        let logged_in = log_in(world, &username, &device, PASSWORD).await.unwrap();
        remember_login(world, device, &logged_in);
        pass(world, DAY);
    }
}

// ---------------------------------------------------------------------------
// One's own organizations (E13-3)
// ---------------------------------------------------------------------------

#[when(expr = "{string} consulta sus organizaciones")]
async fn lists_my_organizations(world: &mut IdentityWorld, username: String) {
    let actor = account_named(world, &username).await.id();
    let organizations = organizations(world);
    let listed = ListMyOrganizations::new(&organizations)
        .execute(actor)
        .await
        .unwrap();
    world.my_organizations = Some(listed);
}

fn my_organizations(world: &IdentityWorld) -> &[OrganizationSummary] {
    world
        .my_organizations
        .as_deref()
        .expect("the organizations were listed")
}

#[then("ve estas organizaciones:")]
async fn sees_organizations(world: &mut IdentityWorld, step: &cucumber::gherkin::Step) {
    let table = step.table.as_ref().expect("a table of organizations");
    let expected: Vec<Vec<String>> = table.rows.iter().skip(1).cloned().collect();
    let seen: Vec<Vec<String>> = my_organizations(world)
        .iter()
        .map(|organization| {
            vec![
                organization.name.clone(),
                role_text(organization.role).to_owned(),
                if organization.expelled {
                    "expulsado"
                } else {
                    "activa"
                }
                .to_owned(),
            ]
        })
        .collect();
    assert_eq!(seen, expected);
}

#[then(expr = "la respuesta no contiene el código del equipo {string}")]
async fn answer_hides_team_code(world: &mut IdentityWorld, team_code: String) {
    let listed = my_organizations(world);
    assert!(!listed.is_empty(), "nothing was listed");
    let answer = format!("{listed:?}");
    assert!(!answer.contains(&team_code), "{answer}");
}

// ---------------------------------------------------------------------------
// One's own account (E13-3)
// ---------------------------------------------------------------------------

async fn view_my_account(world: &mut IdentityWorld, actor: AccountId) {
    let seen = ViewMyAccount::new(&world.accounts)
        .execute(actor)
        .await
        .unwrap();
    world.my_account = Some(seen);
}

#[when(expr = "{string} consulta su cuenta")]
async fn views_my_account(world: &mut IdentityWorld, username: String) {
    let actor = account_named(world, &username).await.id();
    view_my_account(world, actor).await;
}

#[when("alguien sin cuenta consulta su cuenta")]
async fn nobody_views_my_account(world: &mut IdentityWorld) {
    let nobody = AccountId::new(Id::new_v7(world.clock.now()));
    view_my_account(world, nobody).await;
}

fn my_account(world: &IdentityWorld) -> Option<&ceiba_identity::application::MyAccount> {
    world
        .my_account
        .as_ref()
        .expect("the account was queried")
        .as_ref()
}

#[then(expr = "ve que su nombre de usuario es {string} y su correo {string}")]
async fn sees_username_and_email(world: &mut IdentityWorld, username: String, email: String) {
    let expected_id = account_named(world, &username).await.id();
    let seen = my_account(world).expect("an account was seen");
    assert_eq!(seen.account_id, expected_id);
    assert_eq!(seen.username, username);
    assert_eq!(seen.email.as_deref(), Some(email.as_str()));
}

#[then("la respuesta no contiene la contraseña ni su hash")]
async fn answer_hides_password(world: &mut IdentityWorld) {
    let seen = my_account(world).expect("an account was seen");
    let stored = account_named(world, &seen.username).await;
    let answer = format!("{seen:?}");
    assert!(!answer.contains(PASSWORD), "{answer}");
    assert!(
        !answer.contains(
            stored
                .password_hash()
                .expect("the account has a password")
                .as_str()
        ),
        "{answer}"
    );
}

#[then("no ve ninguna cuenta")]
async fn sees_no_account(world: &mut IdentityWorld) {
    assert!(my_account(world).is_none());
}

// ---------- whether the server already has an organization (E1-1, D36) ----------

#[when(expr = "se pregunta si el servidor ya tiene organización")]
async fn ask_server_status(world: &mut IdentityWorld) {
    let status = ceiba_identity::application::ViewServerStatus::new(&organizations(world))
        .execute()
        .await
        .unwrap();
    world.server_status = Some(status);
}

#[then(regex = r"^la respuesta es que (todavía no|ya la tiene)$")]
fn server_status_is(world: &mut IdentityWorld, answer: String) {
    let status = world.server_status.expect("nobody asked about the server");
    assert_eq!(status.founded, answer == "ya la tiene");
}

// --- Local mode (E13-1, D63) ---

async fn open_local_workspace(
    world: &mut IdentityWorld,
    username: &str,
    organization_name: &str,
) -> Result<(), Rejection> {
    let organizations = organizations(world);
    let result = OpenLocalWorkspace::new(
        &organizations,
        &world.events,
        &world.clock,
        &world.ids,
        &world.team_codes,
    )
    .execute(OpenLocalWorkspaceCommand {
        username: username.to_owned(),
        organization_name: organization_name.to_owned(),
    })
    .await;
    if let Ok(opened) = &result {
        world.organization = Some(opened.organization_id);
    }
    result.map(|_| ()).map_err(Rejection::from)
}

#[given("un espacio de trabajo local nuevo, sin cuentas")]
async fn fresh_local_workspace(world: &mut IdentityWorld) {
    fresh_server(world).await;
}

#[given(expr = "que la persona ya abrió el espacio de trabajo local como {string}")]
async fn local_workspace_already_open(world: &mut IdentityWorld, username: String) {
    open_local_workspace(world, &username, "Mi trabajo")
        .await
        .unwrap();
}

#[when(
    expr = "la persona abre el espacio de trabajo local como {string} con la organización {string}"
)]
async fn opens_local_workspace(world: &mut IdentityWorld, username: String, name: String) {
    world.registration = Some(open_local_workspace(world, &username, &name).await);
}

#[then(expr = "la cuenta {string} es local, sin email ni contraseña")]
async fn account_is_local(world: &mut IdentityWorld, username: String) {
    let account = account_named(world, &username).await;
    assert!(account.is_local());
    assert_eq!(account.email(), None);
    assert_eq!(account.password_hash(), None);
}

#[then("la apertura se rechaza porque el espacio de trabajo ya está abierto")]
async fn local_workspace_is_already_open(world: &mut IdentityWorld) {
    assert_eq!(world.registration, Some(Err(Rejection::AlreadyOpen)));
}

// ---------------------------------------------------------------------------
// Appointing and removing admins (E18-4)
// ---------------------------------------------------------------------------

async fn change_role(
    world: &IdentityWorld,
    actor: &str,
    username: &str,
    role: OrganizationRole,
) -> Result<(), ChangeOrganizationRoleError> {
    change_role_with(world, &organizations(world), actor, username, role).await
}

async fn change_role_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    actor: &str,
    username: &str,
    role: OrganizationRole,
) -> Result<(), ChangeOrganizationRoleError> {
    let actor = account_named(world, actor).await.id();
    ChangeOrganizationRole::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world), username, role)
    .await
}

#[given(expr = "que {string} nombró admin a {string}")]
#[when(expr = "{string} nombra admin a {string}")]
async fn appoints_admin(world: &mut IdentityWorld, actor: String, username: String) {
    change_role(world, &actor, &username, OrganizationRole::Admin)
        .await
        .unwrap();
}

#[given(expr = "que {string} quitó como admin a {string}")]
#[when(expr = "{string} quita como admin a {string}")]
async fn removes_admin(world: &mut IdentityWorld, actor: String, username: String) {
    change_role(world, &actor, &username, OrganizationRole::Member)
        .await
        .unwrap();
}

#[when(expr = "{string} intenta nombrar admin a {string}")]
async fn tries_to_appoint(world: &mut IdentityWorld, actor: String, username: String) {
    world.role_change = Some(change_role(world, &actor, &username, OrganizationRole::Admin).await);
}

#[when(expr = "{string} intenta quitar como admin a {string}")]
async fn tries_to_remove_admin(world: &mut IdentityWorld, actor: String, username: String) {
    world.role_change = Some(change_role(world, &actor, &username, OrganizationRole::Member).await);
}

#[when(expr = "{string} intenta hacer owner a {string}")]
async fn tries_to_make_owner(world: &mut IdentityWorld, actor: String, username: String) {
    world.role_change = Some(change_role(world, &actor, &username, OrganizationRole::Owner).await);
}

#[then(expr = "el cambio de rol se rechaza porque {}")]
async fn role_change_is_refused(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "no tiene permiso" => ChangeOrganizationRoleError::NotAllowed,
        "la cuenta no existe" => ChangeOrganizationRoleError::AccountNotFound,
        "es el owner" => ChangeOrganizationRoleError::TargetIsOwner,
        "el owner solo cambia al transferir la propiedad" => {
            ChangeOrganizationRoleError::OwnerByTransfer
        }
        "está expulsado" => ChangeOrganizationRoleError::MemberExpelled,
        "ya tiene ese rol" => ChangeOrganizationRoleError::SameRole,
        "la cuenta está desactivada" => ChangeOrganizationRoleError::AccountDeactivated,
        "la cuenta del owner está desactivada" => ChangeOrganizationRoleError::OwnerDeactivated,
        "algo cambió mientras tanto" => ChangeOrganizationRoleError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.role_change, Some(Err(expected)));
}

#[then(expr = "el cambio de rol de {string} a {word} lo hizo {string}")]
async fn role_change_was_made_by(
    world: &mut IdentityWorld,
    username: String,
    role: String,
    actor: String,
) {
    let account = account_named(world, &username).await.id();
    let actor = account_named(world, &actor).await.id();
    let made = world.events.published().iter().any(|event| {
        matches!(
            event,
            IdentityEvent::OrganizationRoleChanged { account_id, role: new, changed_by, .. }
                if *account_id == account && *new == role_named(&role) && *changed_by == actor
        )
    });
    assert!(made, "{:?}", world.events.published());
}

#[then(expr = "{string} puede consultar el código del equipo")]
async fn can_view_team_code(world: &mut IdentityWorld, username: String) {
    assert!(allowed_to(world, &username, OrganizationAction::ViewTeamCode).await);
}

#[when(expr = "{string} y {string} se quitan como admin a la vez el uno al otro")]
async fn remove_each_other_at_once(world: &mut IdentityWorld, first: String, second: String) {
    // Both authorize and read the other before either saves.
    let (first, second) = futures::join!(
        change_role(world, &first, &second, OrganizationRole::Member),
        change_role(world, &second, &first, OrganizationRole::Member),
    );
    world.simultaneous_role_changes = vec![first, second];
}

#[then("solo uno de los dos cambios de rol se acepta")]
async fn only_one_role_change_is_accepted(world: &mut IdentityWorld) {
    let accepted = world
        .simultaneous_role_changes
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(
        accepted, 1,
        "results: {:?}",
        world.simultaneous_role_changes
    );
}

#[then("el otro cambio de rol se rechaza porque algo cambió mientras tanto")]
async fn the_other_role_change_is_stale(world: &mut IdentityWorld) {
    let rejected: Vec<_> = world
        .simultaneous_role_changes
        .iter()
        .filter(|result| result.is_err())
        .collect();
    assert_eq!(rejected, [&Err(ChangeOrganizationRoleError::Changed)]);
}

#[then(expr = "solo uno de {string} y {string} es admin de la organización")]
async fn only_one_of_them_is_admin(world: &mut IdentityWorld, first: String, second: String) {
    let first = allowed_to(world, &first, OrganizationAction::ManageAdmins).await;
    let second = allowed_to(world, &second, OrganizationAction::ManageAdmins).await;
    assert!(first != second, "admins: {first} and {second}");
}

#[when(
    regex = r#"^"([^"]*)" quita como admin a "([^"]*)" justo después de que "([^"]*)" empiece a (expulsar a|generar un código para restablecer la contraseña de|quitar como admin a) "([^"]*)"$"#
)]
async fn removed_right_after_authorization(
    world: &mut IdentityWorld,
    removed_by: String,
    removed: String,
    actor: String,
    action: String,
    target: String,
) {
    assert_eq!(removed, actor, "the scenario removes the one who acts");
    let meanwhile = Meanwhile::RemovedAsAdminBy(removed_by);
    act_meanwhile(world, &actor, &action, &target, meanwhile).await;
}

#[when(
    expr = "{string} quita como admin a {string} justo después de que {string} empiece a regenerar el código del equipo"
)]
async fn removed_while_regenerating(
    world: &mut IdentityWorld,
    removed_by: String,
    removed: String,
    actor: String,
) {
    assert_eq!(removed, actor, "the scenario removes the one who acts");
    let meanwhile = Meanwhile::RemovedAsAdminBy(removed_by);
    act_meanwhile(
        world,
        &actor,
        "regenerar el código del equipo",
        "",
        meanwhile,
    )
    .await;
}

#[when(
    expr = "{string} expulsa a {string} justo después de que {string} lea a {string} para nombrarlo admin"
)]
async fn expelled_while_being_appointed(
    world: &mut IdentityWorld,
    expelled_by: String,
    expelled: String,
    actor: String,
    target: String,
) {
    assert_eq!(expelled, target, "the scenario expels the one appointed");
    let result = {
        let world = &*world;
        // Watching the target: the expulsion happens right after it is read.
        let organizations =
            InterruptedOrganizations::new(world, &target, Meanwhile::ExpelledBy(expelled_by)).await;
        change_role_with(
            world,
            &organizations,
            &actor,
            &target,
            OrganizationRole::Admin,
        )
        .await
    };
    world.role_change = Some(result);
}
