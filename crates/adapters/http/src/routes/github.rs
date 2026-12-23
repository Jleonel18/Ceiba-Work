//! The GitHub plugin (E12, D74): the repositories of a project
//! (`/organizations/{org}/projects/{project}/github`), for its admins, and
//! what names an issue (`.../issues/{issue}/github`), for whoever sees it.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_github::application::{
    ConnectRepository, DisconnectRepository, IssueGitHub, LinkedItem, ListRepositories,
    ProjectRepositories, SyncDue, SyncNow, ViewIssueGitHub,
};
use ceiba_github::domain::{
    AccountId, Checks, IssueId, LinkKind, OrganizationId, Problem, ProjectId, Repository,
    RepositoryId, Review,
};
use ceiba_kernel::Id;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::error_mapping;
use crate::json::{JsonBody, PathParams};
use crate::ports::GitHubPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

type NoStore = [(HeaderName, String); 1];

#[derive(Serialize)]
pub(crate) struct RepositoriesResponse {
    /// Whether the project uses the plugin.
    on: bool,
    /// Whether the installation has a key to seal a token with: without it
    /// no repository can be connected.
    can_connect: bool,
    repositories: Vec<RepositoryResponse>,
}

/// Never the token, not even sealed.
#[derive(Serialize)]
pub(crate) struct RepositoryResponse {
    id: String,
    /// `owner/name`.
    name: String,
    /// `null` until GitHub answers for the first time.
    synced_at: Option<String>,
    /// Why the last time did not work: `token_refused`,
    /// `repository_not_found`, `rate_limited`, `unreachable` or
    /// `token_unreadable`.
    problem: Option<&'static str>,
}

impl From<Repository> for RepositoryResponse {
    fn from(repository: Repository) -> Self {
        Self {
            id: wire::id(repository.id.as_id()),
            name: repository.name.to_string(),
            synced_at: repository.synced_at.map(wire::instant),
            problem: repository.problem.map(Problem::id),
        }
    }
}

type Place = (AccountId, OrganizationId, ProjectId);

fn place(organization: &str, project: &str, actor: &Actor) -> Result<Place, ApiError> {
    Ok((
        AccountId::new(actor.account_id.as_id()),
        OrganizationId::new(wire::organization_id(organization)?.as_id()),
        ProjectId::new(wire::project_id(project)?.as_id()),
    ))
}

fn repository_id(text: &str) -> Result<RepositoryId, ApiError> {
    text.parse::<Id>()
        .map(RepositoryId::new)
        .map_err(|_| error_mapping::repository_not_connected())
}

/// `GET /organizations/{org}/projects/{project}/github`.
pub(crate) async fn list<P: GitHubPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<(NoStore, Json<RepositoriesResponse>), ApiError> {
    let (actor, organization, project) = place(&organization, &project, &actor)?;
    let ports = &*state.ports;
    let answer = ListRepositories {
        repositories: ports.repositories(),
        core: ports.github_core(),
        vault: ports.vault(),
    }
    .execute(actor, organization, project)
    .await?;
    let response = match answer {
        ProjectRepositories::Off { repositories } => RepositoriesResponse {
            on: false,
            can_connect: false,
            repositories: repositories.into_iter().map(Into::into).collect(),
        },
        ProjectRepositories::On {
            can_connect,
            repositories,
        } => RepositoriesResponse {
            on: true,
            can_connect,
            repositories: repositories.into_iter().map(Into::into).collect(),
        },
    };
    Ok(([session::no_store()], Json(response)))
}

/// It has no `Debug`: it holds the token.
#[derive(Deserialize)]
pub(crate) struct ConnectRequest {
    /// `owner/name`, or the address of the repository.
    name: String,
    token: String,
}

/// `POST /organizations/{org}/projects/{project}/github`: connects it, or
/// changes its token if it already is.
pub(crate) async fn connect<P: GitHubPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<ConnectRequest>,
) -> Result<(StatusCode, NoStore, Json<RepositoryResponse>), ApiError> {
    let (actor, organization, project) = place(&organization, &project, &actor)?;
    let ports = &*state.ports;
    let repository = ConnectRepository {
        repositories: ports.repositories(),
        core: ports.github_core(),
        github: ports.github(),
        vault: ports.vault(),
        clock: ports.clock(),
        ids: ports.ids(),
    }
    .execute(actor, organization, project, &request.name, &request.token)
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(repository.into()),
    ))
}

/// `DELETE /organizations/{org}/projects/{project}/github/{repository}`.
pub(crate) async fn disconnect<P: GitHubPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, repository)): PathParams<(String, String, String)>,
) -> Result<(StatusCode, NoStore), ApiError> {
    let (actor, organization, project) = place(&organization, &project, &actor)?;
    let repository = repository_id(&repository)?;
    let ports = &*state.ports;
    DisconnectRepository {
        repositories: ports.repositories(),
        core: ports.github_core(),
        clock: ports.clock(),
        ids: ports.ids(),
    }
    .execute(actor, organization, project, repository)
    .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}

/// `POST /organizations/{org}/projects/{project}/github/{repository}/sync`:
/// asks GitHub now, and answers when it is done. What goes wrong with
/// GitHub is not an error of the request but the `problem` of the answer.
pub(crate) async fn sync<P: GitHubPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, repository)): PathParams<(String, String, String)>,
) -> Result<(NoStore, Json<RepositoryResponse>), ApiError> {
    let (actor, organization, project) = place(&organization, &project, &actor)?;
    let repository = repository_id(&repository)?;
    let ports = &*state.ports;
    let repository = SyncNow(SyncDue {
        repositories: ports.repositories(),
        core: ports.github_core(),
        github: ports.github(),
        vault: ports.vault(),
        clock: ports.clock(),
        every: ports.github_every(),
    })
    .execute(actor, organization, project, repository)
    .await?;
    Ok(([session::no_store()], Json(repository.into())))
}

#[derive(Serialize)]
pub(crate) struct IssueGitHubResponse {
    /// Whether there is anything to say: the organization uses the plugin
    /// and the project is connected with some repository.
    on: bool,
    /// The pull requests, the branches and the commits, the newest of each
    /// first.
    items: Vec<ItemResponse>,
}

#[derive(Serialize)]
struct ItemResponse {
    /// `pull`, `branch` or `commit`.
    kind: &'static str,
    repository: String,
    /// The number of a pull request, the name of a branch, the hash of a
    /// commit.
    id: String,
    title: String,
    url: String,
    author: Option<String>,
    updated_at: Option<String>,
    /// Only of a pull request: `draft`, `open`, `merged` or `closed`.
    state: Option<&'static str>,
    /// `pending`, `success` or `failure`, if it has any.
    checks: Option<&'static str>,
    /// `required`, `approved` or `changes_requested`, if any is asked for.
    review: Option<&'static str>,
}

impl From<LinkedItem> for ItemResponse {
    fn from(LinkedItem { repository, link }: LinkedItem) -> Self {
        let status = match link.kind {
            LinkKind::Pull(status) => Some(status),
            LinkKind::Branch | LinkKind::Commit => None,
        };
        Self {
            kind: link.kind.id(),
            repository: repository.to_string(),
            id: link.external_id,
            title: link.title,
            url: link.url,
            author: link.author,
            updated_at: link.updated_at.map(wire::instant),
            state: status.map(|status| status.state.id()),
            checks: status.and_then(|status| status.checks).map(Checks::id),
            review: status.and_then(|status| status.review).map(Review::id),
        }
    }
}

/// `GET /organizations/{org}/projects/{project}/issues/{issue}/github`.
pub(crate) async fn of_issue<P: GitHubPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
) -> Result<(NoStore, Json<IssueGitHubResponse>), ApiError> {
    let (actor, organization, project) = place(&organization, &project, &actor)?;
    let issue = IssueId::new(wire::issue_id(&issue)?.as_id());
    let ports = &*state.ports;
    let answer = ViewIssueGitHub {
        repositories: ports.repositories(),
        core: ports.github_core(),
    }
    .execute(actor, organization, project, issue)
    .await?;
    let (on, items) = match answer {
        IssueGitHub::Off => (false, Vec::new()),
        IssueGitHub::On(items) => (true, items),
    };
    let items = items.into_iter().map(Into::into).collect();
    Ok((
        [session::no_store()],
        Json(IssueGitHubResponse { on, items }),
    ))
}
