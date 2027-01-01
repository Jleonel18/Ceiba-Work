//! Steps of joining another organization with its code (E18-2).

use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::application::{
    JoinOrganization, JoinOrganizationError, JoinedOrganization, ListMyOrganizations,
    RegenerateTeamCode,
};
use ceiba_identity::domain::{
    Account, AccountId, Email, OrganizationRole, PasswordHash, TeamCode, Username,
};
use ceiba_kernel::Id;
use cucumber::{given, then, when};

use crate::IdentityWorld;
use crate::steps::{
    InterruptedOrganizations, Meanwhile, account_named, issued_code, organizations,
    other_organization, use_code_with,
};

/// The Owner of the other organization, which no scenario names.
const OTHER_OWNER: &str = "olga";

async fn join_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    username: &str,
    code: &str,
) -> Result<JoinedOrganization, JoinOrganizationError> {
    let actor = account_named(world, username).await.id();
    JoinOrganization::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, code)
    .await
}

pub(crate) async fn join(
    world: &IdentityWorld,
    username: &str,
    code: &str,
) -> Result<(), JoinOrganizationError> {
    join_with(world, &organizations(world), username, code)
        .await
        .map(|_| ())
}

/// The Owner of the other organization replaces its team code.
pub(crate) async fn regenerate_other_code(world: &IdentityWorld) {
    let owner = account_named(world, OTHER_OWNER).await.id();
    let organization = world.other_organization.expect("another organization");
    RegenerateTeamCode::new(
        &world.accounts,
        &organizations(world),
        &world.events,
        &world.clock,
        &world.ids,
        &world.team_codes,
    )
    .execute(owner, organization)
    .await
    .unwrap();
}

/// The organizations of the person: name, role and whether expelled.
pub(crate) async fn mine(
    world: &IdentityWorld,
    username: &str,
) -> Vec<(String, OrganizationRole, bool)> {
    let actor = account_named(world, username).await.id();
    ListMyOrganizations::new(&organizations(world))
        .execute(actor)
        .await
        .unwrap()
        .into_iter()
        .map(|mine| (mine.name, mine.role, mine.expelled))
        .collect()
}

#[given(expr = "que existe la organización {string} con el código del equipo {string}")]
async fn another_organization_exists(world: &mut IdentityWorld, name: String, code: String) {
    let now = ceiba_kernel::Clock::now(&world.clock);
    let (owner, _) = Account::register(
        AccountId::new(Id::new_v7(now)),
        Id::new_v7(now),
        Username::new(OTHER_OWNER).unwrap(),
        Email::new("olga@ejemplo.com").unwrap(),
        PasswordHash::new("hash"),
        now,
    );
    world.accounts.insert_account_directly(&owner);
    let (other, member) = other_organization(world, owner.id());
    assert_eq!(other.name().as_str(), name);
    assert!(other.team_code().matches(&TeamCode::parse(&code).unwrap()));
    organizations(world).insert_directly(&other, &[member]);
    world.other_organization = Some(other.id());
}

#[given(expr = "que {string} se unió a otra organización con el código {string}")]
#[when(expr = "{string} se une a otra organización con el código {string}")]
async fn joins(world: &mut IdentityWorld, username: String, code: String) {
    let joined = join_with(world, &organizations(world), &username, &code)
        .await
        .unwrap();
    assert_eq!(Some(joined.id), world.other_organization);
    assert_eq!(joined.name, "Otra");
}

#[when(expr = "{string} intenta unirse a otra organización con el código {string}")]
async fn tries_to_join(world: &mut IdentityWorld, username: String, code: String) {
    world.joining = Some(join(world, &username, &code).await);
}

#[when(expr = "el código de {string} se regenera justo después de que {string} lo use para unirse")]
async fn regenerated_while_joining(world: &mut IdentityWorld, _name: String, username: String) {
    let meanwhile = Meanwhile::OtherCodeRegenerated;
    world.joining = Some(join_meanwhile(world, &username, "BBBB-CCCC-DDDD", meanwhile).await);
}

#[when(expr = "{string} se desactiva justo antes de guardar su entrada con el código {string}")]
async fn deactivated_while_joining(world: &mut IdentityWorld, username: String, code: String) {
    world.joining = Some(join_meanwhile(world, &username, &code, Meanwhile::Deactivated).await);
}

pub(crate) async fn join_meanwhile(
    world: &IdentityWorld,
    username: &str,
    code: &str,
    meanwhile: Meanwhile,
) -> Result<(), JoinOrganizationError> {
    let organizations = InterruptedOrganizations::new(world, username, meanwhile).await;
    join_with(world, &organizations, username, code)
        .await
        .map(|_| ())
}

#[when(expr = "{string} se une dos veces a la vez con el código {string}")]
async fn joins_twice_at_once(world: &mut IdentityWorld, username: String, code: String) {
    let (first, second) =
        futures::join!(join(world, &username, &code), join(world, &username, &code));
    world.simultaneous_joins = vec![first, second];
}

#[when(
    expr = "{string} se une con el código {string} mientras se usa el código para elegir la contraseña {string}"
)]
async fn joins_while_the_code_is_used(
    world: &mut IdentityWorld,
    username: String,
    code: String,
    new: String,
) {
    let result = {
        let world = &*world;
        let organizations =
            InterruptedOrganizations::new(world, &username, Meanwhile::JoinsWith(code)).await;
        use_code_with(world, &organizations, &issued_code(world), &new).await
    };
    world.code_use = Some(result);
}

#[then(expr = "{string} queda en la organización {string}")]
async fn is_in(world: &mut IdentityWorld, username: String, name: String) {
    let there = (name, OrganizationRole::Member, false);
    assert!(mine(world, &username).await.contains(&there));
}

#[then(expr = "al consultar {string} sus organizaciones ve {string} y {string} como miembro")]
async fn sees_both(world: &mut IdentityWorld, username: String, first: String, second: String) {
    let expected = [first, second].map(|name| (name, OrganizationRole::Member, false));
    assert_eq!(mine(world, &username).await, expected);
}

#[then(expr = "{string} es miembro de la organización {string} con el rol {string}")]
async fn has_role(world: &mut IdentityWorld, username: String, name: String, role: String) {
    let role = match role.as_str() {
        "miembro" => OrganizationRole::Member,
        "owner" => OrganizationRole::Owner,
        other => panic!("unknown role {other:?}"),
    };
    assert!(mine(world, &username).await.contains(&(name, role, false)));
}

#[then(expr = "{string} solo pertenece a {string}")]
async fn only_in(world: &mut IdentityWorld, username: String, name: String) {
    let expected = [(name, OrganizationRole::Member, false)];
    assert_eq!(mine(world, &username).await, expected);
}

#[then(expr = "no se une porque {}")]
async fn does_not_join(world: &mut IdentityWorld, reason: String) {
    let expected = match reason.as_str() {
        "el código del equipo no es correcto" => JoinOrganizationError::InvalidTeamCode,
        "ya es miembro" => JoinOrganizationError::AlreadyMember,
        "lo expulsaron de esa organización" => JoinOrganizationError::Expelled,
        "no tiene permiso" => JoinOrganizationError::NotAllowed,
        "algo cambió mientras tanto" => JoinOrganizationError::Changed,
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert_eq!(world.joining, Some(Err(expected)));
}

#[then("solo una de las dos veces se une")]
async fn only_one_joins(world: &mut IdentityWorld) {
    let joined = world.simultaneous_joins.iter().filter(|r| r.is_ok());
    assert_eq!(joined.count(), 1);
}

#[then("la otra se rechaza porque ya es miembro")]
async fn the_other_is_already_there(world: &mut IdentityWorld) {
    let refused = &Err(JoinOrganizationError::AlreadyMember);
    assert!(world.simultaneous_joins.contains(refused));
}
