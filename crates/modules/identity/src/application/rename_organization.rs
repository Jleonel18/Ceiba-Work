use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::member_allowed_to;
use super::ports::{
    AccountRepository, EventPublisher, OrganizationRepository, SaveOrganizationOutcome,
    StorageError,
};
use crate::domain::{
    AccountId, NameChangedMeanwhile, OrganizationAction, OrganizationId, OrganizationName,
    OrganizationNameViolation,
};

/// How many times a rename is tried when something else about the
/// organization, or the actor's membership, is saved first. Each failure
/// means that another change was saved, so in practice the second one fits.
const ATTEMPTS: usize = 5;

/// Why the organization was not renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameOrganizationError {
    /// Only an active Owner or Admin of the organization renames it.
    NotAllowed,
    OrganizationName(OrganizationNameViolation),
    /// Someone changed the name meanwhile, and the actor's role does not
    /// prevail over it. Nothing was saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for RenameOrganizationError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<OrganizationNameViolation> for RenameOrganizationError {
    fn from(violation: OrganizationNameViolation) -> Self {
        Self::OrganizationName(violation)
    }
}

impl From<NameChangedMeanwhile> for RenameOrganizationError {
    fn from(_: NameChangedMeanwhile) -> Self {
        Self::Changed
    }
}

/// The organization with the name it has now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamedOrganization {
    pub id: OrganizationId,
    pub name: String,
}

/// Use case: the Owner or an Admin changes the name of their organization
/// (E18-8, D108). Of the Owner and an Admin at once, the Owner's name stays,
/// whichever came first; of two Admins, the second is told.
pub struct RenameOrganization<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> RenameOrganization<'a, A, O, E, C, G>
where
    A: AccountRepository,
    O: OrganizationRepository,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            organizations,
            events,
            clock,
            ids,
        }
    }

    /// `actor` changes to `name` the name of `organization`, which they saw
    /// as `seen`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        name: &str,
        seen: &str,
    ) -> Result<RenamedOrganization, RenameOrganizationError> {
        for _ in 0..ATTEMPTS {
            // Every time: whoever lost the authority meanwhile is refused.
            let allowed = member_allowed_to(
                self.accounts,
                self.organizations,
                actor,
                organization,
                OrganizationAction::Rename,
            )
            .await?;
            let Some(acting) = allowed else {
                return Err(RenameOrganizationError::NotAllowed);
            };
            let name = OrganizationName::new(name)?;

            // The actor is a member, so the organization exists.
            let found = self.organizations.find_by_id(organization).await?;
            let mut found = found.ok_or_else(|| StorageError {
                message: "a member's organization is not stored".to_owned(),
            })?;
            let event = found.rename(
                name,
                seen,
                &acting,
                || self.ids.generate(),
                self.clock.now(),
            )?;
            let renamed = RenamedOrganization {
                id: found.id(),
                name: found.name().as_str().to_owned(),
            };
            let Some(event) = event else {
                return Ok(renamed);
            };
            let outcome = self
                .organizations
                .save_organization(&found, &acting, std::slice::from_ref(&event))
                .await?;
            if outcome == SaveOrganizationOutcome::Saved {
                // Best effort: the event is already stored.
                let _ = self.events.publish(event).await;
                return Ok(renamed);
            }
        }
        Err(RenameOrganizationError::Changed)
    }
}
