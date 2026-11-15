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

/// What a role may do in a project, as the use cases ask it (D7, D26): one
/// kind of action per row of the project table of `docs/dominio.md`. Use
/// cases ask [`Role::allows`] instead of comparing roles; the other modules
/// (issues, workflow, planning) ask through `CheckProjectPermission`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectAction {
    /// See the project, its issues and reports, and search in it.
    ViewProject,
    /// Create, edit, move and comment on issues, attach files to them and
    /// log time.
    WriteIssues,
    /// Delete issues, and change many at once.
    DeleteIssues,
    /// Manage the sprints and the versions.
    ManagePlanning,
    /// Export the project's data (CSV).
    ExportData,
    /// Import data (CSV). Creating the statuses that are missing also
    /// needs [`Self::ConfigureProject`].
    ImportData,
    /// Configure the project: workflow, board, rules and automation.
    ConfigureProject,
    /// Add and remove members of the project (E3-1), and change their
    /// roles (E3-2).
    ManageMembers,
    /// Manage the project's integrations: its plugins and repositories.
    ManageIntegrations,
    /// Rename or delete the project.
    AdministerProject,
}

impl Role {
    /// The only place that says what each role may do in its project (D26):
    /// one row per action, with a column per role. Both matches are
    /// exhaustive, so a new action or a new role does not compile until its
    /// row, or its column, is decided.
    pub fn allows(self, action: ProjectAction) -> bool {
        use ProjectAction::{
            AdministerProject, ConfigureProject, DeleteIssues, ExportData, ImportData,
            ManageIntegrations, ManageMembers, ManagePlanning, ViewProject, WriteIssues,
        };
        // One row per action: (admin, member, read only).
        let (admin, member, read_only) = match action {
            ViewProject => (true, true, true),
            WriteIssues => (true, true, false),
            DeleteIssues => (true, true, false),
            ManagePlanning => (true, true, false),
            ExportData => (true, true, true),
            ImportData => (true, true, false),
            ConfigureProject => (true, false, false),
            ManageMembers => (true, false, false),
            ManageIntegrations => (true, false, false),
            AdministerProject => (true, false, false),
        };
        match self {
            Self::Admin => admin,
            Self::Member => member,
            Self::ReadOnly => read_only,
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
