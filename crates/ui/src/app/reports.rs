//! The tab of the reports (E10-1, D97): reading them, and choosing the
//! sprint and what they are counted in.

use super::{App, Command, Screen, Ticket};
use crate::gateway::{GatewayError, Reports};
use crate::screens::account::Loadable;
use crate::screens::project::ProjectView;
use crate::screens::reports::{Measure, ReportsTab};

impl App {
    fn reports_mut(&mut self) -> Option<&mut ReportsTab> {
        self.project_page_mut().map(|page| &mut page.reports)
    }

    /// What the tab shows, asked for again: the reports, and the names of
    /// the people if they are missing.
    pub(super) fn open_reports(&mut self) -> Vec<Command> {
        let mut commands = self.load_reports();
        let nameless = self.project_page_mut().is_some_and(|page| {
            !matches!(page.members, Loadable::Loaded(_)) && page.loading.is_none()
        });
        if nameless {
            commands.extend(self.load_project_members());
        }
        commands
    }

    /// The ones already shown stay until the answer arrives.
    fn load_reports(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let reports = &mut page.reports;
        if reports.shown == Loadable::Failed {
            reports.shown = Loadable::Loading;
        }
        reports.loading = Some(ticket);
        reports.stale = false;
        let sprint = reports.sprint.clone();
        vec![Command::LoadReports(ticket, organization, project, sprint)]
    }

    pub(super) fn choose_reported_sprint(&mut self, sprint: String) -> Vec<Command> {
        let Some(reports) = self.reports_mut() else {
            return Vec::new();
        };
        if reports.selected_sprint() == Some(sprint.as_str()) {
            return Vec::new();
        }
        reports.sprint = Some(sprint);
        self.load_reports()
    }

    pub(super) fn choose_measure(&mut self, measure: Measure) -> Vec<Command> {
        if let Some(reports) = self.reports_mut() {
            reports.measure = Some(measure);
        }
        Vec::new()
    }

    pub(super) fn reports_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Reports, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(reports) = self.reports_mut() else {
            return Vec::new();
        };
        if reports.loading != Some(ticket) {
            return Vec::new();
        }
        reports.loading = None;
        match answer {
            Ok(read) => {
                reports.shown = Loadable::Loaded(read);
                Vec::new()
            }
            // The sprint chosen is not there any more: the usual one.
            Err(error) if error.code() == Some("sprint_not_found") && reports.sprint.is_some() => {
                reports.sprint = None;
                self.load_reports()
            }
            Err(error) if error.code() == Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Err(error) => {
                if matches!(reports.shown, Loadable::Loaded(_)) {
                    reports.stale = true;
                } else {
                    reports.shown = Loadable::Failed;
                }
                if error.code() == Some("not_allowed") {
                    return self.refresh_project();
                }
                Vec::new()
            }
        }
    }
}
