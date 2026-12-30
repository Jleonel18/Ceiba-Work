//! The section «Proyectos» of «Organización» (E3-4, D104): every project of
//! the organization, for whoever administers it.

use crate::app::Ticket;
use crate::gateway::{Failure, OrganizationProject, ProjectId, ProjectRole};
use crate::screens::account::Loadable;

/// A project named in a dialog or a notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedProject {
    pub id: ProjectId,
    pub key: String,
    pub name: String,
}

/// What happened with the last project the person asked to administer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdministrationNotice {
    /// They are an admin of it now.
    Administers(NamedProject),
    /// `project_not_found`: it was deleted meanwhile.
    NotFound(NamedProject),
    ChangedMeanwhile,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectsSection {
    pub(crate) projects: Loadable<Vec<OrganizationProject>>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) notice: Option<AdministrationNotice>,
    /// A request whose answer was lost: the next list says whether it was
    /// done.
    pub(crate) unconfirmed: Option<(NamedProject, Failure)>,
}

impl ProjectsSection {
    pub(crate) fn new() -> Self {
        Self {
            projects: Loadable::Loading,
            loading: None,
            notice: None,
            unconfirmed: None,
        }
    }

    /// The projects in the order of the API: first those without an admin.
    pub fn projects(&self) -> &Loadable<Vec<OrganizationProject>> {
        &self.projects
    }

    pub fn notice(&self) -> Option<&AdministrationNotice> {
        self.notice.as_ref()
    }

    /// Whether the person is an admin of the project, as the list says.
    pub(crate) fn administers(&self, project: &ProjectId) -> bool {
        self.projects.loaded().is_some_and(|projects| {
            projects
                .iter()
                .any(|one| one.id == *project && one.role == Some(ProjectRole::Admin))
        })
    }
}
