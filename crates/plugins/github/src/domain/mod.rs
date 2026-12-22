//! Domain of the GitHub plugin.

mod activity;
mod link;
mod mention;
mod references;
mod repository;

pub use activity::{Activity, Branch, Commit, Pull};
pub use link::{Checks, Link, LinkKey, LinkKind, PullState, PullStatus, Review, changes};
pub use mention::{Mention, mentions};
pub use references::{AccountId, IssueId, OrganizationId, ProjectId, RepositoryId};
pub use repository::{
    AccessToken, MAX_REPOSITORIES, Problem, Repository, RepositoryConnected,
    RepositoryDisconnected, RepositoryName, SealedToken,
};
