//! «Mis proyectos» (E2-2), as approved in `docs/mockups/mis-proyectos.html`
//! with the changes of D32: no search, no template or member columns, and
//! «Unirme con un código» next to «Crear proyecto».

use crate::gateway::{ProjectRole, ProjectSummary};
use crate::screens::create::CreateDialog;
use crate::screens::join::JoinDialog;

/// The filters of the rail, by one's role in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleFilter {
    All,
    Role(ProjectRole),
}

impl RoleFilter {
    /// In the order of the rail.
    pub const ALL: [RoleFilter; 4] = [
        RoleFilter::All,
        RoleFilter::Role(ProjectRole::Admin),
        RoleFilter::Role(ProjectRole::Member),
        RoleFilter::Role(ProjectRole::ReadOnly),
    ];

    pub fn admits(self, role: ProjectRole) -> bool {
        match self {
            RoleFilter::All => true,
            RoleFilter::Role(wanted) => wanted == role,
        }
    }
}

/// Whether the list arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListStatus {
    Loading,
    /// It could not be loaded; «Reintentar» asks again.
    Failed,
    /// Sorted by key.
    Loaded(Vec<ProjectSummary>),
}

/// A dialog open over the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    Join(JoinDialog),
    Create(CreateDialog),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectList {
    pub(crate) status: ListStatus,
    pub(crate) filter: RoleFilter,
    pub(crate) dialog: Option<Dialog>,
    /// The project last opened in this browser, if one is remembered.
    pub(crate) last_opened: Option<crate::gateway::ProjectId>,
}

impl Default for ProjectList {
    fn default() -> Self {
        Self {
            status: ListStatus::Loading,
            filter: RoleFilter::All,
            dialog: None,
            last_opened: None,
        }
    }
}

impl ProjectList {
    pub fn status(&self) -> &ListStatus {
        &self.status
    }

    pub fn filter(&self) -> RoleFilter {
        self.filter
    }

    /// The projects the chosen filter shows.
    pub fn visible(&self) -> Vec<&ProjectSummary> {
        todo!("filter the projects")
    }

    /// Each filter of the rail with how many projects it shows.
    pub fn filters(&self) -> Vec<(RoleFilter, usize)> {
        todo!("count the projects of each filter")
    }

    /// Loaded, and the person is in no project: the empty state, which only
    /// offers to create one or to join one with its code.
    pub fn is_empty_state(&self) -> bool {
        todo!("tell the empty state")
    }

    /// The project last opened in this browser, while it is still one of
    /// the person's projects.
    pub fn last_opened(&self) -> Option<&ProjectSummary> {
        todo!("find the last opened project")
    }

    pub fn join_dialog(&self) -> Option<&JoinDialog> {
        match &self.dialog {
            Some(Dialog::Join(dialog)) => Some(dialog),
            _ => None,
        }
    }

    pub fn create_dialog(&self) -> Option<&CreateDialog> {
        match &self.dialog {
            Some(Dialog::Create(dialog)) => Some(dialog),
            _ => None,
        }
    }
}
