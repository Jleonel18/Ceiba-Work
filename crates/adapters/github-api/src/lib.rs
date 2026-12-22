//! Asks GitHub what the GitHub plugin needs (E12, D74), through its GraphQL
//! API: one question brings the pull requests with their checks and their
//! reviews. It only reads.

mod answer;
mod query;

use std::fmt;
use std::time::Duration;

use ceiba_github::application::ports::{GitHub, GitHubError, Since};
use ceiba_github::domain::{AccessToken, Activity, RepositoryName};
use serde_json::{Value, json};
use ureq::Agent;

/// The API of github.com.
pub const GITHUB_API: &str = "https://api.github.com";

/// How long one question may take, whatever happens.
const TIMEOUT: Duration = Duration::from_secs(20);

/// The biggest answer that is read.
const MAX_ANSWER_BYTES: u64 = 20 * 1024 * 1024;

/// How many pages of each thing are read at most: the rest is older.
const MAX_PAGES: usize = 20;

/// The address of an API cannot be one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidApi;

/// GitHub, or a GitHub Enterprise Server.
#[derive(Clone)]
pub struct GitHubApi {
    endpoint: String,
    agent: Agent,
}

impl fmt::Debug for GitHubApi {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GitHubApi")
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

impl Default for GitHubApi {
    fn default() -> Self {
        Self::with_endpoint(format!("{GITHUB_API}/graphql"))
    }
}

impl GitHubApi {
    /// The API at that address: `https://api.github.com`, or
    /// `https://<host>/api` of an Enterprise Server.
    pub fn at(address: &str) -> Result<Self, InvalidApi> {
        let address = address.trim_end_matches('/');
        let endpoint = format!("{address}/graphql");
        let uri: ureq::http::Uri = endpoint.parse().map_err(|_| InvalidApi)?;
        let known = matches!(uri.scheme_str(), Some("https" | "http"));
        if !known || uri.host().is_none_or(str::is_empty) || uri.query().is_some() {
            return Err(InvalidApi);
        }
        Ok(Self::with_endpoint(endpoint))
    }

    fn with_endpoint(endpoint: String) -> Self {
        let agent = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            // The token goes to that address and to no other.
            .max_redirects(0)
            // The answers are told apart by their status here.
            .http_status_as_error(false)
            .user_agent("ceiba-work")
            .build()
            .into();
        Self { endpoint, agent }
    }

    async fn ask(&self, token: &AccessToken, question: Value) -> Result<Value, GitHubError> {
        let agent = self.agent.clone();
        let endpoint = self.endpoint.clone();
        let authorization = format!("Bearer {}", token.expose());
        let asked = tokio::task::spawn_blocking(move || {
            let mut response = agent
                .post(&endpoint)
                .header("Authorization", &authorization)
                .header("Content-Type", "application/json")
                .send(question.to_string().as_bytes())
                .map_err(|error| GitHubError::Unreachable(error.to_string()))?;
            let status = response.status().as_u16();
            let headers = response.headers();
            let spent = headers
                .get("x-ratelimit-remaining")
                .is_some_and(|left| left.as_bytes() == b"0")
                || headers.contains_key("retry-after");
            let body = response
                .body_mut()
                .with_config()
                .limit(MAX_ANSWER_BYTES)
                .read_to_vec()
                .map_err(|error| GitHubError::Unreachable(error.to_string()))?;
            Ok((status, spent, body))
        })
        .await
        .map_err(|error| GitHubError::Unreachable(error.to_string()))?;
        let (status, spent, body) = asked?;
        answer::read(status, spent, &body)
    }

    /// Every page of one connection of the repository, up to
    /// [`MAX_PAGES`]. `each` reads the nodes of a page and says whether to
    /// go on. Returns whether nothing was left to read.
    async fn pages(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
        query: &str,
        since: Option<String>,
        path: &str,
        mut each: impl FnMut(&[Value]) -> Result<bool, GitHubError>,
    ) -> Result<bool, GitHubError> {
        let mut after = Value::Null;
        for _ in 0..MAX_PAGES {
            let question = json!({
                "query": query,
                "variables": {
                    "owner": repository.owner(),
                    "name": repository.name(),
                    "after": after,
                    "since": since,
                },
            });
            let data = self.ask(token, question).await?;
            let Some(page) = data.pointer(path).filter(|page| !page.is_null()) else {
                // An empty repository has no main branch.
                return Ok(true);
            };
            let nodes = page["nodes"].as_array().map_or(&[][..], Vec::as_slice);
            let go_on = each(nodes)?;
            if page["pageInfo"]["hasNextPage"] != Value::Bool(true) {
                return Ok(true);
            }
            if !go_on {
                return Ok(false);
            }
            after = page["pageInfo"]["endCursor"].clone();
        }
        Ok(false)
    }
}

impl GitHub for GitHubApi {
    async fn find(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
    ) -> Result<RepositoryName, GitHubError> {
        let question = json!({
            "query": query::REPOSITORY,
            "variables": { "owner": repository.owner(), "name": repository.name() },
        });
        let data = self.ask(token, question).await?;
        data["repository"]["nameWithOwner"]
            .as_str()
            .and_then(RepositoryName::parse)
            .ok_or_else(answer::unreadable)
    }

    async fn activity(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
        since: Since,
    ) -> Result<Activity, GitHubError> {
        let mut activity = Activity::default();
        self.pages(
            repository,
            token,
            query::COMMITS,
            Some(since.commits.to_string()),
            "/repository/defaultBranchRef/target/history",
            |nodes| {
                activity.commits.extend(answer::commits(nodes)?);
                Ok(true)
            },
        )
        .await?;
        activity.all_branches = self
            .pages(
                repository,
                token,
                query::BRANCHES,
                None,
                "/repository/refs",
                |nodes| {
                    for node in nodes {
                        activity.branches.push(answer::branch(node)?);
                    }
                    Ok(true)
                },
            )
            .await?;
        // Those open are asked for every time: their checks change without
        // changing them.
        self.pages(
            repository,
            token,
            query::OPEN_PULLS,
            None,
            "/repository/pullRequests",
            |nodes| {
                for node in nodes {
                    activity.pulls.push(answer::pull(node)?);
                }
                Ok(true)
            },
        )
        .await?;
        // The rest, from the one that changed last: they never change again
        // unless someone does something.
        self.pages(
            repository,
            token,
            query::CLOSED_PULLS,
            None,
            "/repository/pullRequests",
            |nodes| {
                for node in nodes {
                    let pull = answer::pull(node)?;
                    if pull.updated_at < since.pulls {
                        return Ok(false);
                    }
                    // Closed between the two questions: this is the latest.
                    activity.pulls.retain(|open| open.number != pull.number);
                    activity.pulls.push(pull);
                }
                Ok(true)
            },
        )
        .await?;
        Ok(activity)
    }
}
