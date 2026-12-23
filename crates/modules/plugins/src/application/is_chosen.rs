use super::ports::{PluginChoiceRepository, StorageError};
use crate::domain::{OrganizationId, Plugin, ProjectId};

/// Query use case for the plugins themselves (D72): whether an organization
/// chose one that is installed, so it works for it. No actor: the plugin asks, not a person,
/// and it only says yes or no.
pub struct IsPluginChosen<'a, R> {
    choices: &'a R,
}

impl<'a, R: PluginChoiceRepository> IsPluginChosen<'a, R> {
    pub fn new(choices: &'a R) -> Self {
        Self { choices }
    }

    pub async fn execute(
        &self,
        organization: OrganizationId,
        plugin: Plugin,
    ) -> Result<bool, StorageError> {
        let choice = self.choices.find(organization).await?;
        Ok(choice.is_some_and(|choice| choice.selection().has(plugin)))
    }
}

/// The same question about one project (E11-3): whether its organization
/// chose the plugin and the project did not turn it off.
pub struct IsPluginOn<'a, R> {
    choices: &'a R,
}

impl<'a, R: PluginChoiceRepository> IsPluginOn<'a, R> {
    pub fn new(choices: &'a R) -> Self {
        Self { choices }
    }

    pub async fn execute(
        &self,
        organization: OrganizationId,
        project: ProjectId,
        plugin: Plugin,
    ) -> Result<bool, StorageError> {
        let chosen = IsPluginChosen::new(self.choices)
            .execute(organization, plugin)
            .await?;
        Ok(chosen && !self.choices.off_in(project).await?.contains(&plugin))
    }
}
