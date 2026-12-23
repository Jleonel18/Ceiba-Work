//! Reads the answers of GitHub.

use ceiba_github::application::ports::GitHubError;
use ceiba_github::domain::{Branch, Checks, Commit, Pull, PullState, PullStatus, Review};
use ceiba_kernel::Timestamp;
use serde::Deserialize;
use serde_json::Value;

pub(crate) fn unreadable() -> GitHubError {
    GitHubError::Unreachable("the answer of GitHub could not be read".to_owned())
}

/// The data of an answer. `spent` is whether it says that there are no more
/// questions left.
///
/// A token that may not see one field (the checks) still gets the rest,
/// with an error beside it: what came is used.
pub(crate) fn read(status: u16, spent: bool, body: &[u8]) -> Result<Value, GitHubError> {
    match status {
        200 => {}
        401 => return Err(GitHubError::TokenRefused),
        429 => return Err(GitHubError::RateLimited),
        403 if spent => return Err(GitHubError::RateLimited),
        // An organization that does not admit the token, for example.
        403 | 404 => return Err(GitHubError::RepositoryNotFound),
        other => {
            return Err(GitHubError::Unreachable(format!(
                "GitHub answered with status {other}"
            )));
        }
    }
    let mut answer: Value = serde_json::from_slice(body).map_err(|_| unreadable())?;
    if answer
        .pointer("/data/repository")
        .is_some_and(|repository| !repository.is_null())
    {
        return Ok(answer["data"].take());
    }
    let errors = answer["errors"].as_array().map_or(&[][..], Vec::as_slice);
    let is = |kind: &str| errors.iter().any(|error| error["type"] == kind);
    Err(if is("RATE_LIMITED") || is("RATE_LIMIT") {
        GitHubError::RateLimited
    } else if is("NOT_FOUND") || is("FORBIDDEN") {
        GitHubError::RepositoryNotFound
    } else {
        // Their texts do not hold the token: it only goes in a header.
        let message = errors
            .first()
            .and_then(|error| error["message"].as_str())
            .unwrap_or("no data");
        GitHubError::Unreachable(format!("GitHub answered: {message}"))
    })
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommitNode {
    oid: String,
    message: String,
    url: String,
    committed_date: String,
    author: Option<GitActor>,
}

#[derive(Deserialize)]
struct GitActor {
    name: Option<String>,
    user: Option<Actor>,
}

#[derive(Deserialize)]
struct Actor {
    login: String,
}

#[derive(Deserialize)]
struct BranchNode {
    name: String,
    repository: Address,
    target: Option<Target>,
}

#[derive(Deserialize)]
struct Address {
    url: String,
}

#[derive(Deserialize)]
struct Target {
    /// Missing if it is not a commit.
    history: Option<Nodes<CommitNode>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullNode {
    number: u32,
    title: String,
    url: String,
    state: String,
    is_draft: bool,
    head_ref_name: String,
    updated_at: String,
    review_decision: Option<String>,
    author: Option<Actor>,
    recent: Nodes<PullCommit<CommitNode>>,
    latest: Nodes<PullCommit<Checked>>,
}

#[derive(Deserialize)]
struct PullCommit<T> {
    commit: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Checked {
    status_check_rollup: Option<Rollup>,
}

#[derive(Deserialize)]
struct Rollup {
    state: String,
}

/// Only an address of the web may end in a link.
fn address(url: String) -> Result<String, GitHubError> {
    let is_web = url.starts_with("https://") || url.starts_with("http://");
    is_web.then_some(url).ok_or_else(unreadable)
}

fn instant(text: &str) -> Result<Timestamp, GitHubError> {
    Timestamp::parse_rfc3339(text).map_err(|_| unreadable())
}

fn node<'a, T: Deserialize<'a>>(value: &'a Value) -> Result<T, GitHubError> {
    T::deserialize(value).map_err(|_| unreadable())
}

fn commit(node: CommitNode) -> Result<Commit, GitHubError> {
    let author = node
        .author
        .and_then(|author| author.user.map(|user| user.login).or(author.name));
    Ok(Commit {
        sha: node.oid,
        message: node.message,
        url: address(node.url)?,
        author,
        committed_at: instant(&node.committed_date)?,
    })
}

pub(crate) fn commits(nodes: &[Value]) -> Result<Vec<Commit>, GitHubError> {
    nodes.iter().map(|value| commit(node(value)?)).collect()
}

pub(crate) fn branch(value: &Value) -> Result<Branch, GitHubError> {
    let BranchNode {
        name,
        repository,
        target,
    } = node(value)?;
    let commits = target.and_then(|target| target.history);
    let commits = commits.map_or_else(Vec::new, |history| history.nodes);
    Ok(Branch {
        url: format!("{}/tree/{}", address(repository.url)?, encoded(&name)),
        name,
        commits: commits.into_iter().map(commit).collect::<Result<_, _>>()?,
    })
}

/// The name of a branch in an address: `#` and `%` may be in it.
fn encoded(name: &str) -> String {
    let mut text = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            text.push(char::from(byte));
        } else {
            text.push_str(&format!("%{byte:02X}"));
        }
    }
    text
}

pub(crate) fn pull(value: &Value) -> Result<Pull, GitHubError> {
    let pull: PullNode = node(value)?;
    let state = match pull.state.as_str() {
        "MERGED" => PullState::Merged,
        "CLOSED" => PullState::Closed,
        "OPEN" if pull.is_draft => PullState::Draft,
        "OPEN" => PullState::Open,
        _ => return Err(unreadable()),
    };
    let rollup = pull.latest.nodes.into_iter().next();
    let rollup = rollup.and_then(|latest| latest.commit.status_check_rollup);
    let checks = rollup.and_then(|rollup| match rollup.state.as_str() {
        "SUCCESS" => Some(Checks::Success),
        "FAILURE" | "ERROR" => Some(Checks::Failure),
        "PENDING" | "EXPECTED" => Some(Checks::Pending),
        _ => None,
    });
    let review = match pull.review_decision.as_deref() {
        Some("APPROVED") => Some(Review::Approved),
        Some("CHANGES_REQUESTED") => Some(Review::ChangesRequested),
        Some("REVIEW_REQUIRED") => Some(Review::Required),
        _ => None,
    };
    let commits = pull.recent.nodes.into_iter();
    Ok(Pull {
        number: pull.number,
        title: pull.title,
        branch: pull.head_ref_name,
        url: address(pull.url)?,
        author: pull.author.map(|author| author.login),
        updated_at: instant(&pull.updated_at)?,
        status: PullStatus {
            state,
            checks,
            review,
        },
        commits: commits
            .map(|node| commit(node.commit))
            .collect::<Result<_, _>>()?,
    })
}
