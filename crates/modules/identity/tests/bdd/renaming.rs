//! Steps of changing the name of the organization (E18-8, D108).

use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::application::{RenameOrganization, RenameOrganizationError};
use ceiba_identity::domain::{IdentityEvent, OrganizationNameViolation};
use cucumber::{then, when};

use crate::IdentityWorld;
use crate::steps::{
    InterruptedOrganizations, Meanwhile, account_named, organization, organizations,
    regenerate_team_code,
};

async fn rename_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    username: &str,
    seen: &str,
    name: &str,
) -> Result<String, RenameOrganizationError> {
    let actor = account_named(world, username).await.id();
    RenameOrganization::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world), name, seen)
    .await
    .map(|renamed| renamed.name)
}

async fn rename(
    world: &IdentityWorld,
    username: &str,
    seen: &str,
    name: &str,
) -> Result<String, RenameOrganizationError> {
    rename_with(world, &organizations(world), username, seen, name).await
}

/// The name each person gives when several rename at once.
fn name_by(username: &str) -> String {
    format!("Taller de {username}")
}

async fn stored_name(world: &IdentityWorld) -> String {
    let stored = organizations(world).find_by_id(organization(world)).await;
    stored.unwrap().unwrap().name().as_str().to_owned()
}

#[when(expr = "{string} cambia el nombre de {string} a {string}")]
async fn renames(world: &mut IdentityWorld, username: String, seen: String, name: String) {
    world.renaming = Some(rename(world, &username, &seen, &name).await);
}

#[when(expr = "{string} cambia el nombre de {string} a uno de {int} caracteres")]
async fn renames_long(world: &mut IdentityWorld, username: String, seen: String, length: usize) {
    world.renaming = Some(rename(world, &username, &seen, &"a".repeat(length)).await);
}

#[when(
    regex = r#"^a "([^"]*)" (la expulsan|le quitan el rol|se le desactiva la cuenta) mientras cambia el nombre de "([^"]*)" a "([^"]*)"$"#
)]
async fn loses_authority(
    world: &mut IdentityWorld,
    username: String,
    what: String,
    seen: String,
    name: String,
) {
    let meanwhile = match what.as_str() {
        "la expulsan" => Meanwhile::ExpelledBy("ana".to_owned()),
        "le quitan el rol" => Meanwhile::RemovedAsAdminBy("ana".to_owned()),
        _ => Meanwhile::Deactivated,
    };
    let result = {
        let world = &*world;
        let organizations = InterruptedOrganizations::new(world, &username, meanwhile).await;
        rename_with(world, &organizations, &username, &seen, &name).await
    };
    world.renaming = Some(result);
}

/// Both read the organization before either saves; the first one saves first.
#[when(expr = "{string} y {string} cambian a la vez el nombre de {string}")]
async fn rename_at_once(world: &mut IdentityWorld, first: String, second: String, seen: String) {
    let (one, other) = (name_by(&first), name_by(&second));
    let (one, other) = futures::join!(
        rename(world, &first, &seen, &one),
        rename(world, &second, &seen, &other),
    );
    world.simultaneous_renamings = vec![one, other];
}

#[when(
    expr = "{string} regenera el código del equipo mientras {string} cambia el nombre de {string} a {string}"
)]
async fn regenerated_meanwhile(
    world: &mut IdentityWorld,
    regenerator: String,
    username: String,
    seen: String,
    name: String,
) {
    let (code, renamed) = futures::join!(
        regenerate_team_code(world, &regenerator),
        rename(world, &username, &seen, &name),
    );
    code.unwrap();
    world.renaming = Some(renamed);
}

#[then("el nombre se cambia")]
async fn is_renamed(world: &mut IdentityWorld) {
    assert_eq!(world.renaming, Some(Ok(stored_name(world).await)));
}

#[then(expr = "el nombre no se cambia porque {}")]
async fn is_not_renamed(world: &mut IdentityWorld, reason: String) {
    use OrganizationNameViolation::{Missing, TooLong};
    let expected = match reason.as_str() {
        "falta" => RenameOrganizationError::OrganizationName(Missing),
        "es muy largo" => RenameOrganizationError::OrganizationName(TooLong),
        "no tiene permiso" => RenameOrganizationError::NotAllowed,
        "cambió mientras tanto" => RenameOrganizationError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.renaming, Some(Err(expected)));
}

#[then(expr = "la organización se llama {string}")]
async fn is_named(world: &mut IdentityWorld, name: String) {
    assert_eq!(stored_name(world).await, name);
}

#[then(expr = "la organización se llama como la llamó {string}")]
async fn is_named_by(world: &mut IdentityWorld, username: String) {
    assert_eq!(stored_name(world).await, name_by(&username));
}

#[then("uno lo cambia y al otro se le dice que cambió mientras tanto")]
async fn one_of_two(world: &mut IdentityWorld) {
    let results = &world.simultaneous_renamings;
    assert_eq!(results.len(), 2);
    assert!(
        results.contains(&Ok(stored_name(world).await)),
        "{results:?}"
    );
    let refused = Err(RenameOrganizationError::Changed);
    assert!(results.contains(&refused), "{results:?}");
}

#[then(expr = "se anuncia que {string} cambió el nombre de {string} a {string}")]
async fn is_announced(world: &mut IdentityWorld, username: String, before: String, after: String) {
    let actor = account_named(world, &username).await.id();
    let announced = world.events.published().into_iter().any(|event| {
        matches!(event, IdentityEvent::OrganizationRenamed { previous_name, name, account_id, .. }
            if previous_name.as_str() == before && name.as_str() == after && account_id == actor)
    });
    assert!(announced);
}
