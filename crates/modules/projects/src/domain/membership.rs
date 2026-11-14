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

/// What a role may do in a project, as the use cases ask it (D7). The table
/// of `docs/dominio.md` grows here, one action per story that needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectAction {
    /// Add and remove members of the project (E3-1).
    ManageMembers,
}

impl Role {
    /// Whether this role may do `action` in its project.
    pub fn allows(self, action: ProjectAction) -> bool {
        match action {
            ProjectAction::ManageMembers => self == Self::Admin,
        }
    }
}

/// An account's membership of a project: one per account and project.
///
/// It is born with [`crate::domain::Project::create`], for the creator as
/// [`Role::Admin`], or when an admin adds someone to the project
/// ([`crate::domain::Project::add_member`]); [`Self::restore`] only reads one
/// back from storage. Removing someone deletes the membership: its history
/// is in the events (D25).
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
    pub(super) fn new(
        project_id: ProjectId,
        account_id: AccountId,
        role: Role,
        now: Timestamp,
    ) -> Self {
        Self {
            project_id,
            account_id,
            role,
            revision: 1,
            created_at: now,
            updated_at: now,
        }
    }

    /// The same membership with another role, one revision later.
    pub(super) fn with_role(&self, role: Role, now: Timestamp) -> Self {
        Self {
            role,
            revision: self.revision.saturating_add(1),
            updated_at: now,
            ..self.clone()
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
