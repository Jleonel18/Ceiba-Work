//! Steps of leaving an organization on one's own and coming back with its
//! team code (E18-9, D109).

use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::application::{LeaveOrganization, LeaveOrganizationError};
use ceiba_identity::domain::OrganizationMember;
use cucumber::{given, then, when};

use crate::IdentityWorld;
use crate::joining::{join, join_meanwhile};
use crate::ownership::accept_ownership;
use crate::steps::{
    InterruptedOrganizations, Meanwhile, account_named, expel_with, issued_code, organization,
    organizations, use_code_with,
};

async fn leave_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    username: &str,
) -> Result<(), LeaveOrganizationError> {
    let actor = account_named(world, username).await.id();
    LeaveOrganization::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world))
    .await
}

pub(crate) async fn leave(
    world: &IdentityWorld,
    username: &str,
) -> Result<(), LeaveOrganizationError> {
    leave_with(world, &organizations(world), username).await
}

/// Leaves while something else happens to the person, right after they are
/// authorized.
async fn leave_meanwhile(world: &mut IdentityWorld, username: &str, meanwhile: Meanwhile) {
    let result = {
        let world = &*world;
        let organizations = InterruptedOrganizations::new(world, username, meanwhile).await;
        leave_with(world, &organizations, username).await
    };
    world.leaving = Some(result);
}

async fn stored_member(world: &IdentityWorld, username: &str) -> OrganizationMember {
    let account = account_named(world, username).await.id();
    let found = organizations(world)
        .find_member(organization(world), account)
        .await;
    found.unwrap().expect("the membership is kept")
}

#[given(expr = "que {string} salió de la organización")]
#[when(expr = "{string} sale de la organización")]
async fn leaves(world: &mut IdentityWorld, username: String) {
    leave(world, &username).await.unwrap();
}

#[when(expr = "{string} intenta salir de la organización")]
async fn tries_to_leave(world: &mut IdentityWorld, username: String) {
    world.leaving = Some(leave(world, &username).await);
}

#[when(expr = "{string} sale de la organización dos veces a la vez")]
async fn leaves_twice_at_once(world: &mut IdentityWorld, username: String) {
    let (first, second) = futures::join!(leave(world, &username), leave(world, &username));
    world.simultaneous_leavings = vec![first, second];
}

#[then("solo una de las dos salidas se acepta")]
async fn only_one_leaves(world: &mut IdentityWorld) {
    let results = &world.simultaneous_leavings;
    let accepted = results.iter().filter(|result| result.is_ok()).count();
    assert_eq!(accepted, 1, "results: {results:?}");
    assert!(results.contains(&Err(LeaveOrganizationError::Changed)));
}

#[when(expr = "{string} expulsa a {string} mientras sale de la organización")]
async fn expelled_while_leaving(world: &mut IdentityWorld, by: String, username: String) {
    leave_meanwhile(world, &username, Meanwhile::ExpelledBy(by)).await;
}

#[when(expr = "{string} sale de la organización mientras {string} lo expulsa")]
async fn leaves_while_expelled(world: &mut IdentityWorld, username: String, by: String) {
    let result = {
        let world = &*world;
        let organizations =
            InterruptedOrganizations::new(world, &username, Meanwhile::Leaves).await;
        expel_with(world, &organizations, &by, &username).await
    };
    world.expulsion = Some(result);
}

#[given(expr = "que {string} aceptó la propiedad que le ofrecieron")]
async fn accepted_ownership(world: &mut IdentityWorld, username: String) {
    accept_ownership(world, &username).await;
}

#[when(expr = "{string} acepta la propiedad mientras sale de la organización")]
async fn accepts_while_leaving(world: &mut IdentityWorld, username: String) {
    leave_meanwhile(world, &username, Meanwhile::AcceptsOwnership).await;
}

#[when(
    expr = "{string} sale justo después de que se compruebe su código para elegir la contraseña {string}"
)]
async fn leaves_while_using_code(world: &mut IdentityWorld, username: String, new: String) {
    let result = {
        let world = &*world;
        let organizations =
            InterruptedOrganizations::new(world, &username, Meanwhile::Leaves).await;
        use_code_with(world, &organizations, &issued_code(world), &new).await
    };
    world.code_use = Some(result);
}

#[given(expr = "que {string} volvió con el código {string}")]
#[when(expr = "{string} vuelve con el código {string}")]
async fn comes_back(world: &mut IdentityWorld, username: String, code: String) {
    join(world, &username, &code).await.unwrap();
}

#[when(expr = "{string} intenta volver con el código {string}")]
async fn tries_to_come_back(world: &mut IdentityWorld, username: String, code: String) {
    world.joining = Some(join(world, &username, &code).await);
}

#[when(expr = "{string} le impide volver a {string} mientras usa el código {string}")]
async fn kept_out_while_coming_back(
    world: &mut IdentityWorld,
    by: String,
    username: String,
    code: String,
) {
    let meanwhile = Meanwhile::ExpelledBy(by);
    world.joining = Some(join_meanwhile(world, &username, &code, meanwhile).await);
}

#[then(expr = "{string} ya no está en la organización")]
async fn is_gone(world: &mut IdentityWorld, username: String) {
    assert!(stored_member(world, &username).await.has_left());
}

#[then(expr = "{string} vuelve a estar en la organización")]
async fn is_back(world: &mut IdentityWorld, username: String) {
    assert!(stored_member(world, &username).await.is_present());
}

#[then(expr = "la salida se rechaza porque {}")]
async fn leaving_is_refused(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "no tiene permiso" => LeaveOrganizationError::NotAllowed,
        "es el owner" => LeaveOrganizationError::IsOwner,
        "algo cambió mientras tanto" => LeaveOrganizationError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.leaving, Some(Err(expected)));
}
