use std::collections::BTreeSet;
use std::time::Duration;

use ceiba_kernel::{Clock, Timestamp};

use super::connect::purpose;
use super::ports::{
    Core, GitHub, GitHubError, Permission, RepositoryStore, Since, StorageError, SyncResult,
    TokenVault,
};
use crate::domain::{
    AccountId, Activity, Link, LinkKey, OrganizationId, Problem, ProjectId, Repository,
    RepositoryId, changes, mentions,
};

/// How long whoever takes a repository has to finish with it. If it dies
/// halfway, another takes it then.
const LEASE: Duration = Duration::from_secs(10 * 60);

/// How long it waits before asking again when asking sooner is of no use:
/// someone has to change something, or GitHub asked for time.
const LONG_WAIT: Duration = Duration::from_secs(60 * 60);

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// How far back it looks the first time.
const FIRST_TIME: Duration = Duration::from_secs(90 * 24 * 60 * 60);

/// A commit reaches the main branch some time after it is made, and its date
/// is the one of when it was made.
const LATE_COMMITS: Duration = Duration::from_secs(14 * 24 * 60 * 60);

fn before(instant: Timestamp, duration: Duration) -> Timestamp {
    let millis = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);
    Timestamp::from_unix_millis(instant.as_unix_millis().saturating_sub(millis))
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

/// What came of asking for one repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReport {
    pub repository: RepositoryId,
    /// Why it did not work, with the detail for the logs.
    pub failure: Option<(Problem, String)>,
}

/// Asks GitHub for the repositories whose time has come (E12-3), one at a
/// time. Several servers may do it at once: each repository is taken by one.
pub struct SyncDue<'a, R, K, H, V, C> {
    pub repositories: &'a R,
    pub core: &'a K,
    pub github: &'a H,
    pub vault: &'a V,
    pub clock: &'a C,
    pub every: Duration,
}

impl<R, K, H, V, C> SyncDue<'_, R, K, H, V, C>
where
    R: RepositoryStore,
    K: Core,
    H: GitHub,
    V: TokenVault,
    C: Clock,
{
    /// The next one, or `None` if no other is due.
    pub async fn next(&self) -> Result<Option<SyncReport>, StorageError> {
        let now = self.clock.now();
        let until = now.saturating_add(LEASE);
        match self.repositories.take_due(now, until).await? {
            Some(repository) => self.sync(&repository).await.map(Some),
            None => Ok(None),
        }
    }

    async fn sync(&self, repository: &Repository) -> Result<SyncReport, StorageError> {
        let Repository {
            organization_id: organization,
            project_id: project,
            ..
        } = *repository;
        let mut report = SyncReport {
            repository: repository.id,
            failure: None,
        };
        if !self.core.project_exists(organization, project).await? {
            self.repositories.forget(repository.id).await?;
            return Ok(report);
        }
        let started = self.clock.now();
        let mut result = SyncResult {
            synced_at: None,
            problem: repository.problem,
            next_sync_at: started.saturating_add(self.every),
            gone: Vec::new(),
            changed: Vec::new(),
        };
        if self.core.is_on(organization, project).await? {
            match self.ask(repository, started).await {
                Ok(activity) => {
                    result.synced_at = Some(started);
                    result.problem = None;
                    (result.gone, result.changed) = self.compare(repository, &activity).await?;
                }
                Err((problem, detail)) => {
                    result.problem = Some(problem);
                    if problem != Problem::Unreachable {
                        result.next_sync_at = started.saturating_add(LONG_WAIT.max(self.every));
                    }
                    report.failure = Some((problem, detail));
                }
            }
        }
        // `false` is an answer of another time: there is nothing to do.
        self.repositories.finish_sync(repository, &result).await?;
        Ok(report)
    }

    async fn ask(
        &self,
        repository: &Repository,
        now: Timestamp,
    ) -> Result<Activity, (Problem, String)> {
        let token = self
            .vault
            .open(
                &repository.token,
                &purpose(repository.project_id, &repository.name),
            )
            .map_err(|error| (Problem::TokenUnreadable, format!("{error:?}")))?;
        let since = match repository.synced_at {
            // With a margin: the two clocks may differ.
            Some(last) => Since {
                commits: before(last, LATE_COMMITS),
                pulls: before(last, DAY),
            },
            None => Since {
                commits: before(now, FIRST_TIME),
                pulls: before(now, FIRST_TIME),
            },
        };
        self.github
            .activity(&repository.name, &token, since)
            .await
            .map_err(|error| {
                let detail = match &error {
                    GitHubError::Unreachable(detail) => detail.clone(),
                    other => format!("{other:?}"),
                };
                (error.problem(), detail)
            })
    }

    async fn compare(
        &self,
        repository: &Repository,
        activity: &Activity,
    ) -> Result<(Vec<LinkKey>, Vec<Link>), StorageError> {
        let commits = activity
            .commits
            .iter()
            .chain(activity.pulls.iter().flat_map(|pull| &pull.commits))
            .chain(activity.branches.iter().flat_map(|branch| &branch.commits))
            .map(|commit| commit.message.as_str());
        let texts = commits
            .chain(activity.branches.iter().map(|branch| branch.name.as_str()))
            .chain(activity.pulls.iter().map(|pull| pull.title.as_str()))
            .chain(activity.pulls.iter().map(|pull| pull.branch.as_str()));
        let named: BTreeSet<String> = texts
            .flat_map(mentions)
            .map(|mention| mention.project_key)
            .collect();
        let mut ours = BTreeSet::new();
        for key in named {
            let (organization, project) = (repository.organization_id, repository.project_id);
            if self.core.is_key_of(organization, project, &key).await? {
                ours.insert(key);
            }
        }
        let known = self.repositories.links(repository.id).await?;
        Ok(changes(&known, activity, |key| ours.contains(key)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncError {
    NotAllowed,
    ProjectNotFound,
    /// The project does not use the plugin.
    PluginOff,
    RepositoryNotFound,
    Storage(StorageError),
}

impl From<StorageError> for SyncError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Asks GitHub for one repository now, because an admin of the project wants
/// to (E12-3).
pub struct SyncNow<'a, R, K, H, V, C>(pub SyncDue<'a, R, K, H, V, C>);

impl<R, K, H, V, C> SyncNow<'_, R, K, H, V, C>
where
    R: RepositoryStore,
    K: Core,
    H: GitHub,
    V: TokenVault,
    C: Clock,
{
    /// The repository as it is left, with the problem it may have.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        id: RepositoryId,
    ) -> Result<Repository, SyncError> {
        let SyncDue {
            repositories,
            core,
            clock,
            ..
        } = &self.0;
        match core.may_connect(actor, organization, project).await? {
            Permission::Allowed => {}
            Permission::NotAllowed => return Err(SyncError::NotAllowed),
            Permission::NotFound => return Err(SyncError::ProjectNotFound),
        }
        if !core.is_on(organization, project).await? {
            return Err(SyncError::PluginOff);
        }
        let find = async || -> Result<Repository, SyncError> {
            let connected = repositories.of_project(project).await?;
            let found = connected.into_iter().find(|known| known.id == id);
            found.ok_or(SyncError::RepositoryNotFound)
        };
        find().await?;
        let until = clock.now().saturating_add(LEASE);
        if let Some(repository) = repositories.take(id, until).await? {
            self.0.sync(&repository).await?;
        }
        find().await
    }
}
