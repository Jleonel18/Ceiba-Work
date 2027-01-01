use std::collections::{HashMap, HashSet};
use std::future::poll_fn;
use std::sync::{Arc, Mutex};
use std::task::Poll;

use super::in_memory_event_inbox::InMemoryIdentityEventInbox;
use super::in_memory_organizations::InMemoryOrganizationRepository;
use super::in_memory_password_resets::InMemoryPasswordResetRepository;
use crate::application::ports::{AccountRepository, SaveOutcome, StorageError};
use crate::domain::{
    Absence, Account, AccountId, IdentityEvent, Organization, OrganizationMember, OrganizationRole,
    OwnershipTransfer, PasswordReset, Username,
};

/// Hands control to the other tasks once, as a real database call would.
/// Without it two registrations "at the same time" would run one after the
/// other and no scenario could catch a race.
pub(super) async fn yield_now() {
    let mut yielded = false;
    poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// Which unique value of a new account another account already has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Taken {
    Username,
    Email,
}

/// Everything the identity module stores, in one place, so that accounts,
/// organizations, members, codes to reset a password and events change
/// together, as in one database.
#[derive(Debug, Default)]
pub(super) struct State {
    pub(super) accounts: Vec<Account>,
    pub(super) events: Vec<IdentityEvent>,
    pub(super) organizations: Vec<Organization>,
    pub(super) members: Vec<OrganizationMember>,
    /// One per organization at most.
    pub(super) transfers: Vec<OwnershipTransfer>,
    pub(super) resets: Vec<PasswordReset>,
    /// The events each subscriber has acknowledged: (subscriber, event).
    pub(super) delivered: HashSet<(&'static str, ceiba_kernel::Id)>,
    /// The failures of each subscriber on each event: (subscriber, event) to
    /// (failures so far, not to be tried again before).
    pub(super) failures: HashMap<(&'static str, ceiba_kernel::Id), (u32, ceiba_kernel::Timestamp)>,
}

impl State {
    /// Saves the changes of a stored account, as [`AccountRepository::save`].
    fn save_account(
        &mut self,
        account: &Account,
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        // Only an account already stored is updated, and a copy read before
        // a password change does not overwrite it.
        let Some(position) = self.accounts.iter().position(|stored| {
            let version = stored.credential_version();
            let same_password = version == account.credential_version()
                && stored.password_hash() == account.password_hash();
            let next_password = version.checked_add(1) == Some(account.credential_version());
            stored.id() == account.id() && (same_password || next_password)
        }) else {
            return Ok(SaveOutcome::Stale);
        };
        if self.accounts[position].username() != account.username() {
            return Err(StorageError {
                message: "the username of an account does not change".to_owned(),
            });
        }
        if self.taken_by_another(account) == Some(Taken::Email) {
            return Ok(SaveOutcome::EmailTaken);
        }
        // Events first: if they cannot be stored, the account is not either.
        self.append(events)?;
        self.accounts[position] = account.clone();
        Ok(SaveOutcome::Saved)
    }

    /// Whether another account already has the username or the email of
    /// `account`. The username is reported first.
    pub(super) fn taken_by_another(&self, account: &Account) -> Option<Taken> {
        let others = || self.accounts.iter().filter(|a| a.id() != account.id());
        if others().any(|a| a.username() == account.username()) {
            return Some(Taken::Username);
        }
        let email = account.email()?;
        others()
            .any(|a| a.email() == Some(email))
            .then_some(Taken::Email)
    }

    /// Whether the stored account is active and has the credential version of
    /// this copy. Called under the lock, together with the write it guards.
    pub(super) fn account_unchanged(&self, account: &Account) -> bool {
        self.accounts.iter().any(|stored| {
            stored.id() == account.id()
                && stored.is_active()
                && stored.credential_version() == account.credential_version()
        })
    }

    /// Whether `actor`, the membership a change was authorized with, is
    /// still the stored one: at the same revision, present, and with
    /// its account active. Called under the lock, together with the write
    /// it guards.
    pub(super) fn actor_unchanged(&self, actor: &OrganizationMember) -> bool {
        let membership = self.members.iter().any(|m| {
            m.organization_id() == actor.organization_id()
                && m.account_id() == actor.account_id()
                && m.revision() == actor.revision()
                && m.is_present()
        });
        membership
            && self
                .accounts
                .iter()
                .any(|a| a.id() == actor.account_id() && a.is_active())
    }

    /// Stores the events, or none of them if any identifier is repeated.
    pub(super) fn append(&mut self, events: &[IdentityEvent]) -> Result<(), StorageError> {
        let mut stored = self.events.clone();
        for event in events {
            if stored.iter().any(|other| other.id() == event.id()) {
                return Err(StorageError {
                    message: format!("event {} is already stored", event.id()),
                });
            }
            stored.push(event.clone());
        }
        self.events = stored;
        Ok(())
    }
}

/// Keeps accounts and their events in memory instead of a database. Clones
/// share the same storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryAccountRepository {
    // One lock for everything, so an account and its events change together.
    // Shared with the organizations of the same storage.
    state: Arc<Mutex<State>>,
}

impl InMemoryAccountRepository {
    /// The organizations of the same storage: what one stores, the other
    /// sees, as two repositories of one database.
    pub fn organizations(&self) -> InMemoryOrganizationRepository {
        InMemoryOrganizationRepository::new(Arc::clone(&self.state))
    }

    /// The codes to reset a password of the same storage: issuing one
    /// checks the issuer's membership in the same step.
    pub fn password_resets(&self) -> InMemoryPasswordResetRepository {
        InMemoryPasswordResetRepository::new(Arc::clone(&self.state))
    }

    /// The events of the same storage, as a subscriber reads them (D29).
    pub fn event_inbox(&self) -> InMemoryIdentityEventInbox {
        InMemoryIdentityEventInbox::new(Arc::clone(&self.state))
    }

    /// Stores events as they are, with no account, no membership and none of
    /// the rules of the port: a shortcut for tests that need many events
    /// pending without making them happen.
    pub fn append_events_directly(&self, events: &[IdentityEvent]) {
        self.state.lock().unwrap().events.extend_from_slice(events);
    }

    /// Every event stored so far, in order.
    pub fn stored_events(&self) -> Vec<IdentityEvent> {
        self.state.lock().unwrap().events.clone()
    }

    /// Stores an account as it is, with no event, no membership and none of
    /// the rules of the port: a shortcut for tests that need an account of
    /// no organization, or one in a state no use case reaches yet.
    pub fn insert_account_directly(&self, account: &Account) {
        let mut state = self.state.lock().unwrap();
        state.accounts.retain(|stored| stored.id() != account.id());
        state.accounts.push(account.clone());
    }

    /// How many accounts are stored, active or not.
    pub fn account_count(&self) -> usize {
        self.state.lock().unwrap().accounts.len()
    }
}

impl AccountRepository for InMemoryAccountRepository {
    async fn find_by_id(&self, id: AccountId) -> Result<Option<Account>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state.accounts.iter().find(|a| a.id() == id).cloned())
    }

    async fn find_by_username(&self, username: &Username) -> Result<Option<Account>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .accounts
            .iter()
            .find(|a| a.username() == username)
            .cloned())
    }

    async fn save(
        &self,
        account: &Account,
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state.lock().unwrap();
        state.save_account(account, events)
    }

    async fn save_password_reset(
        &self,
        account: &Account,
        memberships: &[OrganizationMember],
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        yield_now().await;
        let mut state = self.state.lock().unwrap();
        let refused = state
            .members
            .iter()
            .filter(|member| member.account_id() == account.id())
            .any(|member| {
                let known = memberships.iter().any(|known| {
                    known.organization_id() == member.organization_id() && known.is_present()
                });
                // Who left since it was checked has nobody there to reset it.
                let stands = match member.absence() {
                    None => known,
                    Some(Absence::Expelled { .. }) => true,
                    Some(Absence::Left { .. }) => !known,
                };
                member.role() == OrganizationRole::Owner || !stands
            });
        if refused {
            return Ok(SaveOutcome::Stale);
        }
        state.save_account(account, events)
    }

    async fn save_activation(
        &self,
        account: &Account,
        memberships: &[OrganizationMember],
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        if memberships.iter().any(|m| m.account_id() != account.id()) {
            return Err(StorageError {
                message: "a membership of another account".to_owned(),
            });
        }
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state.lock().unwrap();
        let stored: Vec<_> = state
            .members
            .iter()
            .filter(|m| m.account_id() == account.id())
            .collect();
        let all_one_behind = stored.len() == memberships.len()
            && memberships.iter().all(|member| {
                stored.iter().any(|stored| {
                    stored.organization_id() == member.organization_id()
                        && stored.revision().checked_add(1) == Some(member.revision())
                })
            });
        if !all_one_behind {
            return Ok(SaveOutcome::Stale);
        }
        let outcome = state.save_account(account, events)?;
        if outcome == SaveOutcome::Saved {
            state.members.retain(|m| m.account_id() != account.id());
            state.members.extend_from_slice(memberships);
        }
        Ok(outcome)
    }

    async fn find_by_ids(&self, ids: &[AccountId]) -> Result<Vec<Account>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .accounts
            .iter()
            .filter(|a| ids.contains(&a.id()))
            .cloned()
            .collect())
    }

    async fn find_local(&self) -> Result<Option<Account>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .accounts
            .iter()
            .filter(|a| a.is_local())
            .min_by_key(|a| (a.created_at(), a.id().as_id()))
            .cloned())
    }
}
