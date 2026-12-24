//! `/organizations/{org}/projects`: creating and opening projects,
//! managing their members and joining them with their code (E2-1, E2-2,
//! E3-1, E3-2, E3-5; D30, D33), and changing and deleting them (E2-3, E2-4;
//! D68).
//!
//! The project and the account go by identifier in the path, which is what
//! the use cases receive. Only opening a project takes its key too, the
//! current one or one it had (E2-4, D68), so an old link still works.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_projects::application::{
    AddProjectMember, ChangeProjectMemberRole, ChangeProjectRules, ChangeProjectRulesCommand,
    CreateProject, CreateProjectCommand, DeleteProject, EditProject, EditProjectCommand,
    JoinProjectWithCode, ListMyProjects, ListProjectMembers, OpenProject, OpenedProject,
    RegenerateProjectCode, RemoveProjectMember, ViewProjectCode,
};
use ceiba_projects::domain::ProjectRules;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::ProjectPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Deserialize)]
pub(crate) struct CreateRequest {
    name: String,
    key: String,
    /// Read as text so that an unknown template is `template_not_available`
    /// (422), not a malformed body.
    template: String,
    /// The language the creator uses the interface in, `es` or `en`: the
    /// initial statuses are named in it (D37). Spanish when missing; read
    /// as text so that another value is `unknown_language` (422).
    #[serde(default)]
    language: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct CreatedResponse {
    project_id: String,
    key: String,
}

/// `POST /organizations/{org}/projects`: the actor creates a project and
/// becomes its admin.
pub(crate) async fn create<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<CreateRequest>,
) -> Result<(StatusCode, Json<CreatedResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let template = wire::parse_project_template(&request.template)?;
    let language = wire::parse_language(request.language.as_deref())?;
    let ports = &*state.ports;
    let project = CreateProject::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
        ports.project_codes(),
    )
    .execute(
        wire::project_actor(actor.account_id),
        organization,
        CreateProjectCommand {
            name: request.name,
            key: request.key,
            template,
            language,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedResponse {
            project_id: wire::id(project.id().as_id()),
            key: project.key().as_str().to_owned(),
        }),
    ))
}

#[derive(Serialize)]
pub(crate) struct ProjectsResponse {
    projects: Vec<ProjectSummaryResponse>,
}

#[derive(Serialize)]
pub(crate) struct ProjectSummaryResponse {
    project_id: String,
    key: String,
    name: String,
    role: &'static str,
}

/// `GET /organizations/{org}/projects`: the projects of the actor, ordered
/// by key. The use case already sorts them; the order is a matter of
/// presentation, so it is fixed here too and does not depend on it.
pub(crate) async fn list<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
) -> Result<([(HeaderName, String); 1], Json<ProjectsResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let ports = &*state.ports;
    let mut summaries = ListMyProjects::new(ports.projects(), ports.organization_access())
        .execute(wire::project_actor(actor.account_id), organization)
        .await?;
    summaries.sort_by(|one, other| one.key.as_str().cmp(other.key.as_str()));
    let body = ProjectsResponse {
        projects: summaries
            .into_iter()
            .map(|summary| ProjectSummaryResponse {
                project_id: wire::id(summary.id.as_id()),
                key: summary.key.as_str().to_owned(),
                name: summary.name.as_str().to_owned(),
                role: wire::project_role(summary.role),
            })
            .collect(),
    };
    Ok(([session::no_store()], Json(body)))
}

#[derive(Serialize)]
pub(crate) struct ProjectResponse {
    project_id: String,
    key: String,
    name: String,
    /// `null` when it has none.
    description: Option<String>,
    template: &'static str,
    role: &'static str,
    /// What its admins decided about how it works (E2-6).
    rules: RulesResponse,
    /// To send back when changing the project (E2-4, E2-6).
    revision: u32,
}

#[derive(Serialize)]
struct RulesResponse {
    parallel_sprints: bool,
    delete_with_subtasks: bool,
    release_with_open_issues: bool,
}

impl From<OpenedProject> for ProjectResponse {
    fn from(opened: OpenedProject) -> Self {
        let project = opened.project;
        Self {
            project_id: wire::id(project.id().as_id()),
            key: project.key().as_str().to_owned(),
            name: project.name().as_str().to_owned(),
            description: project
                .description()
                .map(|description| description.as_str().to_owned()),
            template: wire::project_template(project.template()),
            role: wire::project_role(opened.role),
            rules: RulesResponse {
                parallel_sprints: project.rules().parallel_sprints,
                delete_with_subtasks: project.rules().delete_with_subtasks,
                release_with_open_issues: project.rules().release_with_open_issues,
            },
            revision: project.revision(),
        }
    }
}

/// `GET /organizations/{org}/projects/{project}`: by its identifier, or by
/// its key or one it had (E2-4).
pub(crate) async fn open<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<([(HeaderName, String); 1], Json<ProjectResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let ports = &*state.ports;
    let actor = wire::project_actor(actor.account_id);
    let open = OpenProject::new(ports.projects(), ports.organization_access());
    // A key has ten characters at most, so none reads as an identifier.
    let opened = match wire::project_id(&project) {
        Ok(project) => open.execute_by_id(actor, organization, project).await?,
        Err(_) => open.execute(actor, organization, &project).await?,
    };
    Ok(([session::no_store()], Json(opened.into())))
}

#[derive(Deserialize)]
pub(crate) struct EditRequest {
    name: String,
    key: String,
    /// `null`, missing or empty: without a description.
    #[serde(default)]
    description: Option<String>,
    /// The one of the project as it was read.
    revision: u32,
}

/// `PUT /organizations/{org}/projects/{project}`: an admin of the project
/// changes its name, its key and its description (E2-4). Answers the
/// project as it is now.
pub(crate) async fn edit<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<EditRequest>,
) -> Result<([(HeaderName, String); 1], Json<ProjectResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let ports = &*state.ports;
    let edited = EditProject::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        wire::project_actor(actor.account_id),
        organization,
        project,
        EditProjectCommand {
            name: request.name,
            key: request.key,
            description: request.description.unwrap_or_default(),
            revision: request.revision,
        },
    )
    .await?;
    Ok(([session::no_store()], Json(edited.into())))
}

/// The three rules together: one missing is a malformed body, never one
/// left as it was by mistake.
#[derive(Deserialize)]
pub(crate) struct RulesRequest {
    parallel_sprints: bool,
    delete_with_subtasks: bool,
    release_with_open_issues: bool,
    /// The one of the project as it was read.
    revision: u32,
}

/// `PUT /organizations/{org}/projects/{project}/rules`: an admin of the
/// project decides its rules (E2-6, D86). Answers the project as it is now.
pub(crate) async fn change_rules<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<RulesRequest>,
) -> Result<([(HeaderName, String); 1], Json<ProjectResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let ports = &*state.ports;
    let changed = ChangeProjectRules::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        wire::project_actor(actor.account_id),
        organization,
        project,
        ChangeProjectRulesCommand {
            rules: ProjectRules {
                parallel_sprints: request.parallel_sprints,
                delete_with_subtasks: request.delete_with_subtasks,
                release_with_open_issues: request.release_with_open_issues,
            },
            revision: request.revision,
        },
    )
    .await?;
    Ok(([session::no_store()], Json(changed.into())))
}

/// `DELETE /organizations/{org}/projects/{project}`: an admin of the
/// project deletes it (E2-3).
pub(crate) async fn delete<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let ports = &*state.ports;
    DeleteProject::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(wire::project_actor(actor.account_id), organization, project)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub(crate) struct MembersResponse {
    members: Vec<MemberResponse>,
}

#[derive(Serialize)]
pub(crate) struct MemberResponse {
    account_id: String,
    role: &'static str,
}

/// `GET /organizations/{org}/projects/{project}/members`.
pub(crate) async fn list_members<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<([(HeaderName, String); 1], Json<MembersResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let ports = &*state.ports;
    let members = ListProjectMembers::new(ports.projects(), ports.organization_access())
        .execute(wire::project_actor(actor.account_id), organization, project)
        .await?;
    let body = MembersResponse {
        members: members
            .into_iter()
            .map(|member| MemberResponse {
                account_id: wire::id(member.account_id.as_id()),
                role: wire::project_role(member.role),
            })
            .collect(),
    };
    Ok(([session::no_store()], Json(body)))
}

#[derive(Deserialize)]
pub(crate) struct AddMemberRequest {
    account_id: String,
    /// Read as text so that an unknown role is `unknown_project_role` (422).
    role: String,
}

/// `POST /organizations/{org}/projects/{project}/members`.
pub(crate) async fn add_member<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<AddMemberRequest>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    // An identifier that is not a UUID is a malformed body, like a wrong
    // type.
    let account = request
        .account_id
        .parse()
        .map(ceiba_projects::domain::AccountId::new)
        .map_err(|_| ApiError::malformed_request())?;
    let role = wire::parse_project_role(&request.role)?;
    let ports = &*state.ports;
    AddProjectMember::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        wire::project_actor(actor.account_id),
        organization,
        project,
        account,
        role,
    )
    .await?;
    Ok(StatusCode::CREATED)
}

#[derive(Deserialize)]
pub(crate) struct ChangeRoleRequest {
    role: String,
}

/// `PUT /organizations/{org}/projects/{project}/members/{account}`.
pub(crate) async fn change_member_role<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, account)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<ChangeRoleRequest>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let account = wire::member_account_id(&account)?;
    let role = wire::parse_project_role(&request.role)?;
    let ports = &*state.ports;
    ChangeProjectMemberRole::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        wire::project_actor(actor.account_id),
        organization,
        project,
        account,
        role,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /organizations/{org}/projects/{project}/members/{account}`.
pub(crate) async fn remove_member<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, account)): PathParams<(String, String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let account = wire::member_account_id(&account)?;
    let ports = &*state.ports;
    RemoveProjectMember::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        wire::project_actor(actor.account_id),
        organization,
        project,
        account,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub(crate) struct CodeResponse {
    /// As it is shared: `H4NP-7WQC-3MXE`.
    code: String,
}

/// `GET /organizations/{org}/projects/{project}/code`: an admin of the
/// project reads its code to share it (E3-5).
pub(crate) async fn view_code<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<([(HeaderName, String); 1], Json<CodeResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let ports = &*state.ports;
    let code = ViewProjectCode::new(ports.projects(), ports.organization_access())
        .execute(wire::project_actor(actor.account_id), organization, project)
        .await?;
    Ok((
        [session::no_store()],
        Json(CodeResponse {
            code: code.to_string(),
        }),
    ))
}

/// `POST /organizations/{org}/projects/{project}/code`: an admin of the
/// project regenerates its code and gets the new one (E3-5).
pub(crate) async fn regenerate_code<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<([(HeaderName, String); 1], Json<CodeResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let ports = &*state.ports;
    let code = RegenerateProjectCode::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
        ports.project_codes(),
    )
    .execute(wire::project_actor(actor.account_id), organization, project)
    .await?;
    Ok((
        [session::no_store()],
        Json(CodeResponse {
            code: code.to_string(),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct JoinRequest {
    /// As the person typed it: any case, with or without the hyphens.
    code: String,
}

/// `POST /organizations/{org}/projects/join`: a member of the organization
/// joins one of its projects with the project's code, as `member` (E3-5).
/// The answer is the project, as when opening it.
pub(crate) async fn join<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<JoinRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<ProjectResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let ports = &*state.ports;
    let joined = JoinProjectWithCode::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        wire::project_actor(actor.account_id),
        organization,
        &request.code,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(joined.into()),
    ))
}
