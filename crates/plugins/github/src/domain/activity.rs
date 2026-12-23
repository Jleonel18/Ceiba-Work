use ceiba_kernel::Timestamp;

use super::PullStatus;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub sha: String,
    /// The whole message.
    pub message: String,
    pub url: String,
    pub author: Option<String>,
    pub committed_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub url: String,
    /// Its latest commits.
    pub commits: Vec<Commit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    pub number: u32,
    pub title: String,
    pub branch: String,
    pub url: String,
    pub author: Option<String>,
    pub updated_at: Timestamp,
    pub status: PullStatus,
    /// Its latest commits.
    pub commits: Vec<Commit>,
}

/// What GitHub says of a repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Activity {
    pub branches: Vec<Branch>,
    /// Whether `branches` are all of them, so one that is missing was
    /// deleted.
    pub all_branches: bool,
    /// The latest commits of the main branch.
    pub commits: Vec<Commit>,
    /// Those open, and those that changed since they were last asked for.
    pub pulls: Vec<Pull>,
}
