use ceiba_kernel::{Id, Language, Timestamp};

use super::membership::Role;
use super::project::{ProjectDescription, ProjectId, ProjectKey, ProjectName};
use super::references::{AccountId, OrganizationId};
use super::rules::ProjectRules;
use super::template::ProjectTemplate;

/// Domain events of the projects module. Every state change emits one.
///
/// Project events carry the actor, the project and the instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectEvent {
    /// A member of an organization created a project in it and became its
    /// admin (E2-1). The other modules set up their part of the project
    /// from its template: the workflow its statuses and board, the issues
    /// their types.
    ProjectCreated {
        event_id: Id,
        project_id: ProjectId,
        organization_id: OrganizationId,
        key: ProjectKey,
        name: ProjectName,
        template: ProjectTemplate,
        /// The language the creator used the interface in: the data the
        /// template prepares (the initial statuses) is named in it (D37).
        /// Events stored before it existed read as Spanish.
        language: Language,
        /// The creator, now the project's admin.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// Someone joined the project with a role (E3-1): an admin added them,
    /// or the Owner of the organization became its admin because the only
    /// admin was expelled from the organization (D25).
    MemberAdded {
        event_id: Id,
        project_id: ProjectId,
        /// Who joined.
        account_id: AccountId,
        role: Role,
        /// The admin who added them, or who expelled the only admin.
        added_by: AccountId,
        occurred_at: Timestamp,
    },
    /// A member of the project got another role: an admin of the project
    /// changed it (E3-2), or the Owner of the organization became admin
    /// because the only admin was expelled from the organization (D25).
    MemberRoleChanged {
        event_id: Id,
        project_id: ProjectId,
        /// Whose role changed.
        account_id: AccountId,
        /// The new role.
        role: Role,
        /// The admin who changed it, or who expelled the only admin.
        changed_by: AccountId,
        occurred_at: Timestamp,
    },
    /// Someone left the project (E3-1): an admin removed them, or they were
    /// expelled from the organization (D25). Their membership is deleted;
    /// this event and the earlier ones keep the history.
    MemberRemoved {
        event_id: Id,
        project_id: ProjectId,
        /// Who left.
        account_id: AccountId,
        /// The admin who removed them, or who expelled them from the
        /// organization.
        removed_by: AccountId,
        occurred_at: Timestamp,
    },
    /// An admin of the project regenerated its code (E3-5): from now on only
    /// the new one lets anyone join. It never carries the code, old or new.
    ProjectCodeRegenerated {
        event_id: Id,
        project_id: ProjectId,
        /// The admin who regenerated it.
        regenerated_by: AccountId,
        occurred_at: Timestamp,
    },
    /// An admin of the project changed its name, its key or its description
    /// (E2-4). It carries all three as they are now, and the key it had.
    ProjectEdited {
        event_id: Id,
        project_id: ProjectId,
        /// The key it had: the same as `key` when it did not change.
        previous_key: ProjectKey,
        key: ProjectKey,
        name: ProjectName,
        description: Option<ProjectDescription>,
        /// The admin who changed it.
        edited_by: AccountId,
        occurred_at: Timestamp,
    },
    /// An admin of the project changed its rules (E2-6). It carries all of
    /// them as they are now.
    ProjectRulesChanged {
        event_id: Id,
        project_id: ProjectId,
        rules: ProjectRules,
        /// The admin who changed them.
        changed_by: AccountId,
        occurred_at: Timestamp,
    },
    /// An admin deleted the project (E2-3): nobody is a member of it any
    /// more, and its keys and its code are free.
    ProjectDeleted {
        event_id: Id,
        project_id: ProjectId,
        organization_id: OrganizationId,
        /// The key and the name it had.
        key: ProjectKey,
        name: ProjectName,
        /// The admin who deleted it.
        deleted_by: AccountId,
        occurred_at: Timestamp,
    },
}

impl ProjectEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::ProjectCreated { event_id, .. }
            | Self::MemberAdded { event_id, .. }
            | Self::MemberRoleChanged { event_id, .. }
            | Self::MemberRemoved { event_id, .. }
            | Self::ProjectCodeRegenerated { event_id, .. }
            | Self::ProjectEdited { event_id, .. }
            | Self::ProjectRulesChanged { event_id, .. }
            | Self::ProjectDeleted { event_id, .. } => *event_id,
        }
    }

    /// The name of the event, as it is stored and shown.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ProjectCreated { .. } => "ProjectCreated",
            Self::MemberAdded { .. } => "MemberAdded",
            Self::MemberRoleChanged { .. } => "MemberRoleChanged",
            Self::MemberRemoved { .. } => "MemberRemoved",
            Self::ProjectCodeRegenerated { .. } => "ProjectCodeRegenerated",
            Self::ProjectEdited { .. } => "ProjectEdited",
            Self::ProjectRulesChanged { .. } => "ProjectRulesChanged",
            Self::ProjectDeleted { .. } => "ProjectDeleted",
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::ProjectCreated { occurred_at, .. }
            | Self::MemberAdded { occurred_at, .. }
            | Self::MemberRoleChanged { occurred_at, .. }
            | Self::MemberRemoved { occurred_at, .. }
            | Self::ProjectCodeRegenerated { occurred_at, .. }
            | Self::ProjectEdited { occurred_at, .. }
            | Self::ProjectRulesChanged { occurred_at, .. }
            | Self::ProjectDeleted { occurred_at, .. } => *occurred_at,
        }
    }

    /// The project the event is about.
    pub fn project_id(&self) -> ProjectId {
        match self {
            Self::ProjectCreated { project_id, .. }
            | Self::MemberAdded { project_id, .. }
            | Self::MemberRoleChanged { project_id, .. }
            | Self::MemberRemoved { project_id, .. }
            | Self::ProjectCodeRegenerated { project_id, .. }
            | Self::ProjectEdited { project_id, .. }
            | Self::ProjectRulesChanged { project_id, .. }
            | Self::ProjectDeleted { project_id, .. } => *project_id,
        }
    }

    /// Who did it.
    pub fn actor(&self) -> AccountId {
        match self {
            Self::ProjectCreated { account_id, .. } => *account_id,
            Self::MemberAdded { added_by, .. } => *added_by,
            Self::MemberRoleChanged { changed_by, .. } => *changed_by,
            Self::MemberRemoved { removed_by, .. } => *removed_by,
            Self::ProjectCodeRegenerated { regenerated_by, .. } => *regenerated_by,
            Self::ProjectEdited { edited_by, .. } => *edited_by,
            Self::ProjectRulesChanged { changed_by, .. } => *changed_by,
            Self::ProjectDeleted { deleted_by, .. } => *deleted_by,
        }
    }
}
