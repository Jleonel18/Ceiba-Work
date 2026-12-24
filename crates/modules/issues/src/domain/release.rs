//! The unfinished issues of a sprint that was closed (E6-3, D56), and the
//! open ones of a version that was released (E7-1, D84).
//!
//! Planning closes the sprint and says where its unfinished issues go; this
//! module moves them in reaction to `SprintClosed`. Which issues are still
//! in the sprint is decided by the repository in the transaction that moves
//! them, the only place where every issue of the project is in view.

use ceiba_kernel::{Id, Timestamp};

use super::events::IssueEvent;
use super::fields::IssueField;
use super::issue::Issue;
use super::references::{AccountId, OrganizationId, ProjectId, SprintId, StatusId, VersionId};

/// What closing a sprint asks of its issues: those still in it that are not
/// in a status of the done group go to `move_to`, a planned sprint of the
/// project, or to the backlog. The issues in a done status stay in the
/// closed sprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintRelease {
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub sprint: SprintId,
    pub move_to: Option<SprintId>,
    /// The statuses of the done group of the workflow, as it answered.
    pub done: Vec<StatusId>,
    /// Who closed the sprint: the actor of every change it makes.
    pub actor: AccountId,
    /// When the sprint was closed.
    pub occurred_at: Timestamp,
}

impl SprintRelease {
    /// Whether the issue goes: it is in the sprint and unfinished. A
    /// subtask is never in it: it is where its parent is (D55).
    pub fn takes(&self, issue: &Issue) -> bool {
        issue.project_id() == self.project_id
            && issue.sprint_id() == Some(self.sprint)
            && !self.done.contains(&issue.status_id())
    }

    /// The same release with its unfinished issues going to the backlog:
    /// what the repository does when the sprint chosen for them was itself
    /// closed before this release arrived (a delivery retried after a later
    /// one, D29, D56), so that no issue goes to a closed sprint.
    #[must_use]
    pub fn to_backlog(self) -> Self {
        Self {
            move_to: None,
            ..self
        }
    }

    /// The issue in its new sprint, at its next revision, and the
    /// `IssueFieldChanged` of its sprint, made by who closed it. It is
    /// updated at the moment of the close, unless it was updated later; the
    /// event says the same moment, so the history keeps the order of the
    /// revisions.
    pub fn applied_to(&self, issue: &Issue, event_id: Id) -> (Issue, IssueEvent) {
        let moved = issue.replanned(self.move_to, self.occurred_at);
        let event = IssueEvent::IssueFieldChanged {
            event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            issue_id: issue.id(),
            revision: moved.revision(),
            field: IssueField::Sprint,
            old_value: issue.sprint_id().map(|sprint| sprint.as_id().to_string()),
            new_value: self.move_to.map(|sprint| sprint.as_id().to_string()),
            account_id: self.actor,
            occurred_at: moved.updated_at(),
        };
        (moved, event)
    }
}

/// What releasing a version asks of its issues (E7-1, D84): those in it that
/// are not in a status of the done group go to `move_to`, another unreleased
/// version of the project, or are left without one. The done ones stay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRelease {
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub version: VersionId,
    pub move_to: Option<VersionId>,
    /// The statuses of the done group of the workflow, as it answered.
    pub done: Vec<StatusId>,
    /// Who released the version: the actor of every change it makes.
    pub actor: AccountId,
    /// When the version was released.
    pub occurred_at: Timestamp,
}

impl VersionRelease {
    /// Whether the issue goes: it is in the version and still open.
    pub fn takes(&self, issue: &Issue) -> bool {
        issue.project_id() == self.project_id
            && issue.version_id() == Some(self.version)
            && !self.done.contains(&issue.status_id())
    }

    /// The same release leaving its open issues without a version: what the
    /// repository does when the version chosen for them was itself released
    /// before this one arrived, so that no issue goes to a released version.
    #[must_use]
    pub fn to_none(self) -> Self {
        Self {
            move_to: None,
            ..self
        }
    }

    /// The issue in its new version, at its next revision, and the
    /// `IssueFieldChanged` of its version, made by who released it and dated
    /// as [`SprintRelease::applied_to`] does.
    pub fn applied_to(&self, issue: &Issue, event_id: Id) -> (Issue, IssueEvent) {
        let moved = issue.reversioned(self.move_to, self.occurred_at);
        let event = IssueEvent::IssueFieldChanged {
            event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            issue_id: issue.id(),
            revision: moved.revision(),
            field: IssueField::Version,
            old_value: issue
                .version_id()
                .map(|version| version.as_id().to_string()),
            new_value: self.move_to.map(|version| version.as_id().to_string()),
            account_id: self.actor,
            occurred_at: moved.updated_at(),
        };
        (moved, event)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::domain::{IssueId, IssueNumber, IssueTitle, IssueType, Labels, Rank};

    fn id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn issue(project: ProjectId, status: StatusId, sprint: Option<SprintId>) -> Issue {
        Issue::restore(
            IssueId::new(id()),
            project,
            OrganizationId::new(id()),
            IssueNumber::FIRST,
            IssueType::Task,
            IssueTitle::new("Publicar la aplicación").unwrap(),
            None,
            status,
            None,
            None,
            None,
            None,
            Labels::default(),
            None,
            None,
            sprint,
            AccountId::new(id()),
            at("2026-11-20T10:00:00Z"),
            at("2026-11-20T10:00:00Z"),
            4,
            Rank::between(None, None).unwrap(),
        )
    }

    #[test]
    fn only_the_unfinished_issues_of_the_sprint_go() {
        let project = ProjectId::new(id());
        let (to_do, done) = (StatusId::new(id()), StatusId::new(id()));
        let (sprint, next) = (SprintId::new(id()), SprintId::new(id()));
        let release = SprintRelease {
            organization_id: OrganizationId::new(id()),
            project_id: project,
            sprint,
            move_to: Some(next),
            done: vec![done],
            actor: AccountId::new(id()),
            occurred_at: at("2026-11-30T10:00:00Z"),
        };
        assert!(release.takes(&issue(project, to_do, Some(sprint))));
        assert!(!release.takes(&issue(project, done, Some(sprint))));
        assert!(!release.takes(&issue(project, to_do, Some(next))));
        assert!(!release.takes(&issue(project, to_do, None)));
        assert!(!release.takes(&issue(ProjectId::new(id()), to_do, Some(sprint))));

        let pending = issue(project, to_do, Some(sprint));
        let (moved, event) = release.applied_to(&pending, id());
        assert_eq!(moved.sprint_id(), Some(next));
        assert_eq!(moved.revision(), 5);
        assert_eq!(moved.updated_at(), at("2026-11-30T10:00:00Z"));
        assert_eq!(event.occurred_at(), at("2026-11-30T10:00:00Z"));
        assert!(matches!(
            event,
            IssueEvent::IssueFieldChanged {
                field: IssueField::Sprint,
                revision: 5,
                ref old_value,
                ref new_value,
                ..
            } if *old_value == Some(sprint.as_id().to_string())
                && *new_value == Some(next.as_id().to_string())
        ));
    }

    #[test]
    fn a_move_after_a_later_update_is_dated_by_that_update() {
        let project = ProjectId::new(id());
        let (to_do, sprint) = (StatusId::new(id()), SprintId::new(id()));
        let release = SprintRelease {
            organization_id: OrganizationId::new(id()),
            project_id: project,
            sprint,
            move_to: Some(SprintId::new(id())),
            done: Vec::new(),
            actor: AccountId::new(id()),
            // Closed before the issue was last updated.
            occurred_at: at("2026-11-19T10:00:00Z"),
        }
        .to_backlog();
        let (moved, event) = release.applied_to(&issue(project, to_do, Some(sprint)), id());
        assert_eq!(moved.sprint_id(), None);
        assert_eq!(moved.updated_at(), at("2026-11-20T10:00:00Z"));
        assert_eq!(event.occurred_at(), at("2026-11-20T10:00:00Z"));
    }
}
