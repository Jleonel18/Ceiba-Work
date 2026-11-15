use ceiba_kernel::Timestamp;

use super::project::ProjectId;
use super::references::AccountId;
use super::standing::OrganizationStanding;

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
    /// Add and remove members of the project (E3-1), and change their
    /// roles (E3-2).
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
/// back from storage. An admin may give it another role
/// ([`crate::domain::Project::change_member_role`], E3-2), which keeps its
/// admission. Removing someone deletes the membership: its history
/// is in the events (D25).
///
/// It keeps the admission of its account in the organization when it was
/// granted ([`OrganizationStanding::admission`]). It only counts while the
/// account may work in the organization within that same admission: once
/// expelled, and also once readmitted, whatever was granted before no
/// longer counts, even before it is removed ([`Self::is_valid_under`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Membership {
    project_id: ProjectId,
    account_id: AccountId,
    role: Role,
    admission: u32,
    revision: u32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Membership {
    pub(super) fn new(
        project_id: ProjectId,
        account_id: AccountId,
        role: Role,
        admission: u32,
        now: Timestamp,
    ) -> Self {
        Self {
            project_id,
            account_id,
            role,
            admission,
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
        admission: u32,
        revision: u32,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            project_id,
            account_id,
            role,
            admission,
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

    /// The admission of the account in the organization when this
    /// membership was granted.
    pub fn admission(&self) -> u32 {
        self.admission
    }

    /// Whether this membership counts, given the standing of its account in
    /// the project's organization (D25): the account may work there, and
    /// it was granted within its current admission. A membership granted
    /// before an expulsion stays invalid after a readmission.
    pub fn is_valid_under(&self, standing: &OrganizationStanding) -> bool {
        standing.account_id() == self.account_id
            && standing.may_work()
            && standing.admission() == self.admission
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
