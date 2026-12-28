//! The questions and answers of the GitHub plugin.

use ceiba_github::application::ports::{GitHub, GitHubError, Since};
use ceiba_github::domain::{
    AccessToken, Activity, Branch, Checks, Commit, Pull, PullState, PullStatus, RepositoryName,
    Review,
};
use ceiba_kernel::Timestamp;
use serde::{Deserialize, Serialize};

use super::UNREADABLE;

/// One thing asked of GitHub. It holds the token: it has no `Debug`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub(crate) enum GitHubQuestion {
    Find {
        repository: String,
        token: String,
    },
    Activity {
        repository: String,
        token: String,
        since_commits: String,
        since_pulls: String,
    },
}

impl GitHubQuestion {
    pub(crate) fn find(repository: &RepositoryName, token: &AccessToken) -> Self {
        Self::Find {
            repository: repository.to_string(),
            token: token.expose().to_owned(),
        }
    }

    pub(crate) fn activity(repository: &RepositoryName, token: &AccessToken, since: Since) -> Self {
        Self::Activity {
            repository: repository.to_string(),
            token: token.expose().to_owned(),
            since_commits: since.commits.to_string(),
            since_pulls: since.pulls.to_string(),
        }
    }

    /// Asks it of `github`. `None` if the question cannot be one.
    pub(crate) async fn ask(self, github: &impl GitHub) -> Option<GitHubAnswer> {
        let answer = match self {
            Self::Find { repository, token } => {
                let (repository, token) = (name(&repository)?, AccessToken::new(&token)?);
                github
                    .find(&repository, &token)
                    .await
                    .map(|found| GitHubAnswer::Found {
                        repository: found.to_string(),
                    })
            }
            Self::Activity {
                repository,
                token,
                since_commits,
                since_pulls,
            } => {
                let (repository, token) = (name(&repository)?, AccessToken::new(&token)?);
                let since = Since {
                    commits: Timestamp::parse_rfc3339(&since_commits).ok()?,
                    pulls: Timestamp::parse_rfc3339(&since_pulls).ok()?,
                };
                github
                    .activity(&repository, &token, since)
                    .await
                    .map(|activity| GitHubAnswer::Activity {
                        activity: activity.into(),
                    })
            }
        };
        Some(answer.unwrap_or_else(|error| GitHubAnswer::Failed {
            error: error.into(),
        }))
    }
}

/// The name as it was written. Parsing takes one `.git` off the end, so it
/// is added for it to take.
fn name(text: &str) -> Option<RepositoryName> {
    RepositoryName::parse(&format!("{text}.git"))
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub(crate) enum GitHubAnswer {
    Found { repository: String },
    Activity { activity: ActivityDto },
    Failed { error: ErrorDto },
}

impl GitHubAnswer {
    /// What [`GitHub::find`] answers. An answer to another question is not
    /// readable.
    pub(crate) fn found(self) -> Result<RepositoryName, GitHubError> {
        match self {
            Self::Found { repository } => name(&repository).ok_or_else(unreadable),
            Self::Failed { error } => Err(error.into()),
            Self::Activity { .. } => Err(unreadable()),
        }
    }

    pub(crate) fn activity(self) -> Result<Activity, GitHubError> {
        match self {
            Self::Activity { activity } => activity.try_into().map_err(|Unreadable| unreadable()),
            Self::Failed { error } => Err(error.into()),
            Self::Found { .. } => Err(unreadable()),
        }
    }
}

fn unreadable() -> GitHubError {
    GitHubError::Unreachable(UNREADABLE.to_owned())
}

/// [`GitHubError`] without the one that only the application can say.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "why", content = "detail", rename_all = "snake_case")]
pub(crate) enum ErrorDto {
    TokenRefused,
    RepositoryNotFound,
    RateLimited,
    Unreachable(String),
}

impl From<GitHubError> for ErrorDto {
    fn from(error: GitHubError) -> Self {
        match error {
            GitHubError::TokenRefused => Self::TokenRefused,
            GitHubError::RepositoryNotFound => Self::RepositoryNotFound,
            GitHubError::RateLimited => Self::RateLimited,
            GitHubError::NotDownloaded => Self::Unreachable("not downloaded".to_owned()),
            GitHubError::Unreachable(detail) => Self::Unreachable(detail),
        }
    }
}

impl From<ErrorDto> for GitHubError {
    fn from(error: ErrorDto) -> Self {
        match error {
            ErrorDto::TokenRefused => Self::TokenRefused,
            ErrorDto::RepositoryNotFound => Self::RepositoryNotFound,
            ErrorDto::RateLimited => Self::RateLimited,
            ErrorDto::Unreachable(detail) => Self::Unreachable(detail),
        }
    }
}

/// Something in an answer is not a value of the domain.
pub(crate) struct Unreadable;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ActivityDto {
    branches: Vec<BranchDto>,
    all_branches: bool,
    commits: Vec<CommitDto>,
    pulls: Vec<PullDto>,
}

#[derive(Debug, Serialize, Deserialize)]
struct BranchDto {
    name: String,
    url: String,
    commits: Vec<CommitDto>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CommitDto {
    sha: String,
    message: String,
    url: String,
    author: Option<String>,
    committed_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct PullDto {
    number: u32,
    title: String,
    branch: String,
    url: String,
    author: Option<String>,
    updated_at: String,
    state: String,
    checks: Option<String>,
    review: Option<String>,
    commits: Vec<CommitDto>,
}

/// Each of them, or none if one is unreadable.
fn all<D, T>(dtos: Vec<D>) -> Result<Vec<T>, Unreadable>
where
    T: TryFrom<D, Error = Unreadable>,
{
    dtos.into_iter().map(T::try_from).collect()
}

fn time(text: &str) -> Result<Timestamp, Unreadable> {
    Timestamp::parse_rfc3339(text).map_err(|_| Unreadable)
}

impl From<Activity> for ActivityDto {
    fn from(activity: Activity) -> Self {
        Self {
            branches: activity.branches.into_iter().map(Into::into).collect(),
            all_branches: activity.all_branches,
            commits: activity.commits.into_iter().map(Into::into).collect(),
            pulls: activity.pulls.into_iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<ActivityDto> for Activity {
    type Error = Unreadable;

    fn try_from(dto: ActivityDto) -> Result<Self, Unreadable> {
        Ok(Self {
            branches: all(dto.branches)?,
            all_branches: dto.all_branches,
            commits: all(dto.commits)?,
            pulls: all(dto.pulls)?,
        })
    }
}

impl From<Branch> for BranchDto {
    fn from(branch: Branch) -> Self {
        Self {
            name: branch.name,
            url: branch.url,
            commits: branch.commits.into_iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<BranchDto> for Branch {
    type Error = Unreadable;

    fn try_from(dto: BranchDto) -> Result<Self, Unreadable> {
        Ok(Self {
            name: dto.name,
            url: dto.url,
            commits: all(dto.commits)?,
        })
    }
}

impl From<Commit> for CommitDto {
    fn from(commit: Commit) -> Self {
        Self {
            sha: commit.sha,
            message: commit.message,
            url: commit.url,
            author: commit.author,
            committed_at: commit.committed_at.to_string(),
        }
    }
}

impl TryFrom<CommitDto> for Commit {
    type Error = Unreadable;

    fn try_from(dto: CommitDto) -> Result<Self, Unreadable> {
        Ok(Self {
            sha: dto.sha,
            message: dto.message,
            url: dto.url,
            author: dto.author,
            committed_at: time(&dto.committed_at)?,
        })
    }
}

impl From<Pull> for PullDto {
    fn from(pull: Pull) -> Self {
        Self {
            number: pull.number,
            title: pull.title,
            branch: pull.branch,
            url: pull.url,
            author: pull.author,
            updated_at: pull.updated_at.to_string(),
            state: pull.status.state.id().to_owned(),
            checks: pull.status.checks.map(|checks| checks.id().to_owned()),
            review: pull.status.review.map(|review| review.id().to_owned()),
            commits: pull.commits.into_iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<PullDto> for Pull {
    type Error = Unreadable;

    fn try_from(dto: PullDto) -> Result<Self, Unreadable> {
        let checks = dto.checks.map(|id| Checks::from_id(&id).ok_or(Unreadable));
        let review = dto.review.map(|id| Review::from_id(&id).ok_or(Unreadable));
        Ok(Self {
            number: dto.number,
            title: dto.title,
            branch: dto.branch,
            url: dto.url,
            author: dto.author,
            updated_at: time(&dto.updated_at)?,
            status: PullStatus {
                state: PullState::from_id(&dto.state).ok_or(Unreadable)?,
                checks: checks.transpose()?,
                review: review.transpose()?,
            },
            commits: all(dto.commits)?,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn through<T: Serialize + for<'a> Deserialize<'a>>(value: &T) -> T {
        serde_json::from_slice(&serde_json::to_vec(value).unwrap()).unwrap()
    }

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn commit(sha: &str, author: Option<&str>) -> Commit {
        Commit {
            sha: sha.to_owned(),
            message: "TIE-1: pagar\n\ncon ñ".to_owned(),
            url: format!("https://example/{sha}"),
            author: author.map(str::to_owned),
            committed_at: at("2026-12-01T10:00:00.123Z"),
        }
    }

    #[test]
    fn every_activity_arrives_as_it_left() {
        let states = [
            PullState::Draft,
            PullState::Open,
            PullState::Merged,
            PullState::Closed,
        ];
        let checks = [
            None,
            Some(Checks::Pending),
            Some(Checks::Success),
            Some(Checks::Failure),
        ];
        let reviews = [
            None,
            Some(Review::Required),
            Some(Review::Approved),
            Some(Review::ChangesRequested),
        ];
        let pulls = (0..4).map(|place| Pull {
            number: u32::MAX - u32::try_from(place).unwrap(),
            title: "Pagar".to_owned(),
            branch: "tie-1".to_owned(),
            url: "https://example/1".to_owned(),
            author: (place > 0).then(|| "luis".to_owned()),
            updated_at: at("2026-12-02T10:00:00Z"),
            status: PullStatus {
                state: states[place],
                checks: checks[place],
                review: reviews[place],
            },
            commits: vec![commit("c", None)],
        });
        let activity = Activity {
            branches: vec![Branch {
                name: "tie-1/a#b".to_owned(),
                url: "https://example/tree".to_owned(),
                commits: vec![commit("b", Some("Ana"))],
            }],
            all_branches: true,
            commits: vec![commit("a", Some("Luis")), commit("d", None)],
            pulls: pulls.collect(),
        };
        let sent = GitHubAnswer::Activity {
            activity: activity.clone().into(),
        };
        assert_eq!(through(&sent).activity(), Ok(activity));
    }

    #[test]
    fn every_error_arrives_as_it_left() {
        for error in [
            GitHubError::TokenRefused,
            GitHubError::RepositoryNotFound,
            GitHubError::RateLimited,
            GitHubError::Unreachable("status 502".to_owned()),
        ] {
            let sent = GitHubAnswer::Failed {
                error: error.clone().into(),
            };
            assert_eq!(through(&sent).found(), Err(error.clone()));
            assert_eq!(through(&sent).activity(), Err(error));
        }
    }

    #[test]
    fn names_tokens_and_times_arrive_as_they_left() {
        // Parsing takes one `.git` off: a name that ends with it keeps it.
        for text in ["Acme/Tienda", "acme/tienda.git.git"] {
            let repository = RepositoryName::parse(text).unwrap();
            let token = AccessToken::new("gh-secret").unwrap();
            let found = GitHubAnswer::Found {
                repository: repository.to_string(),
            };
            let arrived = through(&found).found().unwrap();
            assert_eq!(arrived.to_string(), repository.to_string());

            let question = GitHubQuestion::find(&repository, &token);
            let GitHubQuestion::Find {
                repository: sent,
                token,
            } = through(&question)
            else {
                panic!("another question");
            };
            assert_eq!(name(&sent).unwrap().to_string(), repository.to_string());
            assert_eq!(token, "gh-secret");
        }
        let since = Since {
            commits: at("2026-10-01T00:00:00.001Z"),
            pulls: at("2026-11-15T12:30:00Z"),
        };
        let repository = RepositoryName::parse("a/b").unwrap();
        let token = AccessToken::new("t").unwrap();
        let question = GitHubQuestion::activity(&repository, &token, since);
        let GitHubQuestion::Activity {
            since_commits,
            since_pulls,
            ..
        } = through(&question)
        else {
            panic!("another question");
        };
        assert_eq!(time(&since_commits).ok(), Some(since.commits));
        assert_eq!(time(&since_pulls).ok(), Some(since.pulls));
    }

    #[test]
    fn what_is_not_a_value_is_unreadable() {
        let answer = |text: &str| serde_json::from_str::<GitHubAnswer>(text).unwrap();
        let found = answer(r#"{"answer":"found","repository":"../x"}"#);
        assert_eq!(found.found(), Err(unreadable()));
        let pull = |field: &str, value: &str| {
            let mut pull = serde_json::json!({
                "number": 1, "title": "", "branch": "", "url": "", "author": null,
                "updated_at": "2026-12-01T10:00:00Z", "state": "open",
                "checks": null, "review": null, "commits": [],
            });
            pull[field] = value.into();
            let activity = serde_json::json!({
                "branches": [], "all_branches": true, "commits": [], "pulls": [pull],
            });
            let answer = serde_json::json!({"answer": "activity", "activity": activity});
            serde_json::from_value::<GitHubAnswer>(answer)
                .unwrap()
                .activity()
        };
        assert!(pull("title", "x").is_ok());
        for field in ["updated_at", "state", "checks", "review"] {
            assert_eq!(pull(field, "nope"), Err(unreadable()), "{field}");
        }
        // The answer to another question.
        let found = answer(r#"{"answer":"found","repository":"a/b"}"#);
        assert_eq!(found.activity(), Err(unreadable()));
    }
}
