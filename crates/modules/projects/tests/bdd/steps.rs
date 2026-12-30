//! Step definitions: the glue between the Gherkin sentences (Spanish) and
//! the use cases of the projects module.

use ceiba_kernel::{Id, Language, Timestamp};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{
    AddProjectMember, ChangeProjectMemberRole, CheckProjectPermission, CoverDeactivatedMember,
    CreateProject, CreateProjectCommand, CreateProjectError, DeleteProject, EditProject,
    EditProjectCommand, JoinProjectWithCode, ListMyProjects, ListMyProjectsError,
    ListProjectMembers, ListProjectMembersError, OpenProject, OpenProjectError, OpenedProject,
    ProjectPermission, RefreshOrganizationStanding, RegenerateProjectCode,
    RemoveFromOrganizationProjects, RemoveProjectMember, ViewProjectCode, ViewProjectCodeError,
};
use ceiba_projects::domain::{
    AccountId, OrganizationId, Project, ProjectAction, ProjectCode, ProjectEvent, ProjectId,
    ProjectKey, ProjectKeyViolation, ProjectNameViolation, ProjectTemplate, Role,
};
use cucumber::{given, then, when};

use crate::{MemberRejection, ProjectsWorld};

/// Reads an instant written as in the scenarios: `2026-11-10T15:00:00Z`.
fn instant(text: &str) -> Timestamp {
    Timestamp::parse_rfc3339(text).unwrap()
}

/// The account of `username`, made up the first time it is named: accounts
/// belong to the identity module, and here only their identifier matters.
pub(crate) fn account(world: &mut ProjectsWorld, username: &str) -> AccountId {
    *world
        .accounts
        .entry(username.to_owned())
        .or_insert_with(|| AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)))
}

pub(crate) fn organization(world: &ProjectsWorld, name: &str) -> OrganizationId {
    *world
        .organizations
        .get(name)
        .unwrap_or_else(|| panic!("no organization named {name:?}"))
}

async fn find_project(world: &ProjectsWorld, organization: OrganizationId, key: &str) -> Project {
    let key = ProjectKey::new(key).unwrap();
    world
        .projects
        .find_by_key(organization, &key)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("no project with key {key:?}"))
}

/// The only project with this key in any organization of the scenario.
pub(crate) async fn project_with_key(world: &ProjectsWorld, key: &str) -> Project {
    let mut found = Vec::new();
    for organization in world.organizations.values() {
        let key = ProjectKey::new(key).unwrap();
        if let Some(project) = world
            .projects
            .find_by_key(*organization, &key)
            .await
            .unwrap()
        {
            found.push(project);
        }
    }
    assert_eq!(found.len(), 1, "expected exactly one project {key:?}");
    found.remove(0)
}

fn events_named(world: &ProjectsWorld, name: &str) -> Vec<ProjectEvent> {
    world
        .events
        .published()
        .into_iter()
        .filter(|event| event.name() == name)
        .collect()
}

/// The only published event with this name.
fn only_event(world: &ProjectsWorld, name: &str) -> ProjectEvent {
    let mut matching = events_named(world, name);
    assert_eq!(matching.len(), 1, "expected exactly one {name:?} event");
    matching.remove(0)
}

async fn create(
    world: &mut ProjectsWorld,
    username: &str,
    organization_name: &str,
    name: &str,
    key: &str,
) -> Result<(), CreateProjectError> {
    let actor = account(world, username);
    let organization = organization(world, organization_name);
    let scrum = ProjectTemplate::Scrum;
    create_as(
        world,
        actor,
        organization,
        name,
        key,
        scrum,
        Language::Spanish,
    )
    .await
}

async fn create_as(
    world: &ProjectsWorld,
    actor: AccountId,
    organization: OrganizationId,
    name: &str,
    key: &str,
    template: ProjectTemplate,
    language: Language,
) -> Result<(), CreateProjectError> {
    CreateProject::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
        &world.codes,
    )
    .execute(
        actor,
        organization,
        CreateProjectCommand {
            name: name.to_owned(),
            key: key.to_owned(),
            template,
            language,
        },
    )
    .await
    .map(|_| ())
}

/// `account` may work in `organization` from now on. The identity module
/// answers yes, and tells this module, which refreshes its own copy (D25),
/// as the composition root will do with `MemberJoinedOrganization` and
/// `MemberReadmitted`.
async fn admit(world: &ProjectsWorld, account: AccountId, organization: OrganizationId) {
    world.organization_access.admit(account, organization);
    refresh_standing(world, account, organization).await;
}

/// `account` may no longer work in `organization`: deactivated, or
/// expelled with the reaction to it still to arrive.
async fn revoke(world: &ProjectsWorld, account: AccountId, organization: OrganizationId) {
    world.organization_access.revoke(account, organization);
    refresh_standing(world, account, organization).await;
}

async fn refresh_standing(world: &ProjectsWorld, account: AccountId, organization: OrganizationId) {
    RefreshOrganizationStanding::new(&world.projects, &world.organization_access)
        .execute(account, organization)
        .await
        .unwrap();
}

#[given(expr = "la organización {string}")]
async fn an_organization(world: &mut ProjectsWorld, name: String) {
    let id = OrganizationId::new(Id::new_v7(Timestamp::UNIX_EPOCH));
    world.organizations.insert(name, id);
}

#[given(expr = "que {string} puede crear proyectos en {string}")]
async fn may_create_projects(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    admit(world, actor, organization).await;
}

#[given(expr = "que el próximo identificador generado es {string}")]
async fn next_id(world: &mut ProjectsWorld, id: String) {
    world.ids.queue(id.parse().unwrap());
}

#[given(expr = "que el reloj marca {string}")]
async fn clock_at(world: &mut ProjectsWorld, now: String) {
    world.clock.set(instant(&now));
}

#[given(expr = "que {string} creó en {string} el proyecto {string} con la clave {string}")]
async fn created_project(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    name: String,
    key: String,
) {
    create(world, &username, &organization_name, &name, &key)
        .await
        .unwrap();
}

#[when(
    expr = "{string} crea en {string} el proyecto {string} con la clave {string} y la plantilla {template}"
)]
async fn creates_project(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    name: String,
    key: String,
    template: TemplateParam,
) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    let spanish = Language::Spanish;
    let result = create_as(world, actor, organization, &name, &key, template.0, spanish).await;
    world.creation = Some(result);
}

#[when(
    expr = "{string} crea en {string} el proyecto {string} con la clave {string} y la plantilla Scrum en {language}"
)]
async fn creates_project_in(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    name: String,
    key: String,
    language: LanguageParam,
) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    let scrum = ProjectTemplate::Scrum;
    let result = create_as(world, actor, organization, &name, &key, scrum, language.0).await;
    world.creation = Some(result);
}

/// A template as the scenarios name it (E2-7).
#[derive(Debug, cucumber::Parameter)]
#[param(name = "template", regex = "Scrum|Kanban|seguimiento de errores")]
struct TemplateParam(ProjectTemplate);

impl std::str::FromStr for TemplateParam {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "Scrum" => Ok(Self(ProjectTemplate::Scrum)),
            "Kanban" => Ok(Self(ProjectTemplate::Kanban)),
            "seguimiento de errores" => Ok(Self(ProjectTemplate::BugTracking)),
            other => Err(format!("unknown template {other:?}")),
        }
    }
}

/// A language as the scenarios name it: «español» or «inglés».
#[derive(Debug, Default, cucumber::Parameter)]
#[param(name = "language", regex = "español|inglés")]
struct LanguageParam(Language);

impl std::str::FromStr for LanguageParam {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "español" => Ok(Self(Language::Spanish)),
            "inglés" => Ok(Self(Language::English)),
            other => Err(format!("unknown language {other:?}")),
        }
    }
}

#[then(expr = "el evento {string} lleva el idioma {language}")]
async fn event_language(world: &mut ProjectsWorld, name: String, language: LanguageParam) {
    let event = only_event(world, &name);
    let ProjectEvent::ProjectCreated {
        language: event_language,
        ..
    } = event
    else {
        panic!("expected a project creation: {event:?}");
    };
    assert_eq!(event_language, language.0);
}

#[when(expr = "{string} y {string} crean a la vez en {string} un proyecto con la clave {string}")]
async fn create_at_once(
    world: &mut ProjectsWorld,
    one: String,
    other: String,
    organization_name: String,
    key: String,
) {
    let one = account(world, &one);
    let other = account(world, &other);
    let organization = organization(world, &organization_name);
    let scrum = ProjectTemplate::Scrum;
    let (first, second) = futures::join!(
        create_as(
            world,
            one,
            organization,
            "Una",
            &key,
            scrum,
            Language::Spanish
        ),
        create_as(
            world,
            other,
            organization,
            "Otra",
            &key,
            scrum,
            Language::Spanish
        ),
    );
    world.simultaneous_creations = vec![first, second];
}

#[then(expr = "existe en {string} el proyecto {string} con el nombre {string}")]
async fn project_exists(
    world: &mut ProjectsWorld,
    organization_name: String,
    key: String,
    name: String,
) {
    let organization = organization(world, &organization_name);
    let project = find_project(world, organization, &key).await;
    assert_eq!(project.key().as_str(), key);
    assert_eq!(project.name().as_str(), name);
    assert_eq!(project.organization_id(), organization);
}

#[then(expr = "el proyecto {string} usa la plantilla {template}")]
async fn uses_template(world: &mut ProjectsWorld, key: String, template: TemplateParam) {
    let project = project_with_key(world, &key).await;
    assert_eq!(project.template(), template.0);
}

async fn assert_admin(world: &ProjectsWorld, username: &str, project: &Project) {
    let account = world.accounts[username];
    let membership = world
        .projects
        .find_membership(project.id(), account)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{username:?} is not a member"));
    assert_eq!(membership.role(), Role::Admin);
}

// `{}`, not `{word}`: a role may have several words («solo lectura»).
#[then(expr = "{string} es {} del proyecto {string}")]
async fn has_role(world: &mut ProjectsWorld, username: String, role: String, key: String) {
    let project = project_with_key(world, &key).await;
    let account = world.accounts[&username];
    let membership = world
        .projects
        .find_membership(project.id(), account)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{username:?} is not a member"));
    assert_eq!(membership.role(), role_from_text(&role));
}

#[then(expr = "{string} es admin del proyecto {string} de {string}")]
async fn is_admin_in(
    world: &mut ProjectsWorld,
    username: String,
    key: String,
    organization_name: String,
) {
    let organization = organization(world, &organization_name);
    let project = find_project(world, organization, &key).await;
    assert_admin(world, &username, &project).await;
}

#[then(expr = "el proyecto {string} tiene {int} miembro(s)")]
async fn member_count(world: &mut ProjectsWorld, key: String, count: usize) {
    let project = project_with_key(world, &key).await;
    let memberships = world.projects.find_memberships(project.id()).await.unwrap();
    assert_eq!(memberships.len(), count);
}

#[then(expr = "se emite el evento {string} del proyecto {string} por {string}")]
async fn event_emitted(world: &mut ProjectsWorld, name: String, key: String, username: String) {
    let project = project_with_key(world, &key).await;
    let creator = world.accounts[&username];
    let event = only_event(world, &name);
    assert_eq!(event.project_id(), project.id());
    if !matches!(event, ProjectEvent::ProjectCreated { .. }) {
        // Any other project event (E3-5: `ProjectCodeRegenerated`): its
        // project and who did it.
        assert_eq!(event.actor(), creator);
        return;
    }
    let ProjectEvent::ProjectCreated {
        account_id,
        organization_id,
        key: event_key,
        name: event_name,
        template,
        ..
    } = event
    else {
        panic!("expected a project creation: {event:?}");
    };
    assert_eq!(account_id, creator);
    assert_eq!(organization_id, project.organization_id());
    assert_eq!(&event_key, project.key());
    assert_eq!(&event_name, project.name());
    assert_eq!(template, project.template());
}

#[then(expr = "el proyecto {string} tiene el identificador {string}")]
async fn project_id(world: &mut ProjectsWorld, key: String, id: String) {
    let project = project_with_key(world, &key).await;
    assert_eq!(project.id().as_id(), id.parse::<Id>().unwrap());
}

#[then(expr = "el evento {string} lleva el momento {string}")]
async fn event_instant(world: &mut ProjectsWorld, name: String, at: String) {
    assert_eq!(only_event(world, &name).occurred_at(), instant(&at));
}

fn rejection(reason: &str) -> CreateProjectError {
    match reason {
        "no tiene permiso" => CreateProjectError::NotAllowed,
        "la clave ya existe en la organización" => CreateProjectError::KeyTaken,
        "la clave es demasiado corta" => CreateProjectError::Key(ProjectKeyViolation::TooShort),
        "la clave es demasiado larga" => CreateProjectError::Key(ProjectKeyViolation::TooLong),
        "la clave no empieza por una letra" => {
            CreateProjectError::Key(ProjectKeyViolation::StartsWithDigit)
        }
        "la clave tiene caracteres no permitidos" => {
            CreateProjectError::Key(ProjectKeyViolation::InvalidCharacter)
        }
        "el nombre falta" => CreateProjectError::Name(ProjectNameViolation::Missing),
        "el nombre es demasiado largo" => CreateProjectError::Name(ProjectNameViolation::TooLong),
        other => panic!("unknown reason {other:?}"),
    }
}

#[then(expr = "la creación se rechaza porque {}")]
async fn creation_rejected(world: &mut ProjectsWorld, reason: String) {
    let result = world.creation.clone().expect("a creation was attempted");
    assert_eq!(result, Err(rejection(&reason)));
}

#[then(expr = "{string} no tiene ningún proyecto")]
async fn no_projects(world: &mut ProjectsWorld, organization_name: String) {
    let organization = organization(world, &organization_name);
    assert_eq!(world.projects.project_count(organization), 0);
}

#[then(expr = "no se emite el evento {string}")]
async fn no_event(world: &mut ProjectsWorld, name: String) {
    assert_eq!(events_named(world, &name), vec![]);
}

#[then(expr = "se emite un solo evento {string}")]
async fn one_event(world: &mut ProjectsWorld, name: String) {
    only_event(world, &name);
}

#[then("solo una de las dos creaciones se acepta")]
async fn only_one_accepted(world: &mut ProjectsWorld) {
    let accepted = world
        .simultaneous_creations
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(accepted, 1, "{:?}", world.simultaneous_creations);
}

#[then(expr = "la otra creación se rechaza porque {}")]
async fn other_rejected(world: &mut ProjectsWorld, reason: String) {
    let rejected: Vec<_> = world
        .simultaneous_creations
        .iter()
        .filter_map(|result| result.clone().err())
        .collect();
    assert_eq!(rejected, vec![rejection(&reason)]);
}

pub(crate) fn role_from_text(text: &str) -> Role {
    match text {
        "admin" => Role::Admin,
        "miembro" => Role::Member,
        "solo lectura" => Role::ReadOnly,
        other => panic!("unknown role {other:?}"),
    }
}

#[given(expr = "que {string} ya no puede trabajar en {string}")]
async fn no_longer_member(world: &mut ProjectsWorld, username: String, organization_name: String) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    revoke(world, actor, organization).await;
}

#[when(expr = "{string} consulta sus proyectos en {string}")]
async fn lists_projects(world: &mut ProjectsWorld, username: String, organization_name: String) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    let result = ListMyProjects::new(&world.projects, &world.organization_access)
        .execute(actor, organization)
        .await;
    // Only the latest query counts for «la consulta se rechaza».
    world.member_list = None;
    world.code_query = None;
    world.project_list = Some(result);
}

#[then("ve estos proyectos:")]
async fn sees_projects(world: &mut ProjectsWorld, step: &cucumber::gherkin::Step) {
    let listed = world
        .project_list
        .clone()
        .expect("the projects were listed")
        .unwrap();
    let table = step.table.as_ref().expect("a table of projects");
    let expected: Vec<(String, String, Role)> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| (row[0].clone(), row[1].clone(), role_from_text(&row[2])))
        .collect();
    let seen: Vec<(String, String, Role)> = listed
        .iter()
        .map(|summary| {
            (
                summary.key.as_str().to_owned(),
                summary.name.as_str().to_owned(),
                summary.role,
            )
        })
        .collect();
    assert_eq!(seen, expected);
}

#[then("no ve ningún proyecto")]
async fn sees_no_projects(world: &mut ProjectsWorld) {
    let listed = world
        .project_list
        .clone()
        .expect("the projects were listed");
    assert_eq!(listed, Ok(vec![]));
}

// Whichever query ran last: the projects of a person (E2-2), the members of
// a project (E3-1) or the code of a project (E3-5).
#[then(expr = "la consulta se rechaza porque {}")]
async fn query_rejected(world: &mut ProjectsWorld, reason: String) {
    if let Some(code) = world.code_query.clone() {
        let expected = match reason.as_str() {
            "no tiene permiso" => ViewProjectCodeError::NotAllowed,
            "el proyecto no se encuentra" => ViewProjectCodeError::NotFound,
            other => panic!("unknown reason {other:?}"),
        };
        assert_eq!(code.map(|_| ()), Err(expected));
        return;
    }
    if let Some(listed) = world.member_list.clone() {
        let expected = match reason.as_str() {
            "no tiene permiso" => ListProjectMembersError::NotAllowed,
            "el proyecto no se encuentra" => ListProjectMembersError::NotFound,
            other => panic!("unknown reason {other:?}"),
        };
        assert_eq!(listed.map(|_| ()), Err(expected));
        return;
    }
    assert_eq!(reason, "no tiene permiso");
    let listed = world
        .project_list
        .clone()
        .expect("the projects were listed");
    assert_eq!(listed, Err(ListMyProjectsError::NotAllowed));
}

#[when(expr = "{string} abre en {string} el proyecto {string}")]
async fn opens_project(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    key: String,
) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    let result = OpenProject::new(&world.projects, &world.organization_access)
        .execute(actor, organization, &key)
        .await;
    world.opened = Some(result);
}

#[when(expr = "{string} abre en {string} por su identificador el proyecto {string} de {string}")]
async fn opens_project_by_id(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    key: String,
    owner_name: String,
) {
    let actor = account(world, &username);
    let owner = organization(world, &owner_name);
    let organization = organization(world, &organization_name);
    let project = world
        .projects
        .find_by_key(owner, &ProjectKey::new(&key).unwrap())
        .await
        .unwrap()
        .expect("the project exists");
    let result = OpenProject::new(&world.projects, &world.organization_access)
        .execute_by_id(actor, organization, project.id())
        .await;
    world.opened = Some(result);
}

#[then(expr = "abre el proyecto {string} con el nombre {string}")]
async fn opened_project(world: &mut ProjectsWorld, key: String, name: String) {
    let opened = world.opened.clone().expect("a project was opened").unwrap();
    assert_eq!(opened.project.key().as_str(), key);
    assert_eq!(opened.project.name().as_str(), name);
}

// `{}`, not `{word}`: a role may have several words («solo lectura»).
#[then(expr = "su papel en el proyecto es {}")]
async fn opened_role(world: &mut ProjectsWorld, role: String) {
    let opened = world.opened.clone().expect("a project was opened").unwrap();
    assert_eq!(opened.role, role_from_text(&role));
}

#[then(expr = "la apertura se rechaza porque {}")]
async fn open_rejected(world: &mut ProjectsWorld, reason: String) {
    let expected = match reason.as_str() {
        "no tiene permiso" => OpenProjectError::NotAllowed,
        "el proyecto no se encuentra" => OpenProjectError::NotFound,
        other => panic!("unknown reason {other:?}"),
    };
    let opened = world.opened.clone().expect("a project was opened");
    assert_eq!(opened.map(|_| ()), Err(expected));
}

// E3-1: adding and removing members.

async fn add_member(
    world: &mut ProjectsWorld,
    actor: &str,
    username: &str,
    key: &str,
    role: &str,
) -> Result<(), MemberRejection> {
    let actor = account(world, actor);
    let account = account(world, username);
    let project = project_with_key(world, key).await;
    add_member_as(world, actor, account, &project, role_from_text(role)).await
}

async fn add_member_as(
    world: &ProjectsWorld,
    actor: AccountId,
    account: AccountId,
    project: &Project,
    role: Role,
) -> Result<(), MemberRejection> {
    AddProjectMember::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        project.organization_id(),
        project.id(),
        account,
        role,
    )
    .await
    .map(|_| ())
    .map_err(MemberRejection::from)
}

async fn remove_member_as(
    world: &ProjectsWorld,
    actor: AccountId,
    account: AccountId,
    project: &Project,
) -> Result<(), MemberRejection> {
    RemoveProjectMember::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, project.organization_id(), project.id(), account)
    .await
    .map_err(MemberRejection::from)
}

async fn remove_member(
    world: &mut ProjectsWorld,
    actor: &str,
    username: &str,
    key: &str,
) -> Result<(), MemberRejection> {
    let actor = account(world, actor);
    let account = account(world, username);
    let project = project_with_key(world, key).await;
    remove_member_as(world, actor, account, &project).await
}

/// What the composition root does when identity's `MemberExpelled`
/// arrives: here the expulsion itself is the fake organization saying no.
async fn react_to_expulsion(
    world: &ProjectsWorld,
    expelled: AccountId,
    organization: OrganizationId,
    expelled_by: AccountId,
) {
    RemoveFromOrganizationProjects::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(expelled, organization, expelled_by)
    .await
    .unwrap();
}

async fn expel(world: &mut ProjectsWorld, actor: &str, username: &str, organization_name: &str) {
    let actor = account(world, actor);
    let expelled = account(world, username);
    let organization = organization(world, organization_name);
    world.organization_access.revoke(expelled, organization);
    react_to_expulsion(world, expelled, organization, actor).await;
}

#[given(expr = "que {string} es el owner de {string}")]
async fn is_owner(world: &mut ProjectsWorld, username: String, organization_name: String) {
    let owner = account(world, &username);
    let organization = organization(world, &organization_name);
    world.organization_access.found(owner, organization);
    refresh_standing(world, owner, organization).await;
}

#[given(expr = "que {string} pertenece a {string}")]
async fn belongs_to(world: &mut ProjectsWorld, username: String, organization_name: String) {
    let member = account(world, &username);
    let organization = organization(world, &organization_name);
    admit(world, member, organization).await;
}

#[given(expr = "que {string} añadió a {string} al proyecto {string} como {}")]
async fn added_member(
    world: &mut ProjectsWorld,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    add_member(world, &actor, &username, &key, &role)
        .await
        .unwrap();
}

#[given(expr = "que {string} quitó a {string} del proyecto {string}")]
async fn removed_member(world: &mut ProjectsWorld, actor: String, username: String, key: String) {
    remove_member(world, &actor, &username, &key).await.unwrap();
}

#[given(expr = "que {string} expulsó a {string} de {string}")]
async fn expelled(
    world: &mut ProjectsWorld,
    actor: String,
    username: String,
    organization: String,
) {
    expel(world, &actor, &username, &organization).await;
}

#[given(expr = "que {string} readmitió a {string} en {string}")]
async fn readmitted(
    world: &mut ProjectsWorld,
    actor: String,
    username: String,
    organization_name: String,
) {
    let actor = account(world, &actor);
    let readmitted = account(world, &username);
    let organization = organization(world, &organization_name);
    // As the composition root does with `MemberReadmitted`.
    world.organization_access.admit(readmitted, organization);
    react_to_expulsion(world, readmitted, organization, actor).await;
}

#[when(expr = "{string} añade a {string} al proyecto {string} como {}")]
async fn adds_member(
    world: &mut ProjectsWorld,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    let result = add_member(world, &actor, &username, &key, &role).await;
    world.member_operation = Some(result);
}

#[when(expr = "{string} quita a {string} del proyecto {string}")]
async fn removes_member(world: &mut ProjectsWorld, actor: String, username: String, key: String) {
    let result = remove_member(world, &actor, &username, &key).await;
    world.member_operation = Some(result);
}

#[when(expr = "{string} y {string} se quitan a la vez el uno al otro del proyecto {string}")]
async fn remove_each_other(world: &mut ProjectsWorld, one: String, other: String, key: String) {
    let one = account(world, &one);
    let other = account(world, &other);
    let project = project_with_key(world, &key).await;
    // Both read the members before either saves.
    let (first, second) = futures::join!(
        remove_member_as(world, one, other, &project),
        remove_member_as(world, other, one, &project),
    );
    world.simultaneous_member_operations = vec![first, second];
}

#[when(expr = "{string} expulsa a {string} de {string}")]
async fn expels(world: &mut ProjectsWorld, actor: String, username: String, organization: String) {
    expel(world, &actor, &username, &organization).await;
}

#[when(expr = "el aviso de que {string} expulsó a {string} de {string} llega dos veces")]
async fn expulsion_arrives_twice(
    world: &mut ProjectsWorld,
    actor: String,
    username: String,
    organization_name: String,
) {
    let actor = account(world, &actor);
    let expelled = account(world, &username);
    let organization = organization(world, &organization_name);
    world.organization_access.revoke(expelled, organization);
    // Both deliveries at the same time: the slower one finds it gone.
    futures::join!(
        react_to_expulsion(world, expelled, organization, actor),
        react_to_expulsion(world, expelled, organization, actor),
    );
}

#[then(expr = "{string} no es miembro del proyecto {string}")]
async fn is_not_member(world: &mut ProjectsWorld, username: String, key: String) {
    let project = project_with_key(world, &key).await;
    let account = account(world, &username);
    let membership = world
        .projects
        .find_membership(project.id(), account)
        .await
        .unwrap();
    assert_eq!(membership, None);
}

#[then(expr = "el proyecto {string} tiene {int} admin(s)")]
async fn admin_count(world: &mut ProjectsWorld, key: String, count: usize) {
    let project = project_with_key(world, &key).await;
    let admins = world
        .projects
        .find_memberships(project.id())
        .await
        .unwrap()
        .into_iter()
        .filter(|membership| membership.role() == Role::Admin)
        .count();
    assert_eq!(admins, count);
}

/// The member events of the project with this name, as (actor, member,
/// role) — no role for a removal.
async fn member_events(
    world: &ProjectsWorld,
    name: &str,
    key: &str,
) -> Vec<(AccountId, AccountId, Option<Role>)> {
    let project = project_with_key(world, key).await;
    events_named(world, name)
        .into_iter()
        .filter(|event| event.project_id() == project.id())
        .map(|event| match event {
            ProjectEvent::MemberAdded {
                account_id,
                role,
                added_by,
                ..
            } => (added_by, account_id, Some(role)),
            ProjectEvent::MemberRoleChanged {
                account_id,
                role,
                changed_by,
                ..
            } => (changed_by, account_id, Some(role)),
            ProjectEvent::MemberRemoved {
                account_id,
                removed_by,
                ..
            } => (removed_by, account_id, None),
            other => panic!("not a member event: {other:?}"),
        })
        .collect()
}

#[then(expr = "se emite el evento {string} del proyecto {string} por {string} para {string}")]
async fn member_event_emitted(
    world: &mut ProjectsWorld,
    name: String,
    key: String,
    actor: String,
    username: String,
) {
    let expected = (world.accounts[&actor], world.accounts[&username], None);
    let found = member_events(world, &name, &key).await;
    // Exactly once: an event published twice must not pass unnoticed.
    let matching = found.iter().filter(|event| **event == expected).count();
    assert_eq!(matching, 1, "{name} events: {found:?}");
}

#[then(
    expr = "se emite el evento {string} del proyecto {string} por {string} para {string} como {}"
)]
async fn member_event_with_role_emitted(
    world: &mut ProjectsWorld,
    name: String,
    key: String,
    actor: String,
    username: String,
    role: String,
) {
    let expected = (
        world.accounts[&actor],
        world.accounts[&username],
        Some(role_from_text(&role)),
    );
    let found = member_events(world, &name, &key).await;
    // Exactly once: an event published twice must not pass unnoticed.
    let matching = found.iter().filter(|event| **event == expected).count();
    assert_eq!(matching, 1, "{name} events: {found:?}");
}

#[then(expr = "no se emite el evento {string} para {string}")]
async fn no_event_for(world: &mut ProjectsWorld, name: String, username: String) {
    let account = account(world, &username);
    let about: Vec<_> = events_named(world, &name)
        .into_iter()
        .filter(|event| match event {
            ProjectEvent::MemberAdded { account_id, .. }
            | ProjectEvent::MemberRoleChanged { account_id, .. }
            | ProjectEvent::MemberRemoved { account_id, .. }
            | ProjectEvent::ProjectCreated { account_id, .. } => *account_id == account,
            ProjectEvent::ProjectCodeRegenerated { .. }
            | ProjectEvent::ProjectEdited { .. }
            | ProjectEvent::ProjectRulesChanged { .. }
            | ProjectEvent::ProjectDeleted { .. } => false,
        })
        .collect();
    assert_eq!(about, vec![]);
}

fn member_rejection(reason: &str) -> MemberRejection {
    match reason {
        "no tiene permiso" => MemberRejection::NotAllowed,
        "el proyecto no se encuentra" => MemberRejection::NotFound,
        "la cuenta no pertenece a la organización" => MemberRejection::NotInOrganization,
        "ya es admin del proyecto" => MemberRejection::AlreadyAdmin,
        "ya es miembro del proyecto" => MemberRejection::AlreadyMember,
        "no es miembro del proyecto" => MemberRejection::NotMember,
        "ya tiene ese papel" => MemberRejection::SameRole,
        "es el último admin del proyecto" => MemberRejection::LastAdmin,
        "el proyecto cambió mientras tanto" => MemberRejection::Changed,
        "el código del proyecto no es correcto" => MemberRejection::WrongCode,
        "lo quitaron del proyecto" => MemberRejection::Removed,
        "el nombre no es válido" => MemberRejection::InvalidName,
        "la clave no es válida" => MemberRejection::InvalidKey,
        "la descripción no es válida" => MemberRejection::InvalidDescription,
        "la clave ya existe en la organización" => MemberRejection::KeyTaken,
        other => panic!("unknown reason {other:?}"),
    }
}

#[then(expr = "la operación se rechaza porque {}")]
async fn member_operation_rejected(world: &mut ProjectsWorld, reason: String) {
    let result = world
        .member_operation
        .clone()
        .expect("a member operation was attempted");
    assert_eq!(result, Err(member_rejection(&reason)));
}

#[then("solo una de las dos operaciones se acepta")]
async fn only_one_operation_accepted(world: &mut ProjectsWorld) {
    let accepted = world
        .simultaneous_member_operations
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(accepted, 1, "{:?}", world.simultaneous_member_operations);
}

#[then(expr = "la otra operación se rechaza porque {}")]
async fn other_operation_rejected(world: &mut ProjectsWorld, reason: String) {
    let rejected: Vec<_> = world
        .simultaneous_member_operations
        .iter()
        .filter_map(|result| result.clone().err())
        .collect();
    assert_eq!(rejected, vec![member_rejection(&reason)]);
}

#[when(
    expr = "{string} expulsa a {string} de {string} mientras {string} lo añade al proyecto {string} como {}"
)]
async fn expelled_while_added(
    world: &mut ProjectsWorld,
    expelled_by: String,
    username: String,
    organization_name: String,
    actor: String,
    key: String,
    role: String,
) {
    let expelled_by = account(world, &expelled_by);
    let expelled = account(world, &username);
    let actor = account(world, &actor);
    let organization = organization(world, &organization_name);
    let project = project_with_key(world, &key).await;
    // Both run at the same time, interleaved at every storage call; in
    // whichever order, it must not stay in the project.
    let world: &ProjectsWorld = world;
    let _ = futures::join!(
        add_member_as(world, actor, expelled, &project, role_from_text(&role)),
        async {
            world.organization_access.revoke(expelled, organization);
            react_to_expulsion(world, expelled, organization, expelled_by).await;
        },
    );
}

#[when(expr = "llega tarde otra vez el aviso de que {string} expulsó a {string} de {string}")]
async fn late_expulsion_notice(
    world: &mut ProjectsWorld,
    actor: String,
    username: String,
    organization_name: String,
) {
    let actor = account(world, &actor);
    let expelled = account(world, &username);
    let organization = organization(world, &organization_name);
    react_to_expulsion(world, expelled, organization, actor).await;
}

#[given(expr = "que {string} expulsó a {string} de {string} sin que llegue todavía el aviso")]
async fn expelled_without_notice(
    world: &mut ProjectsWorld,
    _actor: String,
    username: String,
    organization_name: String,
) {
    let expelled = account(world, &username);
    let organization = organization(world, &organization_name);
    world.organization_access.revoke(expelled, organization);
}

#[given(expr = "que {string} readmitió a {string} en {string} sin que llegue todavía el aviso")]
async fn readmitted_without_notice(
    world: &mut ProjectsWorld,
    _actor: String,
    username: String,
    organization_name: String,
) {
    let readmitted = account(world, &username);
    let organization = organization(world, &organization_name);
    world.organization_access.admit(readmitted, organization);
}

// `expulsó a … de` and `readmitió a … en`: whichever event of the identity
// module, the composition root calls the same reaction.
#[when(expr = "llega el aviso de que {string} {word} a {string} {word} {string}")]
async fn notice_arrives(
    world: &mut ProjectsWorld,
    actor: String,
    what: String,
    username: String,
    _preposition: String,
    organization_name: String,
) {
    assert!(
        what == "expulsó" || what == "readmitió",
        "unknown notice {what:?}"
    );
    let actor = account(world, &actor);
    let account = account(world, &username);
    let organization = organization(world, &organization_name);
    react_to_expulsion(world, account, organization, actor).await;
}

#[when(
    expr = "{string} expulsa a {string} de {string} justo después de que {string} empiece a añadir a {string} al proyecto {string} como {}"
)]
// One argument per value of the sentence: cucumber passes them this way.
#[allow(clippy::too_many_arguments)]
async fn expelled_right_after_authorization(
    world: &mut ProjectsWorld,
    _expelled_by: String,
    expelled: String,
    organization_name: String,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    let expelled = account(world, &expelled);
    let organization = organization(world, &organization_name);
    // Right after the use case checks the actor's standing, before it saves.
    world
        .organization_access
        .expel_after_standing_check(expelled, organization, &world.projects);
    let result = add_member(world, &actor, &username, &key, &role).await;
    world.member_operation = Some(result);
}

// E3-2: changing roles.

async fn change_role_as(
    world: &ProjectsWorld,
    actor: AccountId,
    account: AccountId,
    project: &Project,
    role: Role,
) -> Result<(), MemberRejection> {
    ChangeProjectMemberRole::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        project.organization_id(),
        project.id(),
        account,
        role,
    )
    .await
    .map(|changed| {
        // What is returned is what was saved.
        assert_eq!(changed.account_id(), account);
        assert_eq!(changed.role(), role);
    })
    .map_err(MemberRejection::from)
}

async fn change_role(
    world: &mut ProjectsWorld,
    actor: &str,
    username: &str,
    key: &str,
    role: &str,
) -> Result<(), MemberRejection> {
    let actor = account(world, actor);
    let account = account(world, username);
    let project = project_with_key(world, key).await;
    change_role_as(world, actor, account, &project, role_from_text(role)).await
}

// `{}`, not `{word}`: a role may have several words («solo lectura»).
#[when(expr = "{string} cambia el papel de {string} en el proyecto {string} a {}")]
async fn changes_role(
    world: &mut ProjectsWorld,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    let result = change_role(world, &actor, &username, &key, &role).await;
    world.member_operation = Some(result);
}

#[given(expr = "que {string} cambió el papel de {string} en el proyecto {string} a {}")]
async fn changed_role(
    world: &mut ProjectsWorld,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    change_role(world, &actor, &username, &key, &role)
        .await
        .unwrap();
}

#[when(
    expr = "{string} y {string} se bajan a la vez el uno al otro a miembro en el proyecto {string}"
)]
async fn demote_each_other(world: &mut ProjectsWorld, one: String, other: String, key: String) {
    let one = account(world, &one);
    let other = account(world, &other);
    let project = project_with_key(world, &key).await;
    // Both read the members before either saves.
    let (first, second) = futures::join!(
        change_role_as(world, one, other, &project, Role::Member),
        change_role_as(world, other, one, &project, Role::Member),
    );
    world.simultaneous_member_operations = vec![first, second];
}

#[when(
    expr = "{string} baja a {string} a miembro a la vez que {string} quita a {string} del proyecto {string}"
)]
async fn demoted_while_removing(
    world: &mut ProjectsWorld,
    demoter: String,
    demoted: String,
    remover: String,
    removed: String,
    key: String,
) {
    let demoter = account(world, &demoter);
    let demoted = account(world, &demoted);
    let remover = account(world, &remover);
    let removed = account(world, &removed);
    let project = project_with_key(world, &key).await;
    let (first, second) = futures::join!(
        change_role_as(world, demoter, demoted, &project, Role::Member),
        remove_member_as(world, remover, removed, &project),
    );
    world.simultaneous_member_operations = vec![first, second];
}

// A regular expression: two roles of one or two words («solo lectura») in
// the middle of the sentence would make `{}` ambiguous.
#[when(
    regex = r#"^"([^"]*)" da a "([^"]*)" el papel (admin|miembro|solo lectura) a la vez que "([^"]*)" le da el papel (admin|miembro|solo lectura) en el proyecto "([^"]*)"$"#
)]
async fn roles_given_at_once(
    world: &mut ProjectsWorld,
    one: String,
    username: String,
    one_role: String,
    other: String,
    other_role: String,
    key: String,
) {
    let one = account(world, &one);
    let other = account(world, &other);
    let account = account(world, &username);
    let project = project_with_key(world, &key).await;
    let (first, second) = futures::join!(
        change_role_as(world, one, account, &project, role_from_text(&one_role)),
        change_role_as(world, other, account, &project, role_from_text(&other_role)),
    );
    world.simultaneous_member_operations = vec![first, second];
}

#[when(
    expr = "{string} expulsa a {string} de {string} justo después de que {string} empiece a cambiar el papel de {string} en el proyecto {string} a {}"
)]
// One argument per value of the sentence: cucumber passes them this way.
#[allow(clippy::too_many_arguments)]
async fn expelled_right_after_authorizing_a_role_change(
    world: &mut ProjectsWorld,
    _expelled_by: String,
    expelled: String,
    organization_name: String,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    let expelled = account(world, &expelled);
    let organization = organization(world, &organization_name);
    // Right after the use case checks the actor's standing, before it saves.
    world
        .organization_access
        .expel_after_standing_check(expelled, organization, &world.projects);
    let result = change_role(world, &actor, &username, &key, &role).await;
    world.member_operation = Some(result);
}

#[when(
    expr = "{string} expulsa a {string} de {string} mientras {string} le cambia el papel en el proyecto {string} a {}"
)]
async fn expelled_while_role_changed(
    world: &mut ProjectsWorld,
    expelled_by: String,
    username: String,
    organization_name: String,
    actor: String,
    key: String,
    role: String,
) {
    let expelled_by = account(world, &expelled_by);
    let expelled = account(world, &username);
    let actor = account(world, &actor);
    let organization = organization(world, &organization_name);
    let project = project_with_key(world, &key).await;
    // Both run at the same time, interleaved at every storage call; in
    // whichever order, it must not stay in the project.
    let world: &ProjectsWorld = world;
    let _ = futures::join!(
        change_role_as(world, actor, expelled, &project, role_from_text(&role)),
        async {
            world.organization_access.revoke(expelled, organization);
            react_to_expulsion(world, expelled, organization, expelled_by).await;
        },
    );
}

// E3-3: what each role may do, and always an admin.

fn action_from_text(text: &str) -> ProjectAction {
    match text {
        "ver el proyecto" => ProjectAction::ViewProject,
        "trabajar con las tareas" => ProjectAction::WriteIssues,
        "borrar tareas" => ProjectAction::DeleteIssues,
        "gestionar sprints y versiones" => ProjectAction::ManagePlanning,
        "exportar datos" => ProjectAction::ExportData,
        "importar datos" => ProjectAction::ImportData,
        "configurar el proyecto" => ProjectAction::ConfigureProject,
        "gestionar los miembros" => ProjectAction::ManageMembers,
        "gestionar las integraciones" => ProjectAction::ManageIntegrations,
        "renombrar o borrar el proyecto" => ProjectAction::AdministerProject,
        other => panic!("unknown action {other:?}"),
    }
}

/// What another module, or the HTTP adapter, would ask.
async fn check_permission(
    world: &mut ProjectsWorld,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
    action: &str,
) {
    let answer = CheckProjectPermission::new(&world.projects, &world.organization_access)
        .execute(actor, organization, project, action_from_text(action))
        .await
        .unwrap();
    world.permission = Some(answer);
}

// Regular expressions: the action has several words and sits in the middle
// of the sentence, next to «en el proyecto».
#[when(regex = r#"^el sistema pregunta si "([^"]*)" puede (.+?) en el proyecto "([^"]*)"$"#)]
async fn asks_permission(world: &mut ProjectsWorld, username: String, action: String, key: String) {
    let actor = account(world, &username);
    let project = project_with_key(world, &key).await;
    check_permission(
        world,
        actor,
        project.organization_id(),
        project.id(),
        &action,
    )
    .await;
}

#[when(
    regex = r#"^el sistema pregunta si "([^"]*)" puede (.+?) en un proyecto que no existe de "([^"]*)"$"#
)]
async fn asks_permission_in_a_missing_project(
    world: &mut ProjectsWorld,
    username: String,
    action: String,
    organization_name: String,
) {
    let actor = account(world, &username);
    let organization = organization(world, &organization_name);
    let missing = ProjectId::new(Id::new_v7(Timestamp::UNIX_EPOCH));
    check_permission(world, actor, organization, missing, &action).await;
}

#[when(
    regex = r#"^el sistema pregunta en "([^"]*)" si "([^"]*)" puede (.+?) en el proyecto "([^"]*)" de "([^"]*)"$"#
)]
async fn asks_permission_in_another_organization(
    world: &mut ProjectsWorld,
    asked_in: String,
    username: String,
    action: String,
    key: String,
    organization_name: String,
) {
    let actor = account(world, &username);
    let asked_in = organization(world, &asked_in);
    let owner = organization(world, &organization_name);
    let project = find_project(world, owner, &key).await;
    check_permission(world, actor, asked_in, project.id(), &action).await;
}

#[then(expr = "la respuesta es que {}")]
async fn permission_answer(world: &mut ProjectsWorld, answer: String) {
    let permission = world.permission.clone().expect("the permission was asked");
    match answer.as_str() {
        "puede" => assert!(
            matches!(permission, ProjectPermission::Allowed { .. }),
            "{permission:?}"
        ),
        "no tiene permiso" => assert_eq!(permission, ProjectPermission::NotAllowed),
        "el proyecto no se encuentra" => assert_eq!(permission, ProjectPermission::NotFound),
        other => panic!("unknown answer {other:?}"),
    }
}

// `{}`, not `{word}`: a role may have several words («solo lectura»).
#[then(expr = "la respuesta dice que su papel es {}")]
async fn permission_role(world: &mut ProjectsWorld, role: String) {
    let permission = world.permission.clone().expect("the permission was asked");
    let ProjectPermission::Allowed { role: actual, .. } = permission else {
        panic!("not allowed: {permission:?}");
    };
    assert_eq!(actual, role_from_text(&role));
}

#[when(expr = "{string} se quita del proyecto {string} a la vez que {string} se baja a miembro")]
async fn leaves_while_other_demotes_itself(
    world: &mut ProjectsWorld,
    leaving: String,
    key: String,
    demoted: String,
) {
    let leaving = account(world, &leaving);
    let demoted = account(world, &demoted);
    let project = project_with_key(world, &key).await;
    // Both read the members before either saves.
    let (first, second) = futures::join!(
        remove_member_as(world, leaving, leaving, &project),
        change_role_as(world, demoted, demoted, &project, Role::Member),
    );
    world.simultaneous_member_operations = vec![first, second];
}

#[when(
    expr = "{string} expulsa a {string} de {string} mientras {string} se baja a miembro en el proyecto {string}"
)]
async fn expelled_while_other_demotes_itself(
    world: &mut ProjectsWorld,
    expelled_by: String,
    username: String,
    organization_name: String,
    demoted: String,
    key: String,
) {
    let expelled_by = account(world, &expelled_by);
    let expelled = account(world, &username);
    let demoted = account(world, &demoted);
    let organization = organization(world, &organization_name);
    let project = project_with_key(world, &key).await;
    // Both run at the same time, interleaved at every storage call; in
    // whichever order, an admin who counts must be left.
    let world: &ProjectsWorld = world;
    let _ = futures::join!(
        change_role_as(world, demoted, demoted, &project, Role::Member),
        async {
            world.organization_access.revoke(expelled, organization);
            react_to_expulsion(world, expelled, organization, expelled_by).await;
        },
    );
}

#[then(expr = "el proyecto {string} tiene al menos un admin que cuenta")]
async fn has_an_admin_that_counts(world: &mut ProjectsWorld, key: String) {
    let project = project_with_key(world, &key).await;
    let mut counting = Vec::new();
    for membership in world.projects.find_memberships(project.id()).await.unwrap() {
        // What the identity module says now, once every reaction has run.
        let standing = world
            .organization_access
            .standing(membership.account_id(), project.organization_id())
            .await
            .unwrap();
        if membership.role() == Role::Admin && membership.is_valid_under(&standing) {
            counting.push(membership.account_id());
        }
    }
    assert!(!counting.is_empty(), "no admin of {key:?} counts");
}

// E3-1: seeing the members.

#[when(expr = "{string} consulta los miembros del proyecto {string}")]
async fn lists_members(world: &mut ProjectsWorld, username: String, key: String) {
    let actor = account(world, &username);
    let project = project_with_key(world, &key).await;
    let result = ListProjectMembers::new(&world.projects, &world.organization_access)
        .execute(actor, project.organization_id(), project.id())
        .await;
    // Only the latest query counts for «la consulta se rechaza».
    world.project_list = None;
    world.code_query = None;
    world.member_list = Some(result);
}

fn role_rank(role: Role) -> usize {
    match role {
        Role::Admin => 0,
        Role::Member => 1,
        Role::ReadOnly => 2,
    }
}

#[then("ve estos miembros:")]
async fn sees_members(world: &mut ProjectsWorld, step: &cucumber::gherkin::Step) {
    let listed = world
        .member_list
        .clone()
        .expect("the members were listed")
        .unwrap();
    let table = step.table.as_ref().expect("a table of members");
    let mut expected: Vec<(AccountId, usize)> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| (account(world, &row[0]), role_rank(role_from_text(&row[1]))))
        .collect();
    let mut seen: Vec<(AccountId, usize)> = listed
        .iter()
        .map(|member| (member.account_id, role_rank(member.role)))
        .collect();
    // The list is ordered by account identifier, which the table cannot
    // know: compare as sets.
    expected.sort();
    seen.sort();
    assert_eq!(seen, expected);
}

#[then(expr = "ve {int} miembros")]
async fn sees_member_count(world: &mut ProjectsWorld, count: usize) {
    let listed = world
        .member_list
        .clone()
        .expect("the members were listed")
        .unwrap();
    assert_eq!(listed.len(), count);
}

#[given(expr = "que {string} fue expulsada de {string} y la limpieza todavía no llegó")]
async fn expelled_before_cleanup(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
) {
    let expelled = account(world, &username);
    let organization = organization(world, &organization_name);
    world.organization_access.revoke(expelled, organization);
}

// E3-5: joining a project with its code.

fn project_code(text: &str) -> ProjectCode {
    ProjectCode::parse(text).unwrap()
}

async fn view_code_as(
    world: &ProjectsWorld,
    actor: AccountId,
    project: &Project,
) -> Result<ProjectCode, ViewProjectCodeError> {
    ViewProjectCode::new(&world.projects, &world.organization_access)
        .execute(actor, project.organization_id(), project.id())
        .await
}

async fn regenerate_code_as(
    world: &ProjectsWorld,
    actor: AccountId,
    project: &Project,
) -> Result<ProjectCode, MemberRejection> {
    RegenerateProjectCode::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
        &world.codes,
    )
    .execute(actor, project.organization_id(), project.id())
    .await
    .map_err(MemberRejection::from)
}

async fn regenerate_code(
    world: &mut ProjectsWorld,
    actor: &str,
    key: &str,
) -> Result<ProjectCode, MemberRejection> {
    let actor = account(world, actor);
    let project = project_with_key(world, key).await;
    regenerate_code_as(world, actor, &project).await
}

async fn join_as(
    world: &ProjectsWorld,
    actor: AccountId,
    organization: OrganizationId,
    code: &str,
) -> Result<OpenedProject, MemberRejection> {
    JoinProjectWithCode::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization, code)
    .await
    .map_err(MemberRejection::from)
}

async fn join(
    world: &mut ProjectsWorld,
    username: &str,
    organization_name: &str,
    code: &str,
) -> Result<OpenedProject, MemberRejection> {
    let actor = account(world, username);
    let organization = organization(world, organization_name);
    join_as(world, actor, organization, code).await
}

#[given(expr = "que el próximo código del proyecto generado es {string}")]
async fn next_project_code(world: &mut ProjectsWorld, code: String) {
    world.codes.queue(project_code(&code));
}

#[when(expr = "{string} consulta el código del proyecto {string}")]
async fn views_code(world: &mut ProjectsWorld, username: String, key: String) {
    let actor = account(world, &username);
    let project = project_with_key(world, &key).await;
    let result = view_code_as(world, actor, &project).await;
    world.project_list = None;
    world.member_list = None;
    world.code_query = Some(result);
}

#[then(expr = "obtiene el código del proyecto {string}")]
async fn got_code(world: &mut ProjectsWorld, code: String) {
    let viewed = world
        .code_query
        .clone()
        .expect("the code was asked for")
        .unwrap();
    assert!(viewed.matches(&project_code(&code)), "got {viewed}");
}

#[then(expr = "obtiene el código del proyecto nuevo {string}")]
async fn got_new_code(world: &mut ProjectsWorld, code: String) {
    let regenerated = world
        .regenerated_code
        .clone()
        .expect("the code was regenerated");
    assert!(
        regenerated.matches(&project_code(&code)),
        "got {regenerated}"
    );
}

/// The code of the project, as it is stored.
#[then(expr = "el código del proyecto {string} es {string}")]
async fn code_is(world: &mut ProjectsWorld, key: String, code: String) {
    let project = project_with_key(world, &key).await;
    assert!(
        project.code().matches(&project_code(&code)),
        "the code is {}",
        project.code()
    );
}

#[given(expr = "que {string} entró en {string} con el código del proyecto {string}")]
async fn joined(world: &mut ProjectsWorld, username: String, organization: String, code: String) {
    join(world, &username, &organization, &code).await.unwrap();
}

#[when(expr = "{string} entra en {string} con el código del proyecto {string}")]
async fn joins(world: &mut ProjectsWorld, username: String, organization: String, code: String) {
    let result = join(world, &username, &organization, &code).await;
    world.joined = Some(result);
}

#[then(expr = "entra en el proyecto {string} con el nombre {string}")]
async fn joined_project(world: &mut ProjectsWorld, key: String, name: String) {
    let joined = world
        .joined
        .clone()
        .expect("someone tried to join")
        .unwrap();
    assert_eq!(joined.project.key().as_str(), key);
    assert_eq!(joined.project.name().as_str(), name);
    assert_eq!(joined.role, Role::Member);
}

#[then(expr = "la entrada se rechaza porque {}")]
async fn join_rejected(world: &mut ProjectsWorld, reason: String) {
    let result = world.joined.clone().expect("someone tried to join");
    assert_eq!(result.map(|_| ()), Err(member_rejection(&reason)));
}

#[then(expr = "{string} no es miembro del proyecto {string} de {string}")]
async fn is_not_member_in(
    world: &mut ProjectsWorld,
    username: String,
    key: String,
    organization_name: String,
) {
    let organization = organization(world, &organization_name);
    let project = find_project(world, organization, &key).await;
    let account = account(world, &username);
    let membership = world
        .projects
        .find_membership(project.id(), account)
        .await
        .unwrap();
    assert_eq!(membership, None);
}

#[then(expr = "se emite un solo evento {string} para {string}")]
async fn one_event_for(world: &mut ProjectsWorld, name: String, username: String) {
    let account = account(world, &username);
    let about = events_named(world, &name)
        .into_iter()
        .filter(|event| match event {
            ProjectEvent::MemberAdded { account_id, .. }
            | ProjectEvent::MemberRoleChanged { account_id, .. }
            | ProjectEvent::MemberRemoved { account_id, .. } => *account_id == account,
            other => panic!("not a member event: {other:?}"),
        })
        .count();
    assert_eq!(about, 1, "{name} events for {username:?}");
}

#[given(expr = "que {string} regeneró el código del proyecto {string}")]
async fn regenerated(world: &mut ProjectsWorld, actor: String, key: String) {
    regenerate_code(world, &actor, &key).await.unwrap();
}

#[when(expr = "{string} regenera el código del proyecto {string}")]
async fn regenerates(world: &mut ProjectsWorld, actor: String, key: String) {
    let result = regenerate_code(world, &actor, &key).await;
    world.regenerated_code = result.clone().ok();
    world.member_operation = Some(result.map(|_| ()));
}

#[when(expr = "{string} y {string} regeneran a la vez el código del proyecto {string}")]
async fn regenerate_at_once(world: &mut ProjectsWorld, one: String, other: String, key: String) {
    let one = account(world, &one);
    let other = account(world, &other);
    let project = project_with_key(world, &key).await;
    // Both read the project before either saves.
    let (first, second) = futures::join!(
        regenerate_code_as(world, one, &project),
        regenerate_code_as(world, other, &project),
    );
    world.simultaneous_member_operations = vec![first.map(|_| ()), second.map(|_| ())];
}

#[when(
    expr = "{string} regenera el código del proyecto {string} mientras {string} entra en {string} con el código del proyecto {string}"
)]
async fn regenerated_while_joining(
    world: &mut ProjectsWorld,
    actor: String,
    key: String,
    username: String,
    organization_name: String,
    code: String,
) {
    let actor = account(world, &actor);
    let joining = account(world, &username);
    let organization = organization(world, &organization_name);
    let project = project_with_key(world, &key).await;
    // Both run at the same time, interleaved at every storage call.
    let world_ref: &ProjectsWorld = world;
    let (regenerated, joined) = futures::join!(
        regenerate_code_as(world_ref, actor, &project),
        join_as(world_ref, joining, organization, &code),
    );
    world.regenerated_code = regenerated.ok();
    world.joined = Some(joined);
}

#[when(
    expr = "{string} expulsa a {string} de {string} mientras {string} entra en {string} con el código del proyecto {string}"
)]
#[allow(clippy::too_many_arguments)]
async fn expelled_while_joining(
    world: &mut ProjectsWorld,
    expelled_by: String,
    username: String,
    organization_name: String,
    joining: String,
    joining_organization: String,
    code: String,
) {
    assert_eq!(username, joining, "the expelled one is the one joining");
    assert_eq!(organization_name, joining_organization);
    let expelled_by = account(world, &expelled_by);
    let expelled = account(world, &username);
    let organization = organization(world, &organization_name);
    // Both run at the same time, interleaved at every storage call; in
    // whichever order, it must not stay in the project.
    let world_ref: &ProjectsWorld = world;
    let (joined, ()) = futures::join!(join_as(world_ref, expelled, organization, &code), async {
        world_ref.organization_access.revoke(expelled, organization);
        react_to_expulsion(world_ref, expelled, organization, expelled_by).await;
    },);
    world.joined = Some(joined);
}

#[when(
    expr = "{string} entra en {string} con el código del proyecto {string} mientras {string} lo añade al proyecto {string} como {}"
)]
#[allow(clippy::too_many_arguments)]
async fn joins_while_added(
    world: &mut ProjectsWorld,
    username: String,
    organization_name: String,
    code: String,
    actor: String,
    key: String,
    role: String,
) {
    let joining = account(world, &username);
    let actor = account(world, &actor);
    let organization = organization(world, &organization_name);
    let project = project_with_key(world, &key).await;
    // Both read the members before either saves.
    let (joined, added) = futures::join!(
        join_as(world, joining, organization, &code),
        add_member_as(world, actor, joining, &project, role_from_text(&role)),
    );
    world.simultaneous_member_operations = vec![joined.map(|_| ()), added];
}

#[when(
    expr = "{string} y {string} entran a la vez en {string} con el código del proyecto {string}"
)]
async fn join_at_once(
    world: &mut ProjectsWorld,
    one: String,
    other: String,
    organization_name: String,
    code: String,
) {
    let one = account(world, &one);
    let other = account(world, &other);
    let organization = organization(world, &organization_name);
    // Both read the members before either saves.
    let (first, second) = futures::join!(
        join_as(world, one, organization, &code),
        join_as(world, other, organization, &code),
    );
    world.simultaneous_member_operations = vec![first.map(|_| ()), second.map(|_| ())];
}

#[then("las dos operaciones se aceptan")]
async fn both_operations_accepted(world: &mut ProjectsWorld) {
    assert!(
        world
            .simultaneous_member_operations
            .iter()
            .all(Result::is_ok),
        "{:?}",
        world.simultaneous_member_operations
    );
}

// E2-4: changing the name, the key and the description.

async fn edit_as(
    world: &ProjectsWorld,
    actor: AccountId,
    project: &Project,
    command: EditProjectCommand,
) -> Result<(), MemberRejection> {
    EditProject::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, project.organization_id(), project.id(), command)
    .await
    .map(|_| ())
    .map_err(MemberRejection::from)
}

async fn edit(
    world: &mut ProjectsWorld,
    username: &str,
    current: &str,
    name: &str,
    key: &str,
    description: &str,
) -> Result<(), MemberRejection> {
    let actor = account(world, username);
    let project = project_with_key(world, current).await;
    let command = EditProjectCommand {
        name: name.to_owned(),
        key: key.to_owned(),
        description: description.to_owned(),
        revision: project.revision(),
    };
    edit_as(world, actor, &project, command).await
}

#[given(
    expr = "que {string} cambió el proyecto {string} a {string} con la clave {string} y la descripción {string}"
)]
async fn edited(
    world: &mut ProjectsWorld,
    username: String,
    current: String,
    name: String,
    key: String,
    description: String,
) {
    edit(world, &username, &current, &name, &key, &description)
        .await
        .unwrap();
}

#[when(
    expr = "{string} cambia el proyecto {string} a {string} con la clave {string} y la descripción {string}"
)]
async fn edits(
    world: &mut ProjectsWorld,
    username: String,
    current: String,
    name: String,
    key: String,
    description: String,
) {
    let result = edit(world, &username, &current, &name, &key, &description).await;
    world.member_operation = Some(result);
}

#[when(expr = "{string} cambia el proyecto {string} con una descripción de {int} caracteres")]
async fn edits_long_description(
    world: &mut ProjectsWorld,
    username: String,
    key: String,
    length: usize,
) {
    let result = edit(world, &username, &key, "Tienda", &key, &"ñ".repeat(length)).await;
    world.member_operation = Some(result);
}

#[when(expr = "{string} cambia el proyecto {string} con la revisión {int}")]
async fn edits_from_revision(
    world: &mut ProjectsWorld,
    username: String,
    key: String,
    revision: u32,
) {
    let actor = account(world, &username);
    let project = project_with_key(world, &key).await;
    let command = EditProjectCommand {
        name: "Otro nombre".to_owned(),
        key,
        description: String::new(),
        revision,
    };
    let result = edit_as(world, actor, &project, command).await;
    world.member_operation = Some(result);
}

#[when(expr = "{string} y {string} cambian a la vez el proyecto {string}")]
async fn edit_at_once(world: &mut ProjectsWorld, one: String, other: String, key: String) {
    let one = account(world, &one);
    let other = account(world, &other);
    let project = project_with_key(world, &key).await;
    let command = |name: &str| EditProjectCommand {
        name: name.to_owned(),
        key: key.clone(),
        description: String::new(),
        revision: project.revision(),
    };
    // Both read the project before either saves.
    let (first, second) = futures::join!(
        edit_as(world, one, &project, command("Uno")),
        edit_as(world, other, &project, command("Dos")),
    );
    world.simultaneous_member_operations = vec![first, second];
}

#[then("la operación se acepta")]
async fn operation_accepted(world: &mut ProjectsWorld) {
    let result = world.member_operation.clone();
    assert_eq!(result.expect("an operation was attempted"), Ok(()));
}

#[then(expr = "el proyecto {string} se llama {string} y su descripción es {string}")]
async fn has_details(world: &mut ProjectsWorld, key: String, name: String, description: String) {
    let project = project_with_key(world, &key).await;
    assert_eq!(project.key().as_str(), key);
    assert_eq!(project.name().as_str(), name);
    assert_eq!(
        project.description().map(|text| text.as_str()),
        Some(description.as_str())
    );
}

#[then(expr = "el proyecto {string} se llama {string} y no tiene descripción")]
async fn has_no_description(world: &mut ProjectsWorld, key: String, name: String) {
    let project = project_with_key(world, &key).await;
    assert_eq!(project.key().as_str(), key);
    assert_eq!(project.name().as_str(), name);
    assert_eq!(project.description(), None);
}

#[then(expr = "el proyecto {string} tiene la clave {string}")]
async fn has_key(world: &mut ProjectsWorld, found_by: String, key: String) {
    let project = project_with_key(world, &found_by).await;
    assert_eq!(project.key().as_str(), key);
}

// E2-3: deleting a project.

async fn delete_as(
    world: &ProjectsWorld,
    actor: AccountId,
    project: &Project,
) -> Result<(), MemberRejection> {
    DeleteProject::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, project.organization_id(), project.id())
    .await
    .map_err(MemberRejection::from)
}

#[when(expr = "{string} borra el proyecto {string}")]
async fn deletes(world: &mut ProjectsWorld, username: String, key: String) {
    let actor = account(world, &username);
    let project = project_with_key(world, &key).await;
    let result = delete_as(world, actor, &project).await;
    world.member_operation = Some(result);
}

#[when(expr = "{string} y {string} borran a la vez el proyecto {string}")]
async fn delete_at_once(world: &mut ProjectsWorld, one: String, other: String, key: String) {
    let one = account(world, &one);
    let other = account(world, &other);
    let project = project_with_key(world, &key).await;
    // Both read the project before either deletes it.
    let (first, second) = futures::join!(
        delete_as(world, one, &project),
        delete_as(world, other, &project),
    );
    world.simultaneous_member_operations = vec![first, second];
}

// ---------------------------------------------------------------------------
// Members whose account is deactivated (E1-10)
// ---------------------------------------------------------------------------

/// What the composition root does when identity's `AccountDeactivated` or
/// `AccountReactivated` arrives.
#[when(expr = "llega otra vez el aviso de la cuenta de {string} en {string}")]
async fn react_to_activation(world: &mut ProjectsWorld, username: String, organization: String) {
    let member = account(world, &username);
    let organization = self::organization(world, &organization);
    CoverDeactivatedMember::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(member, organization)
    .await
    .unwrap();
}

#[when(expr = "{string} desactiva su cuenta, que está en {string}")]
async fn deactivates(world: &mut ProjectsWorld, username: String, organization: String) {
    let member = account(world, &username);
    let id = self::organization(world, &organization);
    world.organization_access.revoke(member, id);
    react_to_activation(world, username, organization).await;
}

#[when(expr = "{string} reactiva su cuenta, que está en {string}")]
async fn reactivates(world: &mut ProjectsWorld, username: String, organization: String) {
    let member = account(world, &username);
    let id = self::organization(world, &organization);
    world.organization_access.reactivate(member, id);
    react_to_activation(world, username, organization).await;
}

#[when(
    expr = "{string} desactiva y reactiva su cuenta, que está en {string}, antes de que llegue el aviso"
)]
async fn comes_back_before_the_notice(
    world: &mut ProjectsWorld,
    username: String,
    organization: String,
) {
    let member = account(world, &username);
    let id = self::organization(world, &organization);
    world.organization_access.revoke(member, id);
    world.organization_access.reactivate(member, id);
}

#[then(expr = "el proyecto {string} todavía guarda a {string} como admin")]
async fn still_stored_as_admin(world: &mut ProjectsWorld, key: String, username: String) {
    has_role(world, username, "admin".to_owned(), key).await;
}
