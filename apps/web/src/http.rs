//! The `Gateway` adapter of the web: the API on the same origin (D27, D30).
//!
//! The session travels in its `HttpOnly` cookie, which the browser sends on
//! its own to the same origin; the page never sees it.

use ceiba_ui::gateway::{
    Gateway, GatewayError, Me, MyOrganization, NewProject, OpenedProject, OrganizationId,
    ProjectId, ProjectRole, ProjectSummary, ProjectTemplate,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestCredentials, RequestInit, Response};

const API: &str = "/api/v1";

/// The calls of the interface, over HTTP.
#[derive(Debug, Clone, Copy, Default)]
pub struct HttpGateway;

#[derive(Deserialize)]
struct ErrorBody {
    error: ErrorCode,
}

#[derive(Deserialize)]
struct ErrorCode {
    code: String,
}

#[derive(Serialize)]
struct LogInBody<'a> {
    username: &'a str,
    password: &'a str,
}

#[derive(Deserialize)]
struct MeBody {
    username: String,
    organizations: Vec<OrganizationBody>,
}

#[derive(Deserialize)]
struct OrganizationBody {
    id: String,
    name: String,
    expelled: bool,
}

#[derive(Deserialize)]
struct ProjectsBody {
    projects: Vec<ProjectBody>,
}

#[derive(Deserialize)]
struct ProjectBody {
    project_id: String,
    key: String,
    name: String,
    role: String,
}

#[derive(Serialize)]
struct CreateBody<'a> {
    name: &'a str,
    key: &'a str,
    template: &'static str,
}

#[derive(Deserialize)]
struct CreatedBody {
    project_id: String,
}

#[derive(Serialize)]
struct JoinBody<'a> {
    code: &'a str,
}

/// An answer the interface cannot read: as if the server had failed.
fn unreadable() -> GatewayError {
    GatewayError::Code("unreadable_response".to_owned())
}

fn role(role: &str) -> Result<ProjectRole, GatewayError> {
    match role {
        "admin" => Ok(ProjectRole::Admin),
        "member" => Ok(ProjectRole::Member),
        "read_only" => Ok(ProjectRole::ReadOnly),
        _ => Err(unreadable()),
    }
}

impl ProjectBody {
    fn summary(self) -> Result<ProjectSummary, GatewayError> {
        Ok(ProjectSummary {
            role: role(&self.role)?,
            id: ProjectId(self.project_id),
            key: self.key,
            name: self.name,
        })
    }

    fn opened(self) -> Result<OpenedProject, GatewayError> {
        Ok(OpenedProject {
            role: role(&self.role)?,
            id: ProjectId(self.project_id),
            key: self.key,
            name: self.name,
        })
    }
}

/// Sends one request and answers the body of a successful response, or the
/// error code of a failed one.
async fn send(method: &str, path: &str, body: Option<String>) -> Result<String, GatewayError> {
    let window = web_sys::window().ok_or(GatewayError::Unreachable)?;
    let init = RequestInit::new();
    init.set_method(method);
    init.set_credentials(RequestCredentials::SameOrigin);
    if let Some(body) = &body {
        init.set_body(&body.into());
    }
    let request = Request::new_with_str_and_init(&format!("{API}{path}"), &init)
        .map_err(|_| GatewayError::Unreachable)?;
    if body.is_some() {
        request
            .headers()
            .set("content-type", "application/json")
            .map_err(|_| GatewayError::Unreachable)?;
    }
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| GatewayError::Unreachable)?;
    let response: Response = response.dyn_into().map_err(|_| GatewayError::Unreachable)?;
    let text = match response.text() {
        Ok(promise) => JsFuture::from(promise)
            .await
            .ok()
            .and_then(|text| text.as_string())
            .unwrap_or_default(),
        Err(_) => String::new(),
    };
    if response.ok() {
        return Ok(text);
    }
    match serde_json::from_str::<ErrorBody>(&text) {
        Ok(body) => Err(GatewayError::Code(body.error.code)),
        Err(_) => Err(unreadable()),
    }
}

fn read<T: DeserializeOwned>(text: &str) -> Result<T, GatewayError> {
    serde_json::from_str(text).map_err(|_| unreadable())
}

fn write<T: Serialize>(body: &T) -> Result<String, GatewayError> {
    serde_json::to_string(body).map_err(|_| unreadable())
}

fn template(template: ProjectTemplate) -> &'static str {
    match template {
        ProjectTemplate::Scrum => "scrum",
    }
}

impl Gateway for HttpGateway {
    async fn log_in(&self, username: &str, password: &str) -> Result<(), GatewayError> {
        let body = write(&LogInBody { username, password })?;
        send("POST", "/sessions", Some(body)).await.map(|_| ())
    }

    async fn me(&self) -> Result<Me, GatewayError> {
        let body: MeBody = read(&send("GET", "/me", None).await?)?;
        Ok(Me {
            username: body.username,
            organizations: body
                .organizations
                .into_iter()
                .map(|organization| MyOrganization {
                    id: OrganizationId(organization.id),
                    name: organization.name,
                    expelled: organization.expelled,
                })
                .collect(),
        })
    }

    async fn list_projects(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<ProjectSummary>, GatewayError> {
        let path = format!("/organizations/{}/projects", organization.0);
        let body: ProjectsBody = read(&send("GET", &path, None).await?)?;
        body.projects
            .into_iter()
            .map(ProjectBody::summary)
            .collect()
    }

    async fn open_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<OpenedProject, GatewayError> {
        let path = format!("/organizations/{}/projects/{}", organization.0, project.0);
        let body: ProjectBody = read(&send("GET", &path, None).await?)?;
        body.opened()
    }

    async fn create_project(
        &self,
        organization: &OrganizationId,
        project: &NewProject,
    ) -> Result<ProjectId, GatewayError> {
        let path = format!("/organizations/{}/projects", organization.0);
        let body = write(&CreateBody {
            name: &project.name,
            key: &project.key,
            template: template(project.template),
        })?;
        let created: CreatedBody = read(&send("POST", &path, Some(body)).await?)?;
        Ok(ProjectId(created.project_id))
    }

    async fn join_project(
        &self,
        organization: &OrganizationId,
        code: &str,
    ) -> Result<OpenedProject, GatewayError> {
        let path = format!("/organizations/{}/projects/join", organization.0);
        let body = write(&JoinBody { code })?;
        let joined: ProjectBody = read(&send("POST", &path, Some(body)).await?)?;
        joined.opened()
    }
}
