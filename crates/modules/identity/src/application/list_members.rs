use std::collections::HashMap;

use super::authorization::member_allowed_to;
use super::ports::{AccountRepository, OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationAction, OrganizationId, OrganizationRole};

/// What a member sees of another member of the organization. Never the
/// password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberSummary {
    pub account_id: AccountId,
    pub username: String,
    pub role: OrganizationRole,
    /// Whether the account is active; deactivating is the person's own
    /// decision and holds in the whole server.
    pub active: bool,
    /// Whether the member is expelled from the organization (E1-7). Only
    /// those whose role allows [`OrganizationAction::ExpelMembers`] see the
    /// expelled members, to readmit them.
    pub expelled: bool,
    /// Whether the member left on their own (E18-9). The same people see
    /// them, to keep them from coming back, and nobody sees their email.
    pub left: bool,
    /// Shown only to the person it belongs to and to those whose role allows
    /// [`OrganizationAction::ViewMemberEmails`].
    pub email: Option<String>,
}

/// Why the members were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListMembersError {
    /// Only an active member of the organization sees who belongs to it.
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for ListMembersError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a member sees who belongs to their organization (E1-5).
pub struct ListMembers<'a, A, O> {
    accounts: &'a A,
    organizations: &'a O,
}

impl<'a, A, O> ListMembers<'a, A, O>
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

    /// `actor` is the account that asks, about `organization`. Every member
    /// is listed, active or not, in alphabetical order of username; the
    /// expelled ones and those who left, only to those who may expel.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<Vec<MemberSummary>, ListMembersError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::ViewMembers,
        )
        .await?;
        let Some(actor_member) = allowed else {
            return Err(ListMembersError::NotAllowed);
        };
        let sees_every_email = actor_member
            .role()
            .allows(OrganizationAction::ViewMemberEmails);
        let sees_absent = actor_member.role().allows(OrganizationAction::ExpelMembers);

        let mut members = self.organizations.list_members(organization).await?;
        members.retain(|member| sees_absent || member.is_present());
        let ids: Vec<_> = members.iter().map(|m| m.account_id()).collect();
        let accounts: HashMap<_, _> = self
            .accounts
            .find_by_ids(&ids)
            .await?
            .into_iter()
            .map(|account| (account.id(), account))
            .collect();

        let mut summaries = Vec::with_capacity(members.len());
        for member in members {
            let account = accounts.get(&member.account_id()).ok_or_else(|| {
                ListMembersError::Storage(StorageError {
                    message: "a member's account is not stored".to_owned(),
                })
            })?;
            let shows_email = (sees_every_email && !member.has_left()) || account.id() == actor;
            summaries.push(MemberSummary {
                account_id: account.id(),
                username: account.username().as_str().to_owned(),
                role: member.role(),
                active: account.is_active(),
                expelled: member.is_expelled(),
                left: member.has_left(),
                email: account
                    .email()
                    .filter(|_| shows_email)
                    .map(|email| email.as_str().to_owned()),
            });
        }
        summaries.sort_by(|a, b| a.username.cmp(&b.username));
        Ok(summaries)
    }
}
