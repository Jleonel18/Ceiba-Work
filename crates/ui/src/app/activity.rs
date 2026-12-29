//! The tab of the activity (E10-2, D96): reading it, and its next pages.

use super::{App, Command, Screen, Ticket};
use crate::gateway::{ActivityPage, GatewayError};
use crate::screens::account::Loadable;
use crate::screens::activity::{ActivityNotice, ActivityTab};
use crate::screens::project::ProjectView;

impl App {
    fn activity_mut(&mut self) -> Option<&mut ActivityTab> {
        self.project_page_mut().map(|page| &mut page.activity)
    }

    /// What the tab shows, asked for again: the activity, the names of the
    /// people, and what the board reads, for the issues, sprints and
    /// versions the entries name.
    pub(super) fn open_activity(&mut self) -> Vec<Command> {
        let mut commands = self.load_activity();
        let Some(page) = self.project_page_mut() else {
            return commands;
        };
        let nameless = !matches!(page.members, Loadable::Loaded(_)) && page.loading.is_none();
        let boardless = page.board.loading.is_none()
            && (!matches!(page.board.workflow, Loadable::Loaded(_)) || page.board.issues_failed());
        if nameless {
            commands.extend(self.load_project_members());
        }
        if boardless {
            commands.extend(self.load_board());
        }
        commands
    }

    /// The first page. The entries already shown stay until it arrives.
    fn load_activity(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let activity = &mut page.activity;
        if activity.entries == Loadable::Failed {
            activity.entries = Loadable::Loading;
        }
        activity.loading = Some(ticket);
        // A page asked for before belongs to the entries being replaced.
        activity.more = None;
        activity.notice = None;
        vec![Command::LoadActivity(ticket, organization, project, None)]
    }

    /// «Cargar más»: the page after what is shown, once at a time.
    pub(super) fn load_more_activity(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let activity = &mut page.activity;
        if activity.loading.is_some() || activity.more.is_some() {
            return Vec::new();
        }
        let Some(after) = activity.next.clone() else {
            return Vec::new();
        };
        activity.more = Some(ticket);
        activity.notice = None;
        vec![Command::LoadActivity(
            ticket,
            organization,
            project,
            Some(after),
        )]
    }

    pub(super) fn activity_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<ActivityPage, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(activity) = self.activity_mut() else {
            return Vec::new();
        };
        let first = activity.loading == Some(ticket);
        if !first && activity.more != Some(ticket) {
            return Vec::new();
        }
        if first {
            activity.loading = None;
        } else {
            activity.more = None;
        }
        match answer {
            Ok(read) => {
                activity.next = read.next;
                match &mut activity.entries {
                    Loadable::Loaded(entries) if !first => entries.extend(read.entries),
                    entries => *entries = Loadable::Loaded(read.entries),
                }
                Vec::new()
            }
            Err(error) if error.code() == Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Err(error) => {
                if !matches!(activity.entries, Loadable::Loaded(_)) {
                    activity.entries = Loadable::Failed;
                } else {
                    activity.notice = Some(if first {
                        ActivityNotice::Stale
                    } else {
                        ActivityNotice::MoreFailed
                    });
                }
                if error.code() == Some("not_allowed") {
                    return self.refresh_project();
                }
                Vec::new()
            }
        }
    }
}
