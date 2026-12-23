//! Output ports of the plugins module.

use std::future::Future;

use crate::domain::{
    AccountId, InstalledPlugins, OrganizationId, Plugin, PluginChoice, PluginDataErased,
    PluginsChosen, ProjectId, ProjectPluginTurned,
};

/// Failure of the storage behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What happened when trying to save a choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    /// The stored choice is not the one just before this: nothing was saved.
    Stale,
}

/// What happened when trying to erase the data of a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EraseOutcome {
    Erased,
    /// It had stored nothing: no event either.
    Nothing,
    /// It is chosen, and installed: nothing was erased.
    InUse,
}

/// What happened when trying to turn a plugin on or off in a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnOutcome {
    Turned,
    /// It was already so: no event either.
    Unchanged,
    /// The organization has no such project.
    ProjectGone,
}

/// Persistence of the choice of each organization, on an installation with
/// some plugins, and of what those that work had stored for it.
pub trait PluginChoiceRepository {
    /// The plugins of this installation (E11-1).
    fn installed(&self) -> &InstalledPlugins;

    /// The choice, with only the plugins installed: the others do not work
    /// for anybody.
    fn find(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Option<PluginChoice>, StorageError>> + Send;

    /// Saves the choice and its event in one transaction. Only the revision
    /// after the stored one is saved, 1 if there is none; checking and
    /// saving are one atomic operation.
    fn save(
        &self,
        choice: &PluginChoice,
        event: &PluginsChosen,
    ) -> impl Future<Output = Result<SaveOutcome, StorageError>> + Send;

    /// The plugins, installed or not, that have something stored for the
    /// organization, in the order of the catalogue (E11-2).
    fn with_data(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Vec<Plugin>, StorageError>> + Send;

    /// Erases everything the plugin of `event` stored for its organization,
    /// and saves the event, in one transaction; nothing if the organization
    /// uses it. No choice is saved at the same time.
    fn erase_data(
        &self,
        event: &PluginDataErased,
    ) -> impl Future<Output = Result<EraseOutcome, StorageError>> + Send;

    /// The plugins turned off in the project (E11-3), whether its
    /// organization uses them or not, in the order of the catalogue.
    fn off_in(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Vec<Plugin>, StorageError>> + Send;

    /// Turns the plugin of `event` on or off in its project, and saves the
    /// event, in one transaction. What was turned off is forgotten with the
    /// project.
    fn turn(
        &self,
        event: &ProjectPluginTurned,
    ) -> impl Future<Output = Result<TurnOutcome, StorageError>> + Send;
}

/// Who may see and choose the plugins of an organization. The composition
/// root answers it with the identity module.
pub trait PluginAccess {
    fn may_manage_plugins(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}

/// What an account may do with the plugins of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPermission {
    Allowed,
    NotAllowed,
    /// No such project, or the account is not of it: the same answer.
    NotFound,
}

/// Who may turn plugins on and off in a project. The composition root
/// answers it with the projects module.
pub trait ProjectPluginAccess {
    fn may_turn_plugins(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<ProjectPermission, StorageError>> + Send;
}
