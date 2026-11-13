use ceiba_kernel::{Id, Timestamp};

use super::project::{ProjectId, ProjectKey, ProjectName};
use super::references::{AccountId, OrganizationId};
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
        /// The creator, now the project's admin.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl ProjectEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::ProjectCreated { event_id, .. } => *event_id,
        }
    }

    /// The name of the event, as it is stored and shown.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ProjectCreated { .. } => "ProjectCreated",
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::ProjectCreated { occurred_at, .. } => *occurred_at,
        }
    }

    /// The project the event is about.
    pub fn project_id(&self) -> ProjectId {
        match self {
            Self::ProjectCreated { project_id, .. } => *project_id,
        }
    }
}
