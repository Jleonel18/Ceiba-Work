use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    PluginChoiceRepository, ProjectPermission, ProjectPluginAccess, StorageError, TurnOutcome,
};
use crate::domain::{
    AccountId, OrganizationId, Plugin, ProjectId, ProjectPlugin, ProjectPluginTurned,
};

/// Why the plugins of a project were not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewProjectPluginsError {
    NotAllowed,
    /// No such project, or the actor is not of it.
    ProjectNotFound,
    Storage(StorageError),
}

impl From<StorageError> for ViewProjectPluginsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: an admin of a project sees which plugins of the organization it
/// uses (E11-3).
pub struct ViewProjectPlugins<'a, R, A> {
    choices: &'a R,
    access: &'a A,
}

impl<'a, R: PluginChoiceRepository, A: ProjectPluginAccess> ViewProjectPlugins<'a, R, A> {
    pub fn new(choices: &'a R, access: &'a A) -> Self {
        Self { choices, access }
    }

    /// In the order of the catalogue; none if the organization uses none
    /// that goes by project.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Vec<ProjectPlugin>, ViewProjectPluginsError> {
        let permission = self.access.may_turn_plugins(actor, organization, project);
        match permission.await? {
            ProjectPermission::Allowed => {}
            ProjectPermission::NotAllowed => return Err(ViewProjectPluginsError::NotAllowed),
            ProjectPermission::NotFound => return Err(ViewProjectPluginsError::ProjectNotFound),
        }
        Ok(plugins_of(self.choices, organization, project).await?)
    }
}

async fn plugins_of<R: PluginChoiceRepository>(
    choices: &R,
    organization: OrganizationId,
    project: ProjectId,
) -> Result<Vec<ProjectPlugin>, StorageError> {
    let Some(choice) = choices.find(organization).await? else {
        return Ok(Vec::new());
    };
    let off = choices.off_in(project).await?;
    Ok(choice.selection().in_project(&off))
}

/// Why a plugin was not turned on or off in a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnProjectPluginError {
    NotAllowed,
    /// No such project, or the actor is not of it.
    ProjectNotFound,
    /// It does not go by project ([`Plugin::is_per_project`]).
    NotPerProject,
    /// The organization does not use it.
    NotChosen,
    Storage(StorageError),
}

impl From<StorageError> for TurnProjectPluginError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: an admin of a project turns one of the plugins of the
/// organization on or off in it (E11-3). Leaving it as it was is no failure.
pub struct TurnProjectPlugin<'a, R, A, C, G> {
    choices: &'a R,
    access: &'a A,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, C, G> TurnProjectPlugin<'a, R, A, C, G>
where
    R: PluginChoiceRepository,
    A: ProjectPluginAccess,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(choices: &'a R, access: &'a A, clock: &'a C, ids: &'a G) -> Self {
        Self {
            choices,
            access,
            clock,
            ids,
        }
    }

    /// The plugins of the project as they are now.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        plugin: Plugin,
        on: bool,
    ) -> Result<Vec<ProjectPlugin>, TurnProjectPluginError> {
        let permission = self.access.may_turn_plugins(actor, organization, project);
        match permission.await? {
            ProjectPermission::Allowed => {}
            ProjectPermission::NotAllowed => return Err(TurnProjectPluginError::NotAllowed),
            ProjectPermission::NotFound => return Err(TurnProjectPluginError::ProjectNotFound),
        }
        if !plugin.is_per_project() {
            return Err(TurnProjectPluginError::NotPerProject);
        }
        let choice = self.choices.find(organization).await?;
        if !choice.is_some_and(|choice| choice.selection().has(plugin)) {
            return Err(TurnProjectPluginError::NotChosen);
        }
        let event = ProjectPluginTurned {
            event_id: self.ids.generate(),
            organization_id: organization,
            project_id: project,
            plugin,
            on,
            account_id: actor,
            occurred_at: self.clock.now(),
        };
        match self.choices.turn(&event).await? {
            TurnOutcome::Turned | TurnOutcome::Unchanged => {}
            TurnOutcome::ProjectGone => return Err(TurnProjectPluginError::ProjectNotFound),
        }
        Ok(plugins_of(self.choices, organization, project).await?)
    }
}
