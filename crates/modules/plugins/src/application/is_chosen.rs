use super::ports::{PluginChoiceRepository, StorageError};
use crate::domain::{OrganizationId, Plugin};

/// Query use case for the plugins themselves (D72): whether an organization
/// chose one, so it works for it. No actor: the plugin asks, not a person,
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
        Ok(choice.is_some_and(|choice| {
            let mut chosen = choice.selection().plugins();
            chosen.any(|chosen| chosen == plugin)
        }))
    }
}
