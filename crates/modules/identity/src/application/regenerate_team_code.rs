use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::member_allowed_to;
use super::ports::{
    AccountRepository, EventPublisher, OrganizationRepository, SaveOrganizationOutcome,
    SecurityError, StorageError, TeamCodeGenerator,
};
use crate::domain::{AccountId, OrganizationAction, OrganizationId, TeamCode};

/// Why the team code was not regenerated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegenerateTeamCodeError {
    /// Only an active Owner or Admin of the organization regenerates its
    /// code.
    NotAllowed,
    /// The organization, or the actor's own membership, changed while this
    /// was being done: someone else regenerated the code at the same time,
    /// or the actor was expelled, changed role or was deactivated. Nothing
    /// was saved; ask
    /// again, and the authorization is checked anew.
    Changed,
    Storage(StorageError),
    Security(SecurityError),
}

impl From<StorageError> for RegenerateTeamCodeError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for RegenerateTeamCodeError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: the Owner or an Admin replaces the team code of their
/// organization with a new one (E1-8), for instance because it reached
/// someone who should not have it. From then on only the new code admits
/// people; those who already joined stay.
pub struct RegenerateTeamCode<'a, A, O, E, C, G, T> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    team_codes: &'a T,
}

impl<'a, A, O, E, C, G, T> RegenerateTeamCode<'a, A, O, E, C, G, T>
where
    A: AccountRepository,
    O: OrganizationRepository,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
    T: TeamCodeGenerator,
{
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        team_codes: &'a T,
    ) -> Self {
        Self {
            accounts,
            organizations,
            events,
            clock,
            ids,
            team_codes,
        }
    }

    /// `actor` is the Owner or Admin that regenerates the code of
    /// `organization`. Returns the new code, to share it.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<TeamCode, RegenerateTeamCodeError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::RegenerateTeamCode,
        )
        .await?;
        let Some(acting) = allowed else {
            return Err(RegenerateTeamCodeError::NotAllowed);
        };

        // The actor is a member, so the organization exists.
        let found = self.organizations.find_by_id(organization).await?;
        let mut organization = found.ok_or_else(|| {
            RegenerateTeamCodeError::Storage(StorageError {
                message: "a member's organization is not stored".to_owned(),
            })
        })?;
        let team_code = self.team_codes.generate()?;
        let event = organization.regenerate_team_code(
            team_code,
            self.ids.generate(),
            actor,
            self.clock.now(),
        );
        let outcome = self
            .organizations
            .save_organization(&organization, &acting, std::slice::from_ref(&event))
            .await?;
        if outcome == SaveOrganizationOutcome::Stale {
            return Err(RegenerateTeamCodeError::Changed);
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(event).await;
        Ok(organization.team_code().clone())
    }
}
