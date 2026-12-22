//! How a repository of GitHub and what names an issue are read from their
//! rows, shared by both engines (E12-1, E12-2).

use ceiba_github::application::ports::StorageError;
use ceiba_github::domain::{
    AccountId, Checks, Link, LinkKind, OrganizationId, Problem, ProjectId, PullState, PullStatus,
    Repository, RepositoryId, RepositoryName, Review, SealedToken,
};
use ceiba_kernel::{Id, Timestamp};

use crate::error::github_storage_error;

/// The columns of a repository, as read; the identifiers as text.
pub(crate) struct RepositoryColumns {
    pub id: String,
    pub organization_id: String,
    pub project_id: String,
    pub name: String,
    pub token: String,
    pub connected_by: String,
    pub connected_at: Option<Timestamp>,
    pub synced_at: Option<Timestamp>,
    pub problem: Option<String>,
}

fn invalid(what: &str, text: &str) -> StorageError {
    github_storage_error(format!("stored {what} {text:?} is not valid"))
}

/// What a column names, if it has anything.
fn named<T>(
    what: &str,
    text: Option<String>,
    from_id: impl Fn(&str) -> Option<T>,
) -> Result<Option<T>, StorageError> {
    text.map(|text| from_id(&text).ok_or_else(|| invalid(what, &text)))
        .transpose()
}

pub(crate) fn repository_from_columns(
    columns: RepositoryColumns,
) -> Result<Repository, StorageError> {
    let id = |text: &str| text.parse::<Id>().map_err(|_| invalid("identifier", text));
    Ok(Repository {
        id: RepositoryId::new(id(&columns.id)?),
        organization_id: OrganizationId::new(id(&columns.organization_id)?),
        project_id: ProjectId::new(id(&columns.project_id)?),
        name: RepositoryName::parse(&columns.name)
            .ok_or_else(|| invalid("repository", &columns.name))?,
        token: SealedToken::from_text(columns.token),
        connected_by: AccountId::new(id(&columns.connected_by)?),
        connected_at: columns
            .connected_at
            .ok_or_else(|| invalid("connected_at", ""))?,
        synced_at: columns.synced_at,
        problem: named("problem", columns.problem, Problem::from_id)?,
    })
}

/// The columns of a link, as read.
pub(crate) struct LinkColumns {
    pub kind: String,
    pub external_id: String,
    pub issue_number: i64,
    pub title: String,
    pub url: String,
    pub author: Option<String>,
    pub updated_at: Option<Timestamp>,
    pub state: Option<String>,
    pub checks: Option<String>,
    pub review: Option<String>,
}

pub(crate) fn link_from_columns(columns: LinkColumns) -> Result<Link, StorageError> {
    let kind = match columns.kind.as_str() {
        "branch" => LinkKind::Branch,
        "commit" => LinkKind::Commit,
        "pull" => LinkKind::Pull(PullStatus {
            state: named("state", columns.state, PullState::from_id)?
                .ok_or_else(|| invalid("state", ""))?,
            checks: named("checks", columns.checks, Checks::from_id)?,
            review: named("review", columns.review, Review::from_id)?,
        }),
        other => return Err(invalid("kind", other)),
    };
    Ok(Link {
        kind,
        external_id: columns.external_id,
        issue_number: u32::try_from(columns.issue_number)
            .map_err(|_| invalid("number", &columns.issue_number.to_string()))?,
        title: columns.title,
        url: columns.url,
        author: columns.author,
        updated_at: columns.updated_at,
    })
}

type Names = (
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);

/// The columns that only a pull request has: `state`, `checks` and `review`.
pub(crate) fn pull_columns(kind: LinkKind) -> Names {
    match kind {
        LinkKind::Pull(status) => (
            Some(status.state.id()),
            status.checks.map(Checks::id),
            status.review.map(Review::id),
        ),
        LinkKind::Branch | LinkKind::Commit => (None, None, None),
    }
}
