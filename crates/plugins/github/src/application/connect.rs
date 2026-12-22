use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    Core, GitHub, GitHubError, Permission, RepositoryStore, StorageError, TokenVault, VaultError,
};
use crate::domain::{
    AccessToken, AccountId, MAX_REPOSITORIES, OrganizationId, ProjectId, Repository,
    RepositoryConnected, RepositoryDisconnected, RepositoryId, RepositoryName,
};

/// What a token of that repository is sealed for: it does not open in the
/// row of another.
pub(super) fn purpose(project: ProjectId, name: &RepositoryName) -> String {
    format!("github/{}/{}", project.as_id(), name.canonical())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectError {
    NotAllowed,
    ProjectNotFound,
    /// The organization does not use the plugin.
    PluginOff,
    InvalidName,
    InvalidToken,
    /// The installation has no key to seal the token with.
    NoKey,
    TooMany,
    GitHub(GitHubError),
    Storage(StorageError),
}

impl From<StorageError> for ConnectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Connects a project with a repository (E12-1). Connecting it again
/// changes its token.
pub struct ConnectRepository<'a, R, K, H, V, C, G> {
    pub repositories: &'a R,
    pub core: &'a K,
    pub github: &'a H,
    pub vault: &'a V,
    pub clock: &'a C,
    pub ids: &'a G,
}

impl<R, K, H, V, C, G> ConnectRepository<'_, R, K, H, V, C, G>
where
    R: RepositoryStore,
    K: Core,
    H: GitHub,
    V: TokenVault,
    C: Clock,
    G: IdGenerator,
{
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        name: &str,
        token: &str,
    ) -> Result<Repository, ConnectError> {
        match self.core.may_connect(actor, organization, project).await? {
            Permission::Allowed => {}
            Permission::NotAllowed => return Err(ConnectError::NotAllowed),
            Permission::NotFound => return Err(ConnectError::ProjectNotFound),
        }
        if !self.core.is_chosen(organization).await? {
            return Err(ConnectError::PluginOff);
        }
        let name = RepositoryName::parse(name).ok_or(ConnectError::InvalidName)?;
        let token = AccessToken::new(token).ok_or(ConnectError::InvalidToken)?;
        if !self.vault.has_key() {
            return Err(ConnectError::NoKey);
        }
        // As GitHub writes it, and as it is called now.
        let name = self
            .github
            .find(&name, &token)
            .await
            .map_err(ConnectError::GitHub)?;
        // Two at once may leave one more: it only bounds the work.
        let connected = self.repositories.of_project(project).await?;
        let is_new = connected.iter().all(|known| known.name != name);
        if is_new && connected.len() >= MAX_REPOSITORIES {
            return Err(ConnectError::TooMany);
        }
        let token =
            self.vault
                .seal(&token, &purpose(project, &name))
                .map_err(|error| match error {
                    VaultError::NoKey => ConnectError::NoKey,
                    VaultError::Unreadable => ConnectError::Storage(StorageError {
                        message: "the token could not be sealed".to_owned(),
                    }),
                })?;
        let now = self.clock.now();
        let event = RepositoryConnected {
            event_id: self.ids.generate(),
            repository: Repository {
                id: RepositoryId::new(self.ids.generate()),
                organization_id: organization,
                project_id: project,
                name,
                token,
                connected_by: actor,
                connected_at: now,
                synced_at: None,
                problem: None,
            },
            account_id: actor,
            occurred_at: now,
        };
        Ok(self.repositories.connect(&event).await?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisconnectError {
    NotAllowed,
    ProjectNotFound,
    RepositoryNotFound,
    Storage(StorageError),
}

impl From<StorageError> for DisconnectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Disconnects a project from a repository, with its token and all that is
/// known of it (E12-1). It does not need the plugin: what it left can
/// always be removed.
pub struct DisconnectRepository<'a, R, K, C, G> {
    pub repositories: &'a R,
    pub core: &'a K,
    pub clock: &'a C,
    pub ids: &'a G,
}

impl<R, K, C, G> DisconnectRepository<'_, R, K, C, G>
where
    R: RepositoryStore,
    K: Core,
    C: Clock,
    G: IdGenerator,
{
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        id: RepositoryId,
    ) -> Result<(), DisconnectError> {
        match self.core.may_connect(actor, organization, project).await? {
            Permission::Allowed => {}
            Permission::NotAllowed => return Err(DisconnectError::NotAllowed),
            Permission::NotFound => return Err(DisconnectError::ProjectNotFound),
        }
        let connected = self.repositories.of_project(project).await?;
        let repository = connected
            .into_iter()
            .find(|known| known.id == id)
            .ok_or(DisconnectError::RepositoryNotFound)?;
        let event = RepositoryDisconnected {
            event_id: self.ids.generate(),
            repository,
            account_id: actor,
            occurred_at: self.clock.now(),
        };
        if self.repositories.disconnect(&event).await? {
            Ok(())
        } else {
            Err(DisconnectError::RepositoryNotFound)
        }
    }
}
