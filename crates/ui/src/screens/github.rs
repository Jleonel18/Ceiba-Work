//! The tab «GitHub» of a project, for its admins: the repositories it is
//! connected with (E12-1, E12-3, D74).

use crate::app::Ticket;
use crate::gateway::{Failure, GitHubRepository, ProjectGitHub};
use crate::screens::account::Loadable;

/// What is wrong with the name of the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryNameError {
    Missing,
    Invalid,
    /// GitHub has no repository of that name, or the token does not see it.
    NotFound,
}

/// What is wrong with the token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryTokenError {
    Missing,
    /// GitHub does not accept it, or it cannot be a token.
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubNotice {
    /// The project is no longer connected with the repository of this name.
    Disconnected(String),
    /// GitHub does not answer.
    Unreachable,
    /// GitHub asks to wait.
    RateLimited,
    /// The project has as many as it can.
    TooMany,
    /// The program of the plugin is not on this computer (E11-5).
    NotDownloaded,
    Failed(Failure),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitHubTab {
    pub(crate) state: Loadable<ProjectGitHub>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) name: String,
    pub(crate) token: String,
    pub(crate) name_error: Option<RepositoryNameError>,
    pub(crate) token_error: Option<RepositoryTokenError>,
    pub(crate) connecting: Option<Ticket>,
    pub(crate) syncing: Vec<(Ticket, String)>,
    /// The repository whose «Desconectar» asks to be confirmed.
    pub(crate) confirming: Option<String>,
    pub(crate) disconnecting: Option<(Ticket, GitHubRepository)>,
    pub(crate) notice: Option<GitHubNotice>,
}

impl GitHubTab {
    pub fn state(&self) -> &Loadable<ProjectGitHub> {
        &self.state
    }

    /// Whether the project uses the plugin, as far as it is known.
    pub fn is_on(&self) -> bool {
        self.state.loaded().is_some_and(|github| github.on)
    }

    pub fn repositories(&self) -> &[GitHubRepository] {
        self.state
            .loaded()
            .map_or(&[], |github| &github.repositories)
    }

    /// Without a key of the installation no repository can be connected.
    pub fn can_connect(&self) -> bool {
        self.state.loaded().is_some_and(|github| github.can_connect)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn name_error(&self) -> Option<RepositoryNameError> {
        self.name_error
    }

    pub fn token_error(&self) -> Option<RepositoryTokenError> {
        self.token_error
    }

    pub fn is_connecting(&self) -> bool {
        self.connecting.is_some()
    }

    pub fn is_syncing(&self, id: &str) -> bool {
        self.syncing.iter().any(|(_, syncing)| syncing == id)
    }

    pub fn is_confirming(&self, id: &str) -> bool {
        self.confirming.as_deref() == Some(id)
    }

    pub fn is_disconnecting(&self) -> bool {
        self.disconnecting.is_some()
    }

    pub fn notice(&self) -> Option<&GitHubNotice> {
        self.notice.as_ref()
    }
}
