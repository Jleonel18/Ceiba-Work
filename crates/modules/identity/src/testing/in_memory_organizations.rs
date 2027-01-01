use std::sync::{Arc, Mutex, MutexGuard};

use super::in_memory::{State, Taken, yield_now};
use crate::application::ports::{
    FoundAnotherOutcome, FoundingOutcome, JoinOutcome, OrganizationRepository,
    RegisterMemberOutcome, SaveMemberOutcome, SaveOrganizationOutcome, StorageError,
    TransferOutcome,
};
use crate::domain::{
    Account, AccountId, IdentityEvent, Organization, OrganizationId, OrganizationMember,
    OrganizationRole, OwnershipTransfer, OwnershipTransferId, TeamCode,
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
    /// another organization, whoever its owner is.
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

/// Whether the transfer is stored for the organization of `member`.
fn has_transfer(state: &State, transfer: OwnershipTransferId, member: &OrganizationMember) -> bool {
    state
        .transfers
        .iter()
        .any(|t| t.id() == transfer && t.organization_id() == member.organization_id())
}

/// Whether the account of the recipient still has the credential version it
/// was offered the ownership with.
fn same_credentials(state: &State, transfer: &OwnershipTransfer) -> bool {
    state.accounts.iter().any(|account| {
        account.id() == transfer.recipient()
            && account.credential_version() == transfer.recipient_credentials()
    })
}

/// An offer is saved with the two memberships it is between: anything else
/// is a mistake of the caller.
fn check_offer_is_between(
    transfer: &OwnershipTransfer,
    owner: &OrganizationMember,
    recipient: &OrganizationMember,
) -> Result<(), StorageError> {
    let between = owner.organization_id() == transfer.organization_id()
        && recipient.organization_id() == transfer.organization_id()
        && owner.account_id() == transfer.offered_by()
        && recipient.account_id() == transfer.recipient();
    if between {
        return Ok(());
    }
    Err(StorageError {
        message: "the transfer is not between these members".to_owned(),
    })
}

/// A handover leaves an Admin and an Owner of one organization: anything
/// else is a mistake of the caller.
fn check_handover(
    previous_owner: &OrganizationMember,
    new_owner: &OrganizationMember,
) -> Result<(), StorageError> {
    let valid = previous_owner.organization_id() == new_owner.organization_id()
        && previous_owner.account_id() != new_owner.account_id()
        && previous_owner.role() == OrganizationRole::Admin
        && new_owner.role() == OrganizationRole::Owner;
    if valid {
        return Ok(());
    }
    Err(StorageError {
        message: "a handover leaves an admin and an owner of one organization".to_owned(),
    })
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

    async fn save_another_founding(
        &self,
        account: &Account,
        organization: &Organization,
        owner: &OrganizationMember,
        max_owned: u32,
        events: &[IdentityEvent],
    ) -> Result<FoundAnotherOutcome, StorageError> {
        check_belongs(account, owner, Some(organization.id()))?;
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state();
        if !state.account_unchanged(account) {
            return Ok(FoundAnotherOutcome::Stale);
        }
        let owned = state
            .members
            .iter()
            .filter(|stored| {
                stored.account_id() == account.id() && stored.role() == OrganizationRole::Owner
            })
            .count();
        if owned >= usize::try_from(max_owned).unwrap_or(usize::MAX) {
            return Ok(FoundAnotherOutcome::TooMany);
        }
        // As the keys of a database would.
        let taken = state.organizations.iter().any(|stored| {
            stored.id() == organization.id() || stored.team_code().matches(organization.team_code())
        });
        if taken {
            return Err(StorageError {
                message: "the organization or its team code is already stored".to_owned(),
            });
        }
        // Events first: if they cannot be stored, nothing else is either.
        state.append(events)?;
        state.organizations.push(organization.clone());
        state.members.push(owner.clone());
        Ok(FoundAnotherOutcome::Saved)
    }

    async fn save_joined_member(
        &self,
        account: &Account,
        member: &OrganizationMember,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> Result<JoinOutcome, StorageError> {
        check_belongs(account, member, None)?;
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state();
        if !state.account_unchanged(account) {
            return Ok(JoinOutcome::Stale);
        }
        let Some(organization) = state
            .organizations
            .iter()
            .find(|o| o.id() == member.organization_id())
        else {
            return Err(not_stored("the organization"));
        };
        if !organization.team_code().matches(team_code) {
            return Ok(JoinOutcome::TeamCodeReplaced);
        }
        let there = state.members.iter().position(|stored| {
            stored.organization_id() == member.organization_id()
                && stored.account_id() == member.account_id()
        });
        match there {
            None => {
                state.append(events)?;
                state.members.push(member.clone());
            }
            // Who left comes back over the membership that was read.
            Some(at)
                if state.members[at].has_left()
                    && state.members[at].revision().checked_add(1) == Some(member.revision()) =>
            {
                state.append(events)?;
                state.members[at] = member.clone();
            }
            Some(_) => return Ok(JoinOutcome::AlreadyMember),
        }
        Ok(JoinOutcome::Saved)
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

    async fn find_ownership_transfer(
        &self,
        organization_id: OrganizationId,
    ) -> Result<Option<OwnershipTransfer>, StorageError> {
        let state = self.state();
        Ok(state
            .transfers
            .iter()
            .find(|t| t.organization_id() == organization_id)
            .cloned())
    }

    async fn save_ownership_offer(
        &self,
        transfer: &OwnershipTransfer,
        replaced: Option<OwnershipTransferId>,
        owner: &OrganizationMember,
        recipient: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        check_offer_is_between(transfer, owner, recipient)?;
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state();
        if !state.actor_unchanged(owner)
            || !state.actor_unchanged(recipient)
            || !same_credentials(&state, transfer)
        {
            return Ok(TransferOutcome::Stale);
        }
        let another = state
            .transfers
            .iter()
            .any(|t| t.organization_id() == transfer.organization_id() && Some(t.id()) != replaced);
        if another {
            return Ok(TransferOutcome::Stale);
        }
        state.append(events)?;
        state
            .transfers
            .retain(|t| t.organization_id() != transfer.organization_id());
        state.transfers.push(transfer.clone());
        Ok(TransferOutcome::Saved)
    }

    async fn end_ownership_transfer(
        &self,
        transfer: OwnershipTransferId,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        yield_now().await;
        let mut state = self.state();
        if !state.actor_unchanged(actor) || !has_transfer(&state, transfer, actor) {
            return Ok(TransferOutcome::Stale);
        }
        state.append(events)?;
        state.transfers.retain(|t| t.id() != transfer);
        Ok(TransferOutcome::Saved)
    }

    async fn save_ownership_handover(
        &self,
        transfer: OwnershipTransferId,
        previous_owner: &OrganizationMember,
        new_owner: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        check_handover(previous_owner, new_owner)?;
        yield_now().await;
        let mut state = self.state();
        let same = |a: &OrganizationMember, b: &OrganizationMember| {
            a.organization_id() == b.organization_id() && a.account_id() == b.account_id()
        };
        let one_behind = |member: &OrganizationMember| {
            state.members.iter().find(|stored| {
                same(stored, member) && stored.revision().checked_add(1) == Some(member.revision())
            })
        };
        let from_the_owner = one_behind(previous_owner)
            .is_some_and(|stored| stored.role() == OrganizationRole::Owner);
        let accepted = one_behind(new_owner).is_some_and(|stored| state.actor_unchanged(stored));
        let still_theirs = state
            .transfers
            .iter()
            .any(|t| t.id() == transfer && same_credentials(&state, t));
        if !from_the_owner
            || !accepted
            || !still_theirs
            || !has_transfer(&state, transfer, new_owner)
        {
            return Ok(TransferOutcome::Stale);
        }
        state.append(events)?;
        state.transfers.retain(|t| t.id() != transfer);
        state
            .members
            .retain(|m| !same(m, previous_owner) && !same(m, new_owner));
        state.members.push(previous_owner.clone());
        state.members.push(new_owner.clone());
        Ok(TransferOutcome::Saved)
    }
}
