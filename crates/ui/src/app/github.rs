//! GitHub in a project (E12-1, E12-3) and in the panel of an issue (E12-2),
//! D74.

use super::{App, Command, Route, Screen, Ticket};
use crate::gateway::{GatewayError, GitHubRepository, IssueGitHub, ProjectGitHub};
use crate::screens::account::Loadable;
use crate::screens::github::{GitHubNotice, GitHubTab, RepositoryNameError, RepositoryTokenError};
use crate::screens::project::{ProjectTab, ProjectView};

impl App {
    fn github_mut(&mut self) -> Option<&mut GitHubTab> {
        self.project_page_mut().map(|page| &mut page.github)
    }

    /// When a project opens on another tab: its admin asks too whether there
    /// is a tab «GitHub».
    pub(super) fn learn_github(&mut self) -> Vec<Command> {
        match self.project_page_mut() {
            Some(page) if page.manages() && page.github.loading.is_none() => self.load_github(),
            _ => Vec::new(),
        }
    }

    /// Asks for the repositories of the project open, if the person manages
    /// it.
    pub(super) fn load_github(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.manages() {
            return self.leave_github();
        }
        page.github.loading = Some(ticket);
        if page.github.state == Loadable::Failed {
            page.github.state = Loadable::Loading;
        }
        let project = page.project.id.clone();
        vec![Command::LoadGitHub(ticket, organization, project)]
    }

    /// Without the plugin, or without being an admin, the address of the tab
    /// leads to the board.
    fn leave_github(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if page.tab != ProjectTab::GitHub {
            return Vec::new();
        }
        let board = Route::Project(page.project.id.clone());
        self.route = board.clone();
        self.switch_tab(&board).unwrap_or_default()
    }

    pub(super) fn github_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<ProjectGitHub, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(github) = self.github_mut() else {
            return Vec::new();
        };
        if github.loading != Some(ticket) {
            return Vec::new();
        }
        github.loading = None;
        match answer {
            Ok(loaded) => {
                let on = loaded.on;
                github.state = Loadable::Loaded(loaded);
                if on { Vec::new() } else { self.leave_github() }
            }
            Err(error) => {
                // What is on screen stays: it is only out of date.
                if !matches!(github.state, Loadable::Loaded(_)) {
                    github.state = Loadable::Failed;
                }
                self.project_changed_under(&error).unwrap_or_default()
            }
        }
    }

    /// An answer that says the project is gone, or that the person no longer
    /// manages it.
    fn project_changed_under(&mut self, error: &GatewayError) -> Option<Vec<Command>> {
        match error.code() {
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Some(Vec::new())
            }
            Some("not_allowed") => Some(self.refresh_project()),
            Some("plugin_not_chosen") => Some(self.load_github()),
            _ => None,
        }
    }

    pub(super) fn repository_name_typed(&mut self, name: String) -> Vec<Command> {
        if let Some(github) = self.github_mut()
            && !github.is_connecting()
        {
            github.name = name;
            github.name_error = None;
        }
        Vec::new()
    }

    pub(super) fn repository_token_typed(&mut self, token: String) -> Vec<Command> {
        if let Some(github) = self.github_mut()
            && !github.is_connecting()
        {
            github.token = token;
            github.token_error = None;
        }
        Vec::new()
    }

    pub(super) fn connect_repository(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let github = &mut page.github;
        if github.is_connecting() || !github.can_connect() {
            return Vec::new();
        }
        github.notice = None;
        github.name_error = github
            .name
            .trim()
            .is_empty()
            .then_some(RepositoryNameError::Missing);
        github.token_error = github
            .token
            .trim()
            .is_empty()
            .then_some(RepositoryTokenError::Missing);
        if github.name_error.is_some() || github.token_error.is_some() {
            return Vec::new();
        }
        github.connecting = Some(ticket);
        vec![Command::ConnectRepository {
            ticket,
            organization,
            project,
            name: github.name.trim().to_owned(),
            token: github.token.trim().to_owned(),
        }]
    }

    pub(super) fn repository_connected(
        &mut self,
        ticket: Ticket,
        answer: Result<GitHubRepository, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(github) = self.github_mut() else {
            return Vec::new();
        };
        if github.connecting != Some(ticket) {
            return Vec::new();
        }
        github.connecting = None;
        let error = match answer {
            Ok(repository) => {
                github.name.clear();
                github.token.clear();
                let id = repository.id.clone();
                github.put(repository);
                return self.sync_repository(&id);
            }
            Err(error) => error,
        };
        match error.code() {
            Some("github_name_invalid") => {
                github.name_error = Some(RepositoryNameError::Invalid);
            }
            Some("github_repository_not_found") => {
                github.name_error = Some(RepositoryNameError::NotFound);
            }
            Some("github_token_invalid" | "github_token_refused") => {
                github.token_error = Some(RepositoryTokenError::Refused);
            }
            Some("github_no_secret_key") => return self.load_github(),
            Some("github_too_many_repositories") => github.notice = Some(GitHubNotice::TooMany),
            _ => return self.github_failed(&error),
        }
        Vec::new()
    }

    /// What went wrong that no field explains. If it is not known whether
    /// the server did it, the list says.
    fn github_failed(&mut self, error: &GatewayError) -> Vec<Command> {
        if let Some(commands) = self.project_changed_under(error) {
            return commands;
        }
        if let Some(github) = self.github_mut() {
            github.notice = Some(match error.code() {
                Some("github_unreachable") => GitHubNotice::Unreachable,
                Some("github_rate_limited") => GitHubNotice::RateLimited,
                Some("plugin_not_downloaded") => GitHubNotice::NotDownloaded,
                _ => GitHubNotice::Failed(error.failure()),
            });
        }
        if error.outcome_unknown() || error.code() == Some("github_repository_not_connected") {
            return self.load_github();
        }
        Vec::new()
    }

    pub(super) fn sync_repository(&mut self, id: &str) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let github = &mut page.github;
        if github.is_syncing(id) || !github.repositories().iter().any(|one| one.id == id) {
            return Vec::new();
        }
        github.syncing.push((ticket, id.to_owned()));
        vec![Command::SyncRepository(
            ticket,
            organization,
            project,
            id.to_owned(),
        )]
    }

    pub(super) fn repository_synced(
        &mut self,
        ticket: Ticket,
        answer: Result<GitHubRepository, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(github) = self.github_mut() else {
            return Vec::new();
        };
        let asked = github.syncing.len();
        github.syncing.retain(|(syncing, _)| *syncing != ticket);
        if github.syncing.len() == asked {
            return Vec::new();
        }
        match answer {
            Ok(repository) => {
                // It may have been disconnected meanwhile.
                if github
                    .repositories()
                    .iter()
                    .any(|one| one.id == repository.id)
                {
                    github.put(repository);
                }
                Vec::new()
            }
            Err(error) => self.github_failed(&error),
        }
    }

    pub(super) fn ask_disconnect(&mut self, id: Option<String>) -> Vec<Command> {
        if let Some(github) = self.github_mut()
            && !github.is_disconnecting()
        {
            github.confirming = id;
        }
        Vec::new()
    }

    pub(super) fn disconnect_repository(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let github = &mut page.github;
        if github.is_disconnecting() {
            return Vec::new();
        }
        let mut repositories = github.repositories().iter();
        let Some(repository) = repositories
            .find(|one| github.is_confirming(&one.id))
            .cloned()
        else {
            return Vec::new();
        };
        let id = repository.id.clone();
        github.disconnecting = Some((ticket, repository));
        github.notice = None;
        vec![Command::DisconnectRepository(
            ticket,
            organization,
            project,
            id,
        )]
    }

    pub(super) fn repository_disconnected(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(github) = self.github_mut() else {
            return Vec::new();
        };
        let asked = github.disconnecting.take_if(|(asked, _)| *asked == ticket);
        let Some((_, repository)) = asked else {
            return Vec::new();
        };
        github.confirming = None;
        match answer {
            Ok(()) => {
                if let Loadable::Loaded(loaded) = &mut github.state {
                    loaded.repositories.retain(|one| one.id != repository.id);
                    github.loading = None;
                }
                github.notice = Some(GitHubNotice::Disconnected(repository.name));
                Vec::new()
            }
            Err(error) => self.github_failed(&error),
        }
    }

    /// What GitHub has of the issue in the panel (E12-2).
    pub(super) fn load_issue_github(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        panel.github_loading = Some(ticket);
        let issue = panel.issue.clone();
        vec![Command::LoadIssueGitHub(
            ticket,
            organization,
            project,
            issue,
        )]
    }

    /// If the issue or the project is gone, the comments and the watchers,
    /// asked for at the same time, say it.
    pub(super) fn issue_github_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<IssueGitHub, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let panel = self
            .project_page_mut()
            .and_then(|page| page.board.panel.as_mut());
        if let Some(panel) = panel
            && panel.github_loading == Some(ticket)
        {
            panel.github_loading = None;
            panel.github = answer.map_or(Loadable::Failed, Loadable::Loaded);
        }
        Vec::new()
    }
}

impl GitHubTab {
    /// Puts a repository in the list, in the place of the one it was.
    fn put(&mut self, repository: GitHubRepository) {
        let Loadable::Loaded(loaded) = &mut self.state else {
            return;
        };
        // A list still on its way is from before.
        self.loading = None;
        let list = &mut loaded.repositories;
        match list.iter_mut().find(|one| one.id == repository.id) {
            Some(place) => *place = repository,
            None => {
                list.push(repository);
                list.sort_by_key(|one| one.name.to_lowercase());
            }
        }
    }
}
