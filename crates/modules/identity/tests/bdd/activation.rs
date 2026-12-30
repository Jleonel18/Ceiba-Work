//! Steps of deactivating and reactivating one's own account (E1-10).

use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::application::{
    Authenticated, DeactivateAccount, DeactivateAccountCommand, DeactivateAccountError, LogInError,
    LoggedIn, ReactivateAccount, ReactivateAccountError,
};
use ceiba_identity::domain::OrganizationRole;
use cucumber::{given, then, when};

use crate::IdentityWorld;
use crate::ownership::try_to_accept_ownership;
use crate::steps::{
    PASSWORD, account_named, authenticated_from, device_session, log_in_command, log_in_use_case,
    organization, organizations, remember_login,
};

const WRONG_PASSWORD: &str = "Clave-Equivocada";

async fn deactivate_as(
    world: &IdentityWorld,
    authenticated: Authenticated,
    device: &str,
    password: &str,
) -> Result<(), DeactivateAccountError> {
    DeactivateAccount::new(
        &world.accounts,
        &organizations(world),
        &world.sessions,
        &world.access_tokens,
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
        DeactivateAccountCommand {
            password: password.to_owned(),
            device_token: world.device_marks.get(device).cloned(),
        },
    )
    .await
}

async fn deactivate(
    world: &IdentityWorld,
    username: &str,
    device: &str,
    password: &str,
) -> Result<(), DeactivateAccountError> {
    let authenticated = authenticated_from(world, username, device).await;
    deactivate_as(world, authenticated, device, password).await
}

async fn reactivate(
    world: &IdentityWorld,
    username: &str,
    device: &str,
    mark: Option<&str>,
    password: &str,
) -> Result<LoggedIn, ReactivateAccountError> {
    ReactivateAccount::new(
        log_in_use_case(world),
        &world.accounts,
        &organizations(world),
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(log_in_command(username, device, mark, password))
    .await
}

// --- Deactivating ---

#[when(expr = "{string} desactiva su cuenta desde {string} con la contraseña {string}")]
async fn deactivates(world: &mut IdentityWorld, username: String, device: String, pass: String) {
    deactivate(world, &username, &device, &pass).await.unwrap();
}

#[given(expr = "que {string} desactivó su cuenta desde {string}")]
async fn has_deactivated(world: &mut IdentityWorld, username: String, device: String) {
    deactivate(world, &username, &device, PASSWORD)
        .await
        .unwrap();
}

#[when(expr = "{string} intenta desactivar su cuenta desde {string} con la contraseña {string}")]
async fn tries_to_deactivate(
    world: &mut IdentityWorld,
    username: String,
    device: String,
    password: String,
) {
    world.deactivation = Some(deactivate(world, &username, &device, &password).await);
}

#[given(
    expr = "que {string} falló {int} veces seguidas la contraseña al desactivar su cuenta desde {string}"
)]
async fn failed_to_deactivate(
    world: &mut IdentityWorld,
    username: String,
    times: usize,
    device: String,
) {
    for _ in 0..times {
        let result = deactivate(world, &username, &device, WRONG_PASSWORD).await;
        assert_eq!(result, Err(DeactivateAccountError::WrongPassword));
    }
}

#[when(expr = "{string} intenta desactivar su cuenta con la sesión cerrada del {string}")]
async fn tries_with_a_closed_session(world: &mut IdentityWorld, username: String, device: String) {
    let authenticated = Authenticated {
        account_id: account_named(world, &username).await.id(),
        session_id: device_session(world, &device).1,
    };
    world.deactivation = Some(deactivate_as(world, authenticated, &device, PASSWORD).await);
}

#[when(expr = "{string} acepta la propiedad y desactiva su cuenta desde {string} a la vez")]
async fn accepts_and_deactivates_at_once(
    world: &mut IdentityWorld,
    username: String,
    device: String,
) {
    let (accepted, deactivated) = futures::join!(
        try_to_accept_ownership(world, &username),
        deactivate(world, &username, &device, PASSWORD),
    );
    world.saved_at_once = vec![accepted, deactivated.is_ok()];
}

#[then("solo se guarda una de las dos cosas")]
async fn only_one_is_saved(world: &mut IdentityWorld) {
    let saved = world.saved_at_once.iter().filter(|saved| **saved).count();
    assert_eq!(saved, 1, "{:?}", world.saved_at_once);
}

#[then("la organización tiene un owner con la cuenta activa")]
async fn owner_is_active(world: &mut IdentityWorld) {
    use ceiba_identity::application::ports::AccountRepository;
    let members = organizations(world)
        .list_members(organization(world))
        .await
        .unwrap();
    let owners: Vec<_> = members
        .iter()
        .filter(|member| member.role() == OrganizationRole::Owner)
        .collect();
    let [owner] = owners[..] else {
        panic!("{owners:?}");
    };
    let account = world.accounts.find_by_id(owner.account_id()).await.unwrap();
    assert!(account.unwrap().is_active());
}

#[then(expr = "la desactivación se rechaza porque es owner de {string}")]
async fn refused_as_owner(world: &mut IdentityWorld, organization: String) {
    assert_eq!(
        world.deactivation,
        Some(Err(DeactivateAccountError::IsOwner(vec![organization])))
    );
}

#[then("la desactivación se rechaza porque la contraseña no es correcta")]
async fn refused_by_password(world: &mut IdentityWorld) {
    assert_eq!(
        world.deactivation,
        Some(Err(DeactivateAccountError::WrongPassword))
    );
}

#[then("la desactivación se rechaza porque hay demasiados intentos")]
async fn refused_by_attempts(world: &mut IdentityWorld) {
    assert!(
        matches!(
            world.deactivation,
            Some(Err(DeactivateAccountError::TooManyAttempts { .. }))
        ),
        "{:?}",
        world.deactivation
    );
}

#[then("la desactivación se rechaza porque la sesión ya no sirve")]
async fn refused_by_session(world: &mut IdentityWorld) {
    assert_eq!(
        world.deactivation,
        Some(Err(DeactivateAccountError::InvalidSession))
    );
}

#[then(expr = "la cuenta {string} queda desactivada")]
async fn is_deactivated(world: &mut IdentityWorld, username: String) {
    assert!(!account_named(world, &username).await.is_active());
}

#[then(expr = "la cuenta {string} sigue activa")]
async fn is_active(world: &mut IdentityWorld, username: String) {
    assert!(account_named(world, &username).await.is_active());
}

// --- Reactivating ---

#[then("el inicio de sesión se rechaza porque la cuenta está desactivada")]
async fn login_offers_to_reactivate(world: &mut IdentityWorld) {
    assert_eq!(world.login, Some(Err(LogInError::AccountDeactivated)));
}

#[when(expr = "{string} reactiva su cuenta desde {string} con la contraseña {string}")]
async fn reactivates(world: &mut IdentityWorld, username: String, device: String, pass: String) {
    tries_to_reactivate(world, username, device, pass).await;
    assert_eq!(world.reactivation, Some(Ok(())));
}

#[when(expr = "{string} intenta reactivar su cuenta desde {string} con la contraseña {string}")]
async fn tries_to_reactivate(
    world: &mut IdentityWorld,
    username: String,
    device: String,
    password: String,
) {
    let mark = world.device_marks.get(&device).cloned();
    let result = reactivate(world, &username, &device, mark.as_deref(), &password).await;
    world.reactivation = Some(match result {
        Ok(logged_in) => {
            remember_login(world, device, &logged_in);
            Ok(())
        }
        Err(error) => Err(error),
    });
}

#[given(expr = "que {string} falló {int} veces seguidas la contraseña al reactivar su cuenta")]
async fn failed_to_reactivate(world: &mut IdentityWorld, username: String, times: usize) {
    for _ in 0..times {
        let result = reactivate(world, &username, "móvil", None, WRONG_PASSWORD).await;
        assert!(matches!(
            result.err(),
            Some(ReactivateAccountError::LogIn(
                LogInError::InvalidCredentials { .. }
            ))
        ));
    }
}

#[then("la reactivación se rechaza porque el usuario o la contraseña no son correctos")]
async fn reactivation_has_wrong_credentials(world: &mut IdentityWorld) {
    assert!(
        matches!(
            world.reactivation,
            Some(Err(ReactivateAccountError::LogIn(
                LogInError::InvalidCredentials { .. }
            )))
        ),
        "{:?}",
        world.reactivation
    );
}

#[then("la reactivación se rechaza porque hay demasiados intentos")]
async fn reactivation_has_too_many_attempts(world: &mut IdentityWorld) {
    assert!(
        matches!(
            world.reactivation,
            Some(Err(ReactivateAccountError::LogIn(
                LogInError::TooManyAttempts { .. }
            )))
        ),
        "{:?}",
        world.reactivation
    );
}
