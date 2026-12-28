use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    PluginAccess, PluginChoiceRepository, PluginPrograms, SaveOutcome, StorageError,
};
use super::programs::{missing, remove_unused};
use crate::domain::{AccountId, OrganizationId, Plugin, PluginChoice, Selection};

/// Input of [`ChoosePlugins`].
pub struct ChoosePluginsCommand {
    pub actor: AccountId,
    pub organization: OrganizationId,
    pub selection: Selection,
    /// The revision of the choice the person saw; 0 if there was none.
    pub seen_revision: u32,
}

/// What [`ChoosePlugins`] answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenPlugins {
    /// The choice as it is stored now.
    pub choice: PluginChoice,
    /// Those of it whose program is not on the computer (E11-5).
    pub missing: Vec<Plugin>,
}

/// Why the plugins were not chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoosePluginsError {
    NotAllowed,
    /// The installation does not carry it (E11-1).
    NotInstalled(Plugin),
    /// Someone else chose since the person saw it.
    ChangedMeanwhile,
    Storage(StorageError),
}

impl From<StorageError> for ChoosePluginsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: whoever manages the organization says what Ceiba is for and
/// which plugins it wants, when starting and later (E11-4). The programs of
/// those nobody wants any more go away (E11-7); those it wants now are
/// downloaded by [`super::DownloadPlugin`].
pub struct ChoosePlugins<'a, R, A, P, C, G> {
    choices: &'a R,
    access: &'a A,
    programs: &'a P,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, P, C, G> ChoosePlugins<'a, R, A, P, C, G>
where
    R: PluginChoiceRepository,
    A: PluginAccess,
    P: PluginPrograms,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(choices: &'a R, access: &'a A, programs: &'a P, clock: &'a C, ids: &'a G) -> Self {
        Self {
            choices,
            access,
            programs,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        command: ChoosePluginsCommand,
    ) -> Result<ChosenPlugins, ChoosePluginsError> {
        let choice = self.save(command).await?;
        // The choice is saved whatever happens: a program that could not be
        // removed goes when the application opens (`KeepPrograms`).
        let _ = remove_unused(self.choices, self.programs).await;
        let missing = missing(self.programs, &choice).await;
        Ok(ChosenPlugins { choice, missing })
    }

    async fn save(
        &self,
        command: ChoosePluginsCommand,
    ) -> Result<PluginChoice, ChoosePluginsError> {
        let ChoosePluginsCommand {
            actor,
            organization,
            selection,
            seen_revision,
        } = command;
        if !self.access.may_manage_plugins(actor, organization).await? {
            return Err(ChoosePluginsError::NotAllowed);
        }
        let installed = self.choices.installed();
        if let Some(missing) = selection.plugins().find(|plugin| !installed.has(*plugin)) {
            return Err(ChoosePluginsError::NotInstalled(missing));
        }
        let stored = self.choices.find(organization).await?;
        if stored.as_ref().map_or(0, PluginChoice::revision) != seen_revision {
            return Err(ChoosePluginsError::ChangedMeanwhile);
        }
        let event_id = self.ids.generate();
        let now = self.clock.now();
        let (choice, event) = match stored {
            None => PluginChoice::first(organization, selection, actor, event_id, now),
            Some(stored) => match stored.change(selection, actor, event_id, now) {
                Some(changed) => changed,
                None => return Ok(stored),
            },
        };
        match self.choices.save(&choice, &event).await? {
            SaveOutcome::Saved => Ok(choice),
            SaveOutcome::Stale => Err(ChoosePluginsError::ChangedMeanwhile),
        }
    }
}
