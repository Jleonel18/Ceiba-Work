//! Steps of founding one more organization (E18-1).

use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::application::{
    AnotherOrganization, DEFAULT_MAX_OWNED_ORGANIZATIONS, FoundAnotherOrganization,
    FoundAnotherOrganizationError,
};
use ceiba_identity::domain::{OrganizationNameViolation, OrganizationRole};
use cucumber::{given, then, when};

use crate::IdentityWorld;
use crate::joining::{join, mine};
use crate::steps::{InterruptedOrganizations, Meanwhile, account_named, organizations};

async fn found_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    username: &str,
    name: &str,
) -> Result<AnotherOrganization, FoundAnotherOrganizationError> {
    let actor = account_named(world, username).await.id();
    FoundAnotherOrganization::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
        &world.team_codes,
        world.max_owned.unwrap_or(DEFAULT_MAX_OWNED_ORGANIZATIONS),
    )
    .execute(actor, name)
    .await
}

async fn found(
    world: &IdentityWorld,
    username: &str,
    name: &str,
) -> Result<(), FoundAnotherOrganizationError> {
    found_with(world, &organizations(world), username, name)
        .await
        .map(|_| ())
}

#[given(expr = "que el servidor permite {int} organización/organizaciones por persona")]
async fn server_allows(world: &mut IdentityWorld, max_owned: u32) {
    world.max_owned = Some(max_owned);
}

#[given(expr = "que {string} creó la organización {string}")]
#[when(expr = "{string} crea la organización {string}")]
async fn founds(world: &mut IdentityWorld, username: String, name: String) {
    let founded = found_with(world, &organizations(world), &username, &name)
        .await
        .unwrap();
    assert_eq!(founded.name, name);
    let stored = organizations(world).find_by_id(founded.id).await.unwrap();
    assert_eq!(stored.unwrap().name().as_str(), name);
}

#[when(expr = "{string} intenta crear la organización {string}")]
async fn tries_to_found(world: &mut IdentityWorld, username: String, name: String) {
    world.founding = Some(found(world, &username, &name).await);
}

#[when(expr = "{string} intenta crear una organización con el nombre vacío")]
async fn tries_to_found_unnamed(world: &mut IdentityWorld, username: String) {
    world.founding = Some(found(world, &username, "  ").await);
}

#[when(expr = "{string} intenta crear una organización con el nombre de {int} caracteres")]
async fn tries_to_found_with_a_long_name(
    world: &mut IdentityWorld,
    username: String,
    length: usize,
) {
    world.founding = Some(found(world, &username, &"a".repeat(length)).await);
}

#[when(expr = "{string} crea dos organizaciones a la vez")]
async fn founds_two_at_once(world: &mut IdentityWorld, username: String) {
    let (first, second) = futures::join!(
        found(world, &username, "Una"),
        found(world, &username, "Dos")
    );
    world.simultaneous_foundings = vec![first, second];
}

#[when(expr = "{string} se desactiva justo antes de guardar su organización {string}")]
async fn deactivated_while_founding(world: &mut IdentityWorld, username: String, name: String) {
    let result = {
        let world = &*world;
        let organizations =
            InterruptedOrganizations::new(world, &username, Meanwhile::Deactivated).await;
        found_with(world, &organizations, &username, &name).await
    };
    world.founding = Some(result.map(|_| ()));
}

#[when(expr = "{string} se une a {string} con el código {string}")]
async fn joins_the_new_one(
    world: &mut IdentityWorld,
    username: String,
    _name: String,
    code: String,
) {
    join(world, &username, &code).await.unwrap();
}

#[then(expr = "{string} no pertenece a {string}")]
async fn is_not_in(world: &mut IdentityWorld, username: String, name: String) {
    let mine = mine(world, &username).await;
    assert!(mine.iter().all(|(other, _, _)| *other != name), "{mine:?}");
}

#[then(expr = "{string} pertenece a {int} organizaciones llamadas {string}")]
async fn is_in_several(world: &mut IdentityWorld, username: String, count: usize, name: String) {
    let mine = mine(world, &username).await;
    let named = mine.iter().filter(|(other, _, _)| *other == name);
    assert_eq!(named.count(), count);
    let owned = mine
        .iter()
        .filter(|(_, role, _)| *role == OrganizationRole::Owner);
    assert_eq!(owned.count(), 1);
}

#[then(expr = "no se crea porque {}")]
async fn is_not_founded(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "falta el nombre" => {
            FoundAnotherOrganizationError::OrganizationName(OrganizationNameViolation::Missing)
        }
        "el nombre es muy largo" => {
            FoundAnotherOrganizationError::OrganizationName(OrganizationNameViolation::TooLong)
        }
        "no tiene permiso" => FoundAnotherOrganizationError::NotAllowed,
        "ya tiene el máximo" => FoundAnotherOrganizationError::TooMany,
        "algo cambió mientras tanto" => FoundAnotherOrganizationError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.founding, Some(Err(expected)));
}

#[then("solo se crea una de las dos")]
async fn only_one_is_founded(world: &mut IdentityWorld) {
    let founded = world.simultaneous_foundings.iter().filter(|r| r.is_ok());
    assert_eq!(founded.count(), 1);
}

#[then("la otra no se crea porque ya tiene el máximo")]
async fn the_other_does_not_fit(world: &mut IdentityWorld) {
    let refused = &Err(FoundAnotherOrganizationError::TooMany);
    assert!(world.simultaneous_foundings.contains(refused));
}
