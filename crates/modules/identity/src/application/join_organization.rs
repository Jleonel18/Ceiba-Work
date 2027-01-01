use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    AccountRepository, EventPublisher, JoinOutcome, OrganizationRepository, StorageError,
};
use crate::domain::{AccountId, OrganizationId, OrganizationMember, ReturnViolation, TeamCode};

/// The organization a person has just joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedOrganization {
    pub id: OrganizationId,
    pub name: String,
}

/// Why the person did not join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinOrganizationError {
    /// The account does not exist or is deactivated.
    NotAllowed,
    /// No organization of this server has that team code.
    InvalidTeamCode,
    /// Already a member, with whatever role: nothing changes.
    AlreadyMember,
    /// Expelled from that organization: the code does not readmit anyone,
    /// only its Owner and its Admins do (E1-7).
    Expelled,
    /// The account changed while joining: its password, or it was
    /// deactivated. Nothing was saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for JoinOrganizationError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<ReturnViolation> for JoinOrganizationError {
    fn from(violation: ReturnViolation) -> Self {
        match violation {
            ReturnViolation::WrongTeamCode => Self::InvalidTeamCode,
            ReturnViolation::Expelled => Self::Expelled,
            ReturnViolation::AlreadyThere => Self::AlreadyMember,
        }
    }
}

/// Use case: a person with an account joins one more organization with its
/// team code, always as a Member, and keeps the ones they have (E18-2). Who
/// left one comes back to it the same way (E18-9).
///
/// It checks no role: there is none yet in that organization, and what the
/// person is in the others does not count. The team code is what admits
/// them, as when registering (E1-2).
pub struct JoinOrganization<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> JoinOrganization<'a, A, O, E, C, G>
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

    /// `actor` is the account that joins; `team_code`, the code as typed.
    pub async fn execute(
        &self,
        actor: AccountId,
        team_code: &str,
    ) -> Result<JoinedOrganization, JoinOrganizationError> {
        let account = self.accounts.find_by_id(actor).await?;
        let Some(account) = account.filter(|account| account.is_active()) else {
            return Err(JoinOrganizationError::NotAllowed);
        };
        let team_code =
            TeamCode::parse(team_code).map_err(|_| JoinOrganizationError::InvalidTeamCode)?;
        let organization = self
            .organizations
            .find_by_team_code(&team_code)
            .await?
            .ok_or(JoinOrganizationError::InvalidTeamCode)?;
        let (event_id, now) = (self.ids.generate(), self.clock.now());
        let stored = self
            .organizations
            .find_member(organization.id(), actor)
            .await?;
        let (member, joined) = match stored {
            Some(mut member) => {
                let joined =
                    organization.take_back_with_code(&team_code, &mut member, event_id, now)?;
                (member, joined)
            }
            None => organization
                .admit_with_code(&team_code, actor, event_id, now)
                .map_err(|_| JoinOrganizationError::InvalidTeamCode)?,
        };
        let outcome = self
            .organizations
            .save_joined_member(&account, &member, &team_code, std::slice::from_ref(&joined))
            .await?;
        match outcome {
            JoinOutcome::Saved => {}
            // Regenerated after it was read: the code no longer admits.
            JoinOutcome::TeamCodeReplaced => return Err(JoinOrganizationError::InvalidTeamCode),
            JoinOutcome::Stale => return Err(JoinOrganizationError::Changed),
            // Another request of the same person got there first, or they
            // were kept from coming back.
            JoinOutcome::AlreadyMember => {
                let there = self
                    .organizations
                    .find_member(organization.id(), actor)
                    .await?;
                return Err(why_not(there.as_ref()));
            }
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(joined).await;
        Ok(JoinedOrganization {
            id: organization.id(),
            name: organization.name().as_str().to_owned(),
        })
    }
}

/// Why someone whose membership is the stored one does not join.
fn why_not(there: Option<&OrganizationMember>) -> JoinOrganizationError {
    match there {
        Some(member) if member.is_expelled() => JoinOrganizationError::Expelled,
        Some(member) if member.is_present() => JoinOrganizationError::AlreadyMember,
        // They joined and left again meanwhile.
        _ => JoinOrganizationError::Changed,
    }
}
