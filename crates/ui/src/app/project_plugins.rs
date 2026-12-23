//! The plugins a project uses (E11-3, D80).

use super::{App, Command, Route, Screen, Ticket};
use crate::gateway::{GatewayError, ProjectPlugin};
use crate::screens::account::Loadable;
use crate::screens::project::{ProjectTab, ProjectView};
use crate::screens::project_plugins::ProjectPluginsTab;

impl App {
    fn project_plugins_mut(&mut self) -> Option<&mut ProjectPluginsTab> {
        self.project_page_mut().map(|page| &mut page.plugins)
    }

    /// When a project opens on another tab: its admin asks too whether there
    /// is a tab «Plugins».
    pub(super) fn learn_project_plugins(&mut self) -> Vec<Command> {
        match self.project_page_mut() {
            Some(page) if page.manages() && page.plugins.loading.is_none() => {
                self.load_project_plugins()
            }
            _ => Vec::new(),
        }
    }

    /// Asks for the plugins of the project open, if the person manages it.
    pub(super) fn load_project_plugins(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.manages() {
            return self.leave_project_plugins();
        }
        page.plugins.loading = Some(ticket);
        if page.plugins.state == Loadable::Failed {
            page.plugins.state = Loadable::Loading;
        }
        let project = page.project.id.clone();
        vec![Command::LoadProjectPlugins(ticket, organization, project)]
    }

    /// Without plugins, or without being an admin, the address of the tab
    /// leads to the board.
    fn leave_project_plugins(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if page.tab != ProjectTab::Plugins {
            return Vec::new();
        }
        let board = Route::Project(page.project.id.clone());
        self.route = board.clone();
        self.switch_tab(&board).unwrap_or_default()
    }

    pub(super) fn project_plugins_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<ProjectPlugin>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(plugins) = self.project_plugins_mut() else {
            return Vec::new();
        };
        if plugins.loading != Some(ticket) {
            return Vec::new();
        }
        plugins.loading = None;
        match answer {
            Ok(list) => {
                let none = list.is_empty();
                // The answer to the change was lost, but not the change.
                plugins.failed.take_if(|(change, _)| list.contains(change));
                plugins.state = Loadable::Loaded(list);
                let mut commands = self.follow_plugins();
                if none {
                    commands.extend(self.leave_project_plugins());
                }
                commands
            }
            Err(error) => {
                // What is on screen stays: it is only out of date.
                if !matches!(plugins.state, Loadable::Loaded(_)) {
                    plugins.state = Loadable::Failed;
                }
                self.managed_under(&error).unwrap_or_default()
            }
        }
    }

    /// What the list says of GitHub and of the AI goes before what the page
    /// knew of them: someone else may have turned them on or off. One that
    /// could not be loaded keeps saying so.
    fn follow_plugins(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let (plugins, tab, assistant) = (&page.plugins, &page.github, &page.ai);
        let github = tab.loading.is_none()
            && matches!(&tab.state, Loadable::Loaded(_))
            && plugins.is_saved_on("github") != tab.is_on();
        let ai = assistant.loading.is_none()
            && matches!(&assistant.state, Loadable::Loaded(_))
            && plugins.is_saved_on("ai") != assistant.is_on();
        let mut commands = Vec::new();
        if github {
            commands.extend(self.load_github());
            commands.extend(self.load_issue_github());
        }
        if ai {
            commands.extend(self.load_ai());
        }
        commands
    }

    /// An answer that says the project is gone, or that the person no longer
    /// manages it.
    fn managed_under(&mut self, error: &GatewayError) -> Option<Vec<Command>> {
        match error.code() {
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Some(Vec::new())
            }
            Some("not_allowed") => Some(self.refresh_project()),
            _ => None,
        }
    }

    pub(super) fn toggle_project_plugin(&mut self, id: &str) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let plugins = &mut page.plugins;
        if plugins.is_saving() || !plugins.list().iter().any(|one| one.id == id) {
            return Vec::new();
        }
        let on = !plugins.is_on(id);
        plugins.failed = None;
        // What was said or asked of its repositories was of before.
        if id == "github" {
            page.github.notice = None;
            if !page.github.is_disconnecting() {
                page.github.confirming = None;
            }
        }
        // A list asked for before the change would undo it on screen.
        plugins.loading = None;
        let change = ProjectPlugin {
            id: id.to_owned(),
            on,
        };
        plugins.saving = Some((ticket, change));
        vec![Command::TurnProjectPlugin(
            ticket,
            organization,
            project,
            id.to_owned(),
            on,
        )]
    }

    pub(super) fn project_plugin_turned(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<ProjectPlugin>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(plugins) = self.project_plugins_mut() else {
            return Vec::new();
        };
        let Some((_, change)) = plugins.saving.take_if(|(saving, _)| *saving == ticket) else {
            return Vec::new();
        };
        let mut commands = Vec::new();
        match answer {
            Ok(list) => {
                // Another one asked for meanwhile says no more than this.
                plugins.loading = None;
                plugins.state = Loadable::Loaded(list);
            }
            Err(error) => {
                if error.code() != Some("plugin_not_chosen") {
                    plugins.failed = Some((change, error.failure()));
                }
                if let Some(commands) = self.managed_under(&error) {
                    return commands;
                }
                // The organization may no longer use it, and the change may
                // have been saved even so: the list says.
                commands.extend(self.load_project_plugins());
            }
        }
        // Their tabs come and go with them, and so does what the issue open
        // shows of GitHub.
        commands.extend(self.load_github());
        commands.extend(self.load_issue_github());
        commands.extend(self.load_ai());
        commands
    }
}
