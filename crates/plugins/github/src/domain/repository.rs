use std::fmt;

use ceiba_kernel::{Id, Timestamp};

use super::{AccountId, OrganizationId, ProjectId, RepositoryId};

/// How many repositories a project connects at most.
pub const MAX_REPOSITORIES: usize = 10;

/// The name of a repository: `owner/name`. Two that differ only in case are
/// the same one.
#[derive(Debug, Clone)]
pub struct RepositoryName {
    owner: String,
    name: String,
}

impl RepositoryName {
    /// From `owner/name`, or from the address of the repository.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (path, is_address) = match text.split_once("://") {
            Some(("https" | "http", rest)) => (rest, true),
            Some(_) => return None,
            None => (text, false),
        };
        let parts: Vec<&str> = path.split('/').collect();
        // An address, maybe without its scheme or with a slash at the end.
        let (owner, name) = match parts[..] {
            [owner, name] if !is_address => (owner, name),
            [host, owner, name] | [host, owner, name, ""] if is_address || host.contains('.') => {
                (owner, name)
            }
            _ => return None,
        };
        let name = name.strip_suffix(".git").unwrap_or(name);
        let owner_letter = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
        let name_letter = |letter: char| letter.is_ascii_alphanumeric() || "-_.".contains(letter);
        let valid = (1..=39).contains(&owner.len())
            && owner.chars().all(owner_letter)
            && (1..=100).contains(&name.len())
            && name.chars().all(name_letter)
            && !matches!(name, "." | "..");
        valid.then(|| Self {
            owner: owner.to_owned(),
            name: name.to_owned(),
        })
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The same for the same repository, however it is written.
    pub fn canonical(&self) -> String {
        self.to_string().to_ascii_lowercase()
    }
}

impl PartialEq for RepositoryName {
    fn eq(&self, other: &Self) -> bool {
        self.canonical() == other.canonical()
    }
}

impl Eq for RepositoryName {}

impl fmt::Display for RepositoryName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.owner, self.name)
    }
}

/// What opens a repository in GitHub. A secret: it has no `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken(String);

impl AccessToken {
    /// `None` if it cannot be one: empty, too long, or with anything that
    /// is not visible ASCII.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let valid =
            (1..=255).contains(&text.len()) && text.chars().all(|letter| letter.is_ascii_graphic());
        valid.then(|| Self(text.to_owned()))
    }

    /// The text, only to show it to GitHub or to seal it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// A token as it is stored: nobody reads it without the key of the
/// installation, which is not in the database.
#[derive(Clone, PartialEq, Eq)]
pub struct SealedToken(String);

impl SealedToken {
    pub fn from_text(text: String) -> Self {
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SealedToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SealedToken(..)")
    }
}

/// Why the last time GitHub was asked did not work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// GitHub does not accept the token: it expired or was revoked.
    TokenRefused,
    /// There is no such repository, or the token does not open it.
    RepositoryNotFound,
    /// Too many questions for now.
    RateLimited,
    Unreachable,
    /// The key of the installation is not the one it was sealed with.
    TokenUnreadable,
}

impl Problem {
    const ALL: [Self; 5] = [
        Self::TokenRefused,
        Self::RepositoryNotFound,
        Self::RateLimited,
        Self::Unreachable,
        Self::TokenUnreadable,
    ];

    /// The name it is stored and sent with.
    pub fn id(self) -> &'static str {
        match self {
            Self::TokenRefused => "token_refused",
            Self::RepositoryNotFound => "repository_not_found",
            Self::RateLimited => "rate_limited",
            Self::Unreachable => "unreachable",
            Self::TokenUnreadable => "token_unreadable",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.id() == id)
    }
}

/// A repository a project is connected with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    pub id: RepositoryId,
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub name: RepositoryName,
    pub token: SealedToken,
    pub connected_by: AccountId,
    pub connected_at: Timestamp,
    /// When GitHub last answered; `None` until the first time.
    pub synced_at: Option<Timestamp>,
    pub problem: Option<Problem>,
}

/// A project was connected with a repository, or its token was changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryConnected {
    pub event_id: Id,
    pub repository: Repository,
    pub account_id: AccountId,
    pub occurred_at: Timestamp,
}

impl RepositoryConnected {
    /// The name of the event, as it is stored.
    pub const NAME: &'static str = "GitHubRepositoryConnected";
}

/// A project was disconnected from a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryDisconnected {
    pub event_id: Id,
    pub repository: Repository,
    pub account_id: AccountId,
    pub occurred_at: Timestamp,
}

impl RepositoryDisconnected {
    /// The name of the event, as it is stored.
    pub const NAME: &'static str = "GitHubRepositoryDisconnected";
}
