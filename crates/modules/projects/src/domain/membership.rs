use ceiba_kernel::Timestamp;

use super::project::ProjectId;
use super::references::AccountId;

/// Role of an account in a project (D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Configures the project and manages its members. Whoever creates a
    /// project becomes its first one, and a project always keeps one.
    Admin,
    Member,
    ReadOnly,
}

/// An account's membership of a project: one per account and project.
///
/// It is born with [`crate::domain::Project::create`], for the creator as
/// [`Role::Admin`]; [`Self::restore`] only reads one back from storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Membership {
    project_id: ProjectId,
    account_id: AccountId,
    role: Role,
    revision: u32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Membership {
    pub(super) fn admin_of_new_project(
        project_id: ProjectId,
        account_id: AccountId,
        now: Timestamp,
    ) -> Self {
        Self {
            project_id,
            account_id,
            role: Role::Admin,
            revision: 1,
            created_at: now,
            updated_at: now,
        }
    }

    /// Rebuilds a membership that is already stored, without checks or
    /// events.
    pub fn restore(
        project_id: ProjectId,
        account_id: AccountId,
        role: Role,
        revision: u32,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            project_id,
            account_id,
            role,
            revision,
            created_at,
            updated_at,
        }
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    pub fn role(&self) -> Role {
        self.role
    }

    /// Starts at 1 and grows by one with every change (optimistic locking).
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// When the account joined the project.
    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}
