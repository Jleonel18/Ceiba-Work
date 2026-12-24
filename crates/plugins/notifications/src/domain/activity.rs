use std::collections::{BTreeMap, BTreeSet};

use ceiba_kernel::{Id, Timestamp};

use super::notification::Reason;
use super::references::{AccountId, CommentId, IssueId, OrganizationId, ProjectId};

/// Something that happened to an issue, as the plugin is told of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    /// The event of the change log it comes from.
    pub event_id: Id,
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub issue_id: IssueId,
    /// Who did it: the one person never told.
    pub actor_id: AccountId,
    pub occurred_at: Timestamp,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Created,
    Assigned {
        to: AccountId,
    },
    Commented {
        comment: CommentId,
    },
    /// A file was attached (E4-6, D82).
    Attached,
    StatusChanged {
        to: String,
    },
    Deleted,
}

/// What the plugin needs to know of an issue, as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueNow {
    pub number: u32,
    pub title: String,
    pub assignee: Option<AccountId>,
    pub watchers: Vec<AccountId>,
    /// The text that may mention people: the comment, or the description of
    /// an issue just created.
    pub text: Option<String>,
}

impl Activity {
    /// Who starts following the issue because of this: whoever creates it,
    /// receives it, comments on it or attaches a file. They can stop whenever they want.
    pub fn new_follower(&self, issue: &IssueNow) -> Option<AccountId> {
        match self.what {
            What::Created | What::Commented { .. } | What::Attached => Some(self.actor_id),
            What::Assigned { to } if issue.assignee == Some(to) => Some(to),
            What::Assigned { .. } | What::StatusChanged { .. } | What::Deleted => None,
        }
    }

    /// Who is told, and why: once each, and never whoever did it. Being
    /// mentioned counts before following the issue. An assignment that
    /// already changed is told to nobody.
    pub fn audience(
        &self,
        issue: &IssueNow,
        mentioned: &BTreeSet<AccountId>,
    ) -> BTreeMap<AccountId, Reason> {
        let followers = || issue.watchers.iter().copied().chain(issue.assignee);
        let mut audience = BTreeMap::new();
        match &self.what {
            What::Assigned { to } if issue.assignee == Some(*to) => {
                audience.insert(*to, Reason::Assigned);
            }
            What::Commented { .. } => {
                audience.extend(followers().map(|account| (account, Reason::Commented)));
            }
            What::Attached => {
                audience.extend(followers().map(|account| (account, Reason::Attached)));
            }
            What::StatusChanged { to } => {
                let reason = Reason::StatusChanged { to: to.clone() };
                audience.extend(followers().map(|account| (account, reason.clone())));
            }
            What::Assigned { .. } | What::Created | What::Deleted => {}
        }
        audience.extend(
            mentioned
                .iter()
                .map(|account| (*account, Reason::Mentioned)),
        );
        audience.remove(&self.actor_id);
        audience
    }
}
