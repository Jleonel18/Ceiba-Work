use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    AccountRepository, EventPublisher, FoundAnotherOutcome, OrganizationRepository, SecurityError,
    StorageError, TeamCodeGenerator,
};
use crate::domain::{
    AccountId, Organization, OrganizationId, OrganizationName, OrganizationNameViolation,
};

/// How many organizations a person may own to found one more, unless whoever
/// runs the server says otherwise (D107).
pub const DEFAULT_MAX_OWNED_ORGANIZATIONS: u32 = 5;

/// The organization a person has just founded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnotherOrganization {
    pub id: OrganizationId,
    pub name: String,
}

/// Why the person did not found an organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundAnotherOrganizationError {
    /// The account does not exist or is deactivated.
    NotAllowed,
    OrganizationName(OrganizationNameViolation),
    /// The person already owns as many as the server lets each one own.
    TooMany,
    /// The account changed while founding: its password, or it was
    /// deactivated. Nothing was saved.
    Changed,
    Storage(StorageError),
    Security(SecurityError),
}

impl From<OrganizationNameViolation> for FoundAnotherOrganizationError {
    fn from(violation: OrganizationNameViolation) -> Self {
        Self::OrganizationName(violation)
    }
}

impl From<StorageError> for FoundAnotherOrganizationError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for FoundAnotherOrganizationError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: a person with an account founds one more organization and
/// becomes its Owner, keeping the ones they have (E18-1).
///
/// It checks no role: the organization does not exist yet, and what the
/// person is in the others does not count. The first one of the server is
/// founded with [`FoundOrganization`](super::FoundOrganization), together
/// with its account.
pub struct FoundAnotherOrganization<'a, A, O, E, C, G, T> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    team_codes: &'a T,
    max_owned: u32,
}

impl<'a, A, O, E, C, G, T> FoundAnotherOrganization<'a, A, O, E, C, G, T>
where
    A: AccountRepository,
    O: OrganizationRepository,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
    T: TeamCodeGenerator,
{
    /// `max_owned` is how many organizations a person may own after
    /// founding this one; with 0 nobody founds any.
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        team_codes: &'a T,
        max_owned: u32,
    ) -> Self {
        Self {
            accounts,
            organizations,
            events,
            clock,
            ids,
            team_codes,
            max_owned,
        }
    }

    /// `actor` is the account that founds it; `name`, the name as typed.
    pub async fn execute(
        &self,
        actor: AccountId,
        name: &str,
    ) -> Result<AnotherOrganization, FoundAnotherOrganizationError> {
        let account = self.accounts.find_by_id(actor).await?;
        let Some(account) = account.filter(|account| account.is_active()) else {
            return Err(FoundAnotherOrganizationError::NotAllowed);
        };
        let name = OrganizationName::new(name)?;
        let team_code = self.team_codes.generate()?;
        let (organization, owner, founded) = Organization::found(
            OrganizationId::new(self.ids.generate()),
            self.ids.generate(),
            name,
            team_code,
            actor,
            self.clock.now(),
        );
        // The repository counts what the person owns: of several at the same
        // time, no more than the ones that fit are saved.
        let outcome = self
            .organizations
            .save_another_founding(
                &account,
                &organization,
                &owner,
                self.max_owned,
                std::slice::from_ref(&founded),
            )
            .await?;
        match outcome {
            FoundAnotherOutcome::Saved => {}
            FoundAnotherOutcome::Stale => return Err(FoundAnotherOrganizationError::Changed),
            FoundAnotherOutcome::TooMany => return Err(FoundAnotherOrganizationError::TooMany),
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(founded).await;
        Ok(AnotherOrganization {
            id: organization.id(),
            name: organization.name().as_str().to_owned(),
        })
    }
}
