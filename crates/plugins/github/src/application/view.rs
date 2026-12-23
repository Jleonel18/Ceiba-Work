use std::cmp::Reverse;

use super::ports::{Core, Permission, RepositoryStore, StorageError, TokenVault};
use crate::domain::{
    AccountId, IssueId, Link, LinkKind, OrganizationId, ProjectId, Repository, RepositoryName,
};

/// The most that is shown in an issue, the newest first.
const MOST_SHOWN: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListError {
    NotAllowed,
    ProjectNotFound,
    Storage(StorageError),
}

impl From<StorageError> for ListError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// The repositories of a project, for whoever connects them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectRepositories {
    /// The project does not use the plugin.
    Off {
        /// What it was left connected with, by name: it can still be
        /// disconnected (D80).
        repositories: Vec<Repository>,
    },
    On {
        /// Whether the installation has a key to seal a token with: without
        /// it none can be connected.
        can_connect: bool,
        /// By name.
        repositories: Vec<Repository>,
    },
}

/// The repositories a project is connected with (E12-1).
pub struct ListRepositories<'a, R, K, V> {
    pub repositories: &'a R,
    pub core: &'a K,
    pub vault: &'a V,
}

impl<R: RepositoryStore, K: Core, V: TokenVault> ListRepositories<'_, R, K, V> {
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<ProjectRepositories, ListError> {
        match self.core.may_connect(actor, organization, project).await? {
            Permission::Allowed => {}
            Permission::NotAllowed => return Err(ListError::NotAllowed),
            Permission::NotFound => return Err(ListError::ProjectNotFound),
        }
        let repositories = self.repositories.of_project(project).await?;
        if !self.core.is_on(organization, project).await? {
            return Ok(ProjectRepositories::Off { repositories });
        }
        Ok(ProjectRepositories::On {
            can_connect: self.vault.has_key(),
            repositories,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueGitHubError {
    /// No such issue, or the account may not see it.
    IssueNotFound,
    Storage(StorageError),
}

impl From<StorageError> for IssueGitHubError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Something of GitHub, with the repository it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedItem {
    pub repository: RepositoryName,
    pub link: Link,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueGitHub {
    /// The project does not use the plugin, or is
    /// connected with no repository: there is nothing to say.
    Off,
    /// The pull requests, the branches and the commits, the newest of each
    /// first.
    On(Vec<LinkedItem>),
}

/// What GitHub has of an issue (E12-2), for whoever may see it.
pub struct ViewIssueGitHub<'a, R, K> {
    pub repositories: &'a R,
    pub core: &'a K,
}

impl<R: RepositoryStore, K: Core> ViewIssueGitHub<'_, R, K> {
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: IssueId,
    ) -> Result<IssueGitHub, IssueGitHubError> {
        let number = self
            .core
            .issue_number(actor, organization, project, issue)
            .await?
            .ok_or(IssueGitHubError::IssueNotFound)?;
        if !self.core.is_on(organization, project).await?
            || self.repositories.of_project(project).await?.is_empty()
        {
            return Ok(IssueGitHub::Off);
        }
        let mut items: Vec<LinkedItem> = self
            .repositories
            .links_of_issue(project, number)
            .await?
            .into_iter()
            .map(|(repository, link)| LinkedItem { repository, link })
            .collect();
        items.sort_by_key(|item| {
            let place = match item.link.kind {
                LinkKind::Pull(_) => 0,
                LinkKind::Branch => 1,
                LinkKind::Commit => 2,
            };
            let id = item.link.external_id.clone();
            (place, Reverse(item.link.updated_at), id)
        });
        items.truncate(MOST_SHOWN);
        Ok(IssueGitHub::On(items))
    }
}
