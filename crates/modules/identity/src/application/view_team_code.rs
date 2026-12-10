use super::authorization::member_allowed_to;
use super::ports::{AccountRepository, OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationAction, OrganizationId, TeamCode};

/// Why the team code was not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewTeamCodeError {
    /// Only an active Owner or Admin of the organization sees its code.
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for ViewTeamCodeError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: the Owner or an Admin reads the team code of their
/// organization to share it with the people who should join (E1-2).
pub struct ViewTeamCode<'a, A, O> {
    accounts: &'a A,
    organizations: &'a O,
}

impl<'a, A, O> ViewTeamCode<'a, A, O>
where
    A: AccountRepository,
    O: OrganizationRepository,
{
    pub fn new(accounts: &'a A, organizations: &'a O) -> Self {
        Self {
            accounts,
            organizations,
        }
    }

    /// `actor` is the account that asks, about `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<TeamCode, ViewTeamCodeError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::ViewTeamCode,
        )
        .await?;
        if allowed.is_none() {
            return Err(ViewTeamCodeError::NotAllowed);
        }

        // The actor is a member, so the organization exists.
        let found = self.organizations.find_by_id(organization).await?;
        let organization = found.ok_or_else(|| {
            ViewTeamCodeError::Storage(StorageError {
                message: "a member's organization is not stored".to_owned(),
            })
        })?;
        Ok(organization.team_code().clone())
    }
}
