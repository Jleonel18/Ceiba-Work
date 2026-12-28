use super::ports::{
    DownloadError, PluginAccess, PluginChoiceRepository, PluginPrograms, StorageError,
};
use crate::domain::{AccountId, OrganizationId, Plugin, PluginChoice};

/// The plugins of the choice whose program is not on the computer.
pub(super) async fn missing<P: PluginPrograms>(programs: &P, choice: &PluginChoice) -> Vec<Plugin> {
    let mut missing = Vec::new();
    for plugin in choice.selection().plugins() {
        if programs.is_apart(plugin) && !programs.is_here(plugin).await {
            missing.push(plugin);
        }
    }
    missing
}

/// Removes the programs nobody chose (E11-7). What cannot be removed, such as
/// one that is working, waits for the next time.
pub(super) async fn remove_unused<R, P>(choices: &R, programs: &P) -> Result<(), StorageError>
where
    R: PluginChoiceRepository,
    P: PluginPrograms,
{
    let mut apart = Plugin::ALL
        .into_iter()
        .filter(|plugin| programs.is_apart(*plugin))
        .peekable();
    if apart.peek().is_none() {
        return Ok(());
    }
    let chosen = choices.chosen_by_someone().await?;
    let mut failed = Ok(());
    for plugin in apart.filter(|plugin| !chosen.contains(plugin)) {
        if let Err(error) = programs.remove(plugin).await {
            failed = Err(error);
        }
    }
    failed
}

/// Why a plugin was not downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadPluginError {
    NotAllowed,
    /// The organization does not use it: only what is chosen is downloaded.
    NotChosen,
    Download(DownloadError),
    Storage(StorageError),
}

impl From<StorageError> for DownloadPluginError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: whoever manages the organization downloads the program of a
/// plugin it chose (E11-5). It changes nothing of the organization, so it
/// has no event.
pub struct DownloadPlugin<'a, R, A, P> {
    choices: &'a R,
    access: &'a A,
    programs: &'a P,
}

impl<'a, R, A, P> DownloadPlugin<'a, R, A, P>
where
    R: PluginChoiceRepository,
    A: PluginAccess,
    P: PluginPrograms,
{
    pub fn new(choices: &'a R, access: &'a A, programs: &'a P) -> Self {
        Self {
            choices,
            access,
            programs,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        plugin: Plugin,
    ) -> Result<(), DownloadPluginError> {
        if !self.access.may_manage_plugins(actor, organization).await? {
            return Err(DownloadPluginError::NotAllowed);
        }
        if !self.is_chosen(organization, plugin).await? {
            return Err(DownloadPluginError::NotChosen);
        }
        if !self.programs.is_apart(plugin) || self.programs.is_here(plugin).await {
            return Ok(());
        }
        self.programs
            .download(plugin)
            .await
            .map_err(DownloadPluginError::Download)?;
        // It takes a while: someone may have taken the plugin out meanwhile.
        if !self.is_chosen(organization, plugin).await? {
            remove_unused(self.choices, self.programs).await?;
            return Err(DownloadPluginError::NotChosen);
        }
        Ok(())
    }

    async fn is_chosen(
        &self,
        organization: OrganizationId,
        plugin: Plugin,
    ) -> Result<bool, StorageError> {
        let choice = self.choices.find(organization).await?;
        Ok(choice.is_some_and(|choice| choice.selection().has(plugin)))
    }
}

/// Use case of the application itself, when it opens: leaves on the computer
/// the programs of the plugins in use, of this version, and no other (E11-7,
/// E11-8). Nobody asks for it, so it has no actor: it follows what whoever
/// manages each organization chose.
pub struct KeepPrograms<'a, R, P> {
    choices: &'a R,
    programs: &'a P,
}

impl<'a, R: PluginChoiceRepository, P: PluginPrograms> KeepPrograms<'a, R, P> {
    pub fn new(choices: &'a R, programs: &'a P) -> Self {
        Self { choices, programs }
    }

    /// The plugins in use whose program could not be downloaded, with why.
    /// One that fails does not stop the others.
    pub async fn execute(&self) -> Result<Vec<(Plugin, DownloadError)>, StorageError> {
        let removed = remove_unused(self.choices, self.programs).await;
        let mut failed = Vec::new();
        for plugin in self.choices.chosen_by_someone().await? {
            if self.programs.is_apart(plugin)
                && !self.programs.is_here(plugin).await
                && let Err(error) = self.programs.download(plugin).await
            {
                failed.push((plugin, error));
            }
        }
        removed.map(|()| failed)
    }
}
