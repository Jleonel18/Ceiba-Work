//! `/organizations/{org}/administration/projects`: whoever administers the
//! organization sees all its projects and becomes an admin of any of them
//! (E3-4, D104). They are apart from `/organizations/{org}/projects`, which
//! are the projects of the actor.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_projects::application::{BecomeProjectAdmin, ListOrganizationProjects};
use serde::Serialize;

use super::projects::ProjectResponse;
use crate::error::ApiError;
use crate::json::PathParams;
use crate::ports::ProjectPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct OrganizationProjectsResponse {
    projects: Vec<OrganizationProjectResponse>,
}

#[derive(Serialize)]
struct OrganizationProjectResponse {
    project_id: String,
    key: String,
    name: String,
    members: usize,
    /// The accounts of the admins who can act now: empty when the project
    /// needs one.
    admins: Vec<String>,
    /// The role of the actor, `null` when it is not a member.
    role: Option<&'static str>,
}

/// `GET /organizations/{org}/administration/projects`: in the order of the
/// use case, first those without an admin.
pub(crate) async fn list<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
) -> Result<
    (
        [(HeaderName, String); 1],
        Json<OrganizationProjectsResponse>,
    ),
    ApiError,
> {
    let organization = wire::project_organization_id(&organization)?;
    let ports = &*state.ports;
    let projects = ListOrganizationProjects::new(ports.projects(), ports.organization_access())
        .execute(wire::project_actor(actor.account_id), organization)
        .await?;
    let body = OrganizationProjectsResponse {
        projects: projects
            .into_iter()
            .map(|project| OrganizationProjectResponse {
                project_id: wire::id(project.id.as_id()),
                key: project.key.as_str().to_owned(),
                name: project.name.as_str().to_owned(),
                members: project.members,
                admins: project
                    .admins
                    .iter()
                    .map(|admin| wire::id(admin.as_id()))
                    .collect(),
                role: project.role.map(wire::project_role),
            })
            .collect(),
    };
    Ok(([session::no_store()], Json(body)))
}

/// `POST /organizations/{org}/administration/projects/{project}`: the actor
/// becomes an admin of the project. The answer is the project, as when
/// opening it.
pub(crate) async fn become_admin<P: ProjectPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<ProjectResponse>), ApiError> {
    let organization = wire::project_organization_id(&organization)?;
    let project = wire::project_id(&project)?;
    let ports = &*state.ports;
    let opened = BecomeProjectAdmin::new(
        ports.projects(),
        ports.organization_access(),
        ports.project_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(wire::project_actor(actor.account_id), organization, project)
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(opened.into()),
    ))
}
