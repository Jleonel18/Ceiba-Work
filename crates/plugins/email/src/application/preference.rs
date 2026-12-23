use super::ports::{Core, PreferenceRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, Preference};

/// Why the emails of a person were not shown or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreferenceError {
    /// The actor may not work in the organization.
    NotAllowed,
    /// The organization does not use the plugin.
    Off,
    Storage(StorageError),
}

impl From<StorageError> for PreferenceError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// What a person sees of their emails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmailSettings {
    /// The organization does not use the plugin.
    Off,
    On {
        preference: Preference,
        /// Where they go; `None` if the account has no address.
        address: Option<String>,
    },
}

/// Use case: each person sees what they get by email (E15-3).
pub struct ViewEmailSettings<'a, R, C> {
    preferences: &'a R,
    core: &'a C,
}

impl<'a, R: PreferenceRepository, C: Core> ViewEmailSettings<'a, R, C> {
    pub fn new(preferences: &'a R, core: &'a C) -> Self {
        Self { preferences, core }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<EmailSettings, PreferenceError> {
        if !self.core.belongs(actor, organization).await? {
            return Err(PreferenceError::NotAllowed);
        }
        if !self.core.is_chosen(organization).await? {
            return Ok(EmailSettings::Off);
        }
        let preference = self.preferences.find(actor, organization).await?;
        Ok(EmailSettings::On {
            preference: preference.unwrap_or_default(),
            address: self.core.address(actor).await?,
        })
    }
}

/// Use case: each person chooses whether they get emails and in which
/// language (E15-3). It is theirs alone, so nobody is told: like what is
/// read in the bell, it is not a change of the work of the organization.
pub struct ChangePreference<'a, R, C> {
    preferences: &'a R,
    core: &'a C,
}

impl<'a, R: PreferenceRepository, C: Core> ChangePreference<'a, R, C> {
    pub fn new(preferences: &'a R, core: &'a C) -> Self {
        Self { preferences, core }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        preference: Preference,
    ) -> Result<(), PreferenceError> {
        if !self.core.belongs(actor, organization).await? {
            return Err(PreferenceError::NotAllowed);
        }
        if !self.core.is_chosen(organization).await? {
            return Err(PreferenceError::Off);
        }
        self.preferences
            .save(actor, organization, preference)
            .await?;
        Ok(())
    }
}
