//! Step definitions of E3-4: whoever administers the organization manages any
//! of its projects.

use ceiba_projects::application::{
    BecomeProjectAdmin, ListOrganizationProjects, ListOrganizationProjectsError,
};
use ceiba_projects::domain::{AccountId, Project};
use cucumber::{given, then, when};

use crate::steps::{account, organization, project_with_key, role_from_text};
use crate::{MemberRejection, ProjectsWorld};

#[given(expr = "que {string} es admin de la organización {string}")]
async fn administers(world: &mut ProjectsWorld, username: String, organization_name: String) {
    let member = account(world, &username);
    let organization = organization(world, &organization_name);
    world.organization_access.appoint(member, organization);
}

#[given(expr = "que {string} dejó de ser admin de la organización {string}")]
async fn no_longer_administers(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
) {
    let member = account(world, &username);
    let organization = organization(world, &organization_name);
    world.organization_access.demote(member, organization);
}

#[when(expr = "{string} consulta los proyectos de la organización {string}")]
async fn lists(world: &mut ProjectsWorld, username: String, organization_name: String) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    let result = ListOrganizationProjects::new(&world.projects, &world.organization_access)
        .execute(actor, organization)
        .await;
    world.organization_projects = Some(result);
}

#[then("ve estos proyectos de la organización:")]
async fn sees(world: &mut ProjectsWorld, step: &cucumber::gherkin::Step) {
    let listed = world.organization_projects.clone().unwrap().unwrap();
    let username = |id: &AccountId| {
        let mut accounts = world.accounts.iter();
        accounts.find(|(_, known)| *known == id).unwrap().0.clone()
    };
    let seen: Vec<_> = listed
        .iter()
        .map(|project| {
            let admins: Vec<_> = project.admins.iter().map(username).collect();
            (
                project.key.as_str().to_owned(),
                project.name.as_str().to_owned(),
                project.members,
                admins.join(", "),
                project.role,
            )
        })
        .collect();
    let table = step.table.as_ref().expect("a table of projects");
    let expected: Vec<_> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| {
            (
                row[0].clone(),
                row[1].clone(),
                row[2].parse().unwrap(),
                row[3].clone(),
                (!row[4].is_empty()).then(|| role_from_text(&row[4])),
            )
        })
        .collect();
    assert_eq!(seen, expected);
}

#[then("la consulta de la organización se rechaza porque no tiene permiso")]
async fn listing_rejected(world: &mut ProjectsWorld) {
    assert_eq!(
        world.organization_projects,
        Some(Err(ListOrganizationProjectsError::NotAllowed))
    );
}

async fn become_admin_as(
    world: &ProjectsWorld,
    actor: AccountId,
    organization_name: &str,
    project: &Project,
) -> Result<(), MemberRejection> {
    BecomeProjectAdmin::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world, organization_name), project.id())
    .await
    .map(|_| ())
    .map_err(MemberRejection::from)
}

#[when(expr = "{string} pasa a administrar en {string} el proyecto {string}")]
async fn becomes_admin(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    key: String,
) {
    let actor = account(world, &username);
    let project = project_with_key(world, &key).await;
    let result = become_admin_as(world, actor, &organization_name, &project).await;
    world.member_operation = Some(result);
}

#[given(expr = "que {string} pasó a administrar en {string} el proyecto {string}")]
async fn became_admin(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    key: String,
) {
    let actor = account(world, &username);
    let project = project_with_key(world, &key).await;
    become_admin_as(world, actor, &organization_name, &project)
        .await
        .unwrap();
}

#[when(expr = "{string} pasa a administrar dos veces a la vez en {string} el proyecto {string}")]
async fn becomes_admin_twice(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    key: String,
) {
    let actor = account(world, &username);
    let project = project_with_key(world, &key).await;
    let (first, second) = futures::join!(
        become_admin_as(world, actor, &organization_name, &project),
        become_admin_as(world, actor, &organization_name, &project),
    );
    world.simultaneous_member_operations = vec![first, second];
}

#[when(expr = "expulsan a {string} de {string} mientras pasa a administrar el proyecto {string}")]
async fn expelled_meanwhile(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    key: String,
) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    let project = project_with_key(world, &key).await;
    world
        .organization_access
        .expel_after_standing_check(actor, organization, &world.projects);
    let result = become_admin_as(world, actor, &organization_name, &project).await;
    world.member_operation = Some(result);
}
