//! Administering any project of the organization (E3-4, D104), in the
//! section «Proyectos» of «Organización».

use super::{App, Command, Screen, Ticket};
use crate::gateway::{GatewayError, OrganizationProject, ProjectId};
use crate::screens::account::Loadable;
use crate::screens::administration::{AdministrationNotice, NamedProject, ProjectsSection};
use crate::screens::organization::OrganizationDialog;

impl App {
    /// The section, only for those who administer the organization.
    fn projects_section(&mut self) -> Option<&mut ProjectsSection> {
        match &mut self.screen {
            Screen::Organization(page) if page.manages() => Some(&mut page.projects),
            _ => None,
        }
    }

    /// Asks for the projects, replacing any load on its way.
    pub(super) fn load_organization_projects(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(section) = self.projects_section() else {
            return Vec::new();
        };
        section.loading = Some(ticket);
        vec![Command::LoadOrganizationProjects(ticket, organization)]
    }

    /// «Reintentar» on the projects that could not be loaded.
    pub(super) fn retry_organization_projects(&mut self) -> Vec<Command> {
        match self.projects_section() {
            Some(section) if section.projects == Loadable::Failed => {
                section.projects = Loadable::Loading;
                self.load_organization_projects()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn organization_projects_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<OrganizationProject>, GatewayError>,
    ) -> Vec<Command> {
        if self
            .projects_section()
            .is_none_or(|section| section.loading != Some(ticket))
        {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(section) = self.projects_section() else {
            return Vec::new();
        };
        section.loading = None;
        section.projects = match answer {
            Ok(projects) => Loadable::Loaded(projects),
            Err(_) => Loadable::Failed,
        };
        if let Some((project, failure)) = section.unconfirmed.take() {
            section.notice = Some(if section.administers(&project.id) {
                AdministrationNotice::Administers(project)
            } else {
                AdministrationNotice::Failed(failure)
            });
        }
        Vec::new()
    }

    /// «Administrar» on a project: asks for confirmation, since its members
    /// will see it.
    pub(super) fn open_administer_project(&mut self, project: &ProjectId) -> Vec<Command> {
        let Some(section) = self.projects_section() else {
            return Vec::new();
        };
        if section.administers(project) {
            return Vec::new();
        }
        let Some(project) = section
            .projects
            .loaded()
            .and_then(|projects| projects.iter().find(|one| one.id == *project))
            .map(|one| NamedProject {
                id: one.id.clone(),
                key: one.key.clone(),
                name: one.name.clone(),
            })
        else {
            return Vec::new();
        };
        self.open_organization_dialog(OrganizationDialog::AdministerProject {
            project,
            pending: None,
        })
    }

    pub(super) fn project_administered(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(OrganizationDialog::AdministerProject { project, .. }) = self.sent_dialog(ticket)
        else {
            return Vec::new();
        };
        let notice = match answer {
            Ok(()) => Some(AdministrationNotice::Administers(project)),
            Err(error) => match error.code() {
                // Done from another window: it is done all the same.
                Some("already_project_admin") => Some(AdministrationNotice::Administers(project)),
                Some("project_not_found") => Some(AdministrationNotice::NotFound(project)),
                Some("changed_meanwhile") => Some(AdministrationNotice::ChangedMeanwhile),
                // The section goes away with the role: said above the people.
                Some("not_allowed") => return self.dialog_failed(&error),
                _ if error.outcome_unknown() => {
                    if let Some(section) = self.projects_section() {
                        section.unconfirmed = Some((project, error.failure()));
                    }
                    None
                }
                _ => Some(AdministrationNotice::Failed(error.failure())),
            },
        };
        if let Screen::Organization(page) = &mut self.screen {
            page.dialog = None;
            page.projects.notice = notice;
        }
        self.load_organization_projects()
    }
}
