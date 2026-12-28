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

    /// The plugins installed that some organization chose, in the order of
    /// the catalogue: those that some program is needed for (E11-7).
    fn chosen_by_someone(&self) -> impl Future<Output = Result<Vec<Plugin>, StorageError>> + Send;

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

/// Why the program of a plugin is not on the computer after asking for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    /// It did not come. With the detail for the logs.
    Unreachable(String),
    /// What came is not what Ceiba signed for this version of the
    /// application: nothing of it was kept (E11-6).
    NotTrusted,
    /// The computer could not keep it.
    Storage(StorageError),
}

/// The programs of the plugins that the application does not carry inside
/// (D91, D93). Which plugins are chosen is not known here.
pub trait PluginPrograms {
    /// Whether the plugin works with a program that is downloaded.
    fn is_apart(&self, plugin: Plugin) -> bool;

    /// Whether its program is on the computer, as Ceiba signed it for this
    /// version of the application.
    fn is_here(&self, plugin: Plugin) -> impl Future<Output = bool> + Send;

    /// Downloads it, and leaves no other version of it.
    fn download(&self, plugin: Plugin) -> impl Future<Output = Result<(), DownloadError>> + Send;

    /// Removes every version of it; nothing if there is none.
    fn remove(&self, plugin: Plugin) -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Every plugin is inside, as on a server: there is nothing to download.
#[derive(Debug, Clone, Copy, Default)]
pub struct AllInside;

impl PluginPrograms for AllInside {
    fn is_apart(&self, _plugin: Plugin) -> bool {
        false
    }

    async fn is_here(&self, _plugin: Plugin) -> bool {
        true
    }

    async fn download(&self, _plugin: Plugin) -> Result<(), DownloadError> {
        Ok(())
    }

    async fn remove(&self, _plugin: Plugin) -> Result<(), StorageError> {
        Ok(())
    }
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
