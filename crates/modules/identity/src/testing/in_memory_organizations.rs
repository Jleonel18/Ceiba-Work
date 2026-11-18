use std::sync::{Arc, Mutex, MutexGuard};

use super::in_memory::{State, Taken, yield_now};
use crate::application::ports::{
    FoundingOutcome, OrganizationRepository, RegisterMemberOutcome, SaveMemberOutcome,
    SaveOrganizationOutcome, StorageError,
};
use crate::domain::{
    Account, AccountId, IdentityEvent, Organization, OrganizationId, OrganizationMember,
    OrganizationRole, TeamCode,
};

/// Keeps organizations and their members in memory instead of a database,
/// in the same state as the accounts of
/// [`InMemoryAccountRepository`](super::InMemoryAccountRepository); get it
/// with its `organizations()`.
#[derive(Debug, Clone)]
pub struct InMemoryOrganizationRepository {
    state: Arc<Mutex<State>>,
}

impl InMemoryOrganizationRepository {
    pub(super) fn new(state: Arc<Mutex<State>>) -> Self {
        Self { state }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// How many organizations are stored.
    pub fn organization_count(&self) -> usize {
        self.state().organizations.len()
    }

    /// Stores an organization and its members as they are, with no event
    /// and none of the rules of the port: a shortcut for tests that need
    /// another organization, which nothing can found yet (E18).
    pub fn insert_directly(&self, organization: &Organization, members: &[OrganizationMember]) {
        let mut state = self.state();
        state.organizations.push(organization.clone());
        state.members.extend_from_slice(members);
    }
}

fn not_stored(what: &str) -> StorageError {
    StorageError {
        message: format!("{what} is not stored"),
    }
}

/// A membership saved together with a new account must be that account's,
/// in that organization: anything else is a mistake of the caller.
fn check_belongs(
    account: &Account,
    member: &OrganizationMember,
    organization_id: Option<OrganizationId>,
) -> Result<(), StorageError> {
    let wrong_organization = organization_id.is_some_and(|id| id != member.organization_id());
    if member.account_id() != account.id() || wrong_organization {
        return Err(StorageError {
            message: "the membership does not belong to the new account".to_owned(),
        });
    }
    Ok(())
}

/// As the keys of a database would: an identifier is stored once.
fn check_account_is_new(state: &State, account: &Account) -> Result<(), StorageError> {
    if state.accounts.iter().any(|a| a.id() == account.id()) {
        return Err(StorageError {
            message: format!("account {} is already stored", account.id().as_id()),
        });
    }
    Ok(())
}

impl OrganizationRepository for InMemoryOrganizationRepository {
    async fn save_founding(
        &self,
        account: &Account,
        organization: &Organization,
        owner: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<FoundingOutcome, StorageError> {
        check_belongs(account, owner, Some(organization.id()))?;
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state();
        if !state.organizations.is_empty() {
            return Ok(FoundingOutcome::NotFirst);
        }
        match state.taken_by_another(account) {
            Some(Taken::Username) => return Ok(FoundingOutcome::UsernameTaken),
            Some(Taken::Email) => return Ok(FoundingOutcome::EmailTaken),
            None => {}
        }
        check_account_is_new(&state, account)?;
        // Events first: if they cannot be stored, nothing else is either.
        state.append(events)?;
        state.accounts.push(account.clone());
        state.organizations.push(organization.clone());
        state.members.push(owner.clone());
        Ok(FoundingOutcome::Saved)
    }

    async fn register_member(
        &self,
        account: &Account,
        member: &OrganizationMember,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> Result<RegisterMemberOutcome, StorageError> {
        check_belongs(account, member, None)?;
        yield_now().await;
        // Check and save under the same lock, with no await in between. The
        // team code goes first, so nothing else is revealed without it.
        let mut state = self.state();
        let Some(organization) = state
            .organizations
            .iter()
            .find(|o| o.id() == member.organization_id())
        else {
            return Err(not_stored("the organization"));
        };
        if !organization.team_code().matches(team_code) {
            return Ok(RegisterMemberOutcome::TeamCodeReplaced);
        }
        match state.taken_by_another(account) {
            Some(Taken::Username) => return Ok(RegisterMemberOutcome::UsernameTaken),
            Some(Taken::Email) => return Ok(RegisterMemberOutcome::EmailTaken),
            None => {}
        }
        check_account_is_new(&state, account)?;
        state.append(events)?;
        state.accounts.push(account.clone());
        state.members.push(member.clone());
        Ok(RegisterMemberOutcome::Saved)
    }

    async fn find_by_id(&self, id: OrganizationId) -> Result<Option<Organization>, StorageError> {
        let state = self.state();
        Ok(state.organizations.iter().find(|o| o.id() == id).cloned())
    }

    async fn has_any(&self) -> Result<bool, StorageError> {
        Ok(!self.state().organizations.is_empty())
    }

    async fn save_organization(
        &self,
        organization: &Organization,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<SaveOrganizationOutcome, StorageError> {
        if actor.organization_id() != organization.id() {
            return Err(StorageError {
                message: "the actor is a member of another organization".to_owned(),
            });
        }
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state();
        if !state.actor_unchanged(actor) {
            return Ok(SaveOrganizationOutcome::Stale);
        }
        let next = state
            .organizations
            .iter()
            .find(|o| o.id() == organization.id())
            .and_then(|stored| stored.revision().checked_add(1));
        if next != Some(organization.revision()) {
            return Ok(SaveOrganizationOutcome::Stale);
        }
        let code_taken = state.organizations.iter().any(|o| {
            o.id() != organization.id() && o.team_code().matches(organization.team_code())
        });
        if code_taken {
            return Err(StorageError {
                message: "another organization has that team code".to_owned(),
            });
        }
        state.append(events)?;
        state.organizations.retain(|o| o.id() != organization.id());
        state.organizations.push(organization.clone());
        Ok(SaveOrganizationOutcome::Saved)
    }

    async fn find_by_team_code(
        &self,
        team_code: &TeamCode,
    ) -> Result<Option<Organization>, StorageError> {
        let state = self.state();
        Ok(state
            .organizations
            .iter()
            .find(|o| o.team_code().matches(team_code))
            .cloned())
    }

    async fn find_member(
        &self,
        organization_id: OrganizationId,
        account_id: AccountId,
    ) -> Result<Option<OrganizationMember>, StorageError> {
        let state = self.state();
        Ok(state
            .members
            .iter()
            .find(|m| m.organization_id() == organization_id && m.account_id() == account_id)
            .cloned())
    }

    async fn list_members(
        &self,
        organization_id: OrganizationId,
    ) -> Result<Vec<OrganizationMember>, StorageError> {
        let state = self.state();
        Ok(state
            .members
            .iter()
            .filter(|m| m.organization_id() == organization_id)
            .cloned()
            .collect())
    }

    async fn memberships_of(
        &self,
        account_id: AccountId,
    ) -> Result<Vec<OrganizationMember>, StorageError> {
        let state = self.state();
        Ok(state
            .members
            .iter()
            .filter(|m| m.account_id() == account_id)
            .cloned()
            .collect())
    }

    async fn save_member(
        &self,
        member: &OrganizationMember,
        actor: Option<&OrganizationMember>,
        events: &[IdentityEvent],
    ) -> Result<SaveMemberOutcome, StorageError> {
        if actor.is_some_and(|actor| actor.organization_id() != member.organization_id()) {
            return Err(StorageError {
                message: "the actor is a member of another organization".to_owned(),
            });
        }
        yield_now().await;
        // Check and save under the same lock, with no await in between. The
        // actor is checked against the members as they are before this
        // change, also when it changes its own membership.
        let mut state = self.state();
        if actor.is_some_and(|actor| !state.actor_unchanged(actor)) {
            return Ok(SaveMemberOutcome::Stale);
        }
        let same = |m: &OrganizationMember| {
            m.organization_id() == member.organization_id() && m.account_id() == member.account_id()
        };
        let next = state
            .members
            .iter()
            .find(|m| same(m))
            .and_then(|stored| stored.revision().checked_add(1));
        if next != Some(member.revision()) {
            return Ok(SaveMemberOutcome::Stale);
        }
        let loses_owner = member.role() != OrganizationRole::Owner
            && state
                .members
                .iter()
                .any(|m| same(m) && m.role() == OrganizationRole::Owner);
        if loses_owner {
            return Err(StorageError {
                message: "an organization never loses its owner".to_owned(),
            });
        }
        let second_owner = member.role() == OrganizationRole::Owner
            && state.members.iter().any(|m| {
                m.organization_id() == member.organization_id()
                    && m.account_id() != member.account_id()
                    && m.role() == OrganizationRole::Owner
            });
        if second_owner {
            return Err(StorageError {
                message: "an organization has exactly one owner".to_owned(),
            });
        }
        state.append(events)?;
        state.members.retain(|m| !same(m));
        state.members.push(member.clone());
        Ok(SaveMemberOutcome::Saved)
    }
}
