//! The unfinished issues of a closed sprint (E6-3, D56), and the open ones
//! of a released version (E7-1, D84), which works the same. Planning closes
//! the sprint; the reaction of this module to `SprintClosed`, in
//! `ceiba-integration`, calls this use case. It does not authorize: who
//! closed the sprint was authorized by planning, and the issues move in
//! their name.

use ceiba_kernel::{IdGenerator, Timestamp};

use super::ports::{
    DoneStatuses, EventPublisher, IssueRepository, RecordedVersion, ReleasedSprint, StorageError,
};
use crate::domain::{
    AccountId, IssueEvent, OrganizationId, ProjectId, SprintId, SprintRelease, VersionId,
    VersionRelease,
};

/// A sprint that was closed, as `SprintClosed` tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClosedSprint {
    pub organization: OrganizationId,
    pub project: ProjectId,
    pub sprint: SprintId,
    /// Where its unfinished issues go: a planned sprint, or the backlog.
    pub move_to: Option<SprintId>,
    pub actor: AccountId,
    pub occurred_at: Timestamp,
}

/// Use case: moves the unfinished issues of a closed sprint, those not in a
/// status of the done group, to the sprint chosen or to the backlog, and
/// records the closing so that no issue goes to that sprint afterwards.
/// Repeating it changes nothing (D29). Answers the events of the issues
/// that moved.
pub struct ReleaseClosedSprint<'a, R, D, E, G> {
    issues: &'a R,
    done: &'a D,
    events: &'a E,
    ids: &'a G,
}

impl<'a, R, D, E, G> ReleaseClosedSprint<'a, R, D, E, G>
where
    R: IssueRepository,
    D: DoneStatuses,
    E: EventPublisher,
    G: IdGenerator + Sync,
{
    pub fn new(issues: &'a R, done: &'a D, events: &'a E, ids: &'a G) -> Self {
        Self {
            issues,
            done,
            events,
            ids,
        }
    }

    pub async fn execute(&self, closed: ClosedSprint) -> Result<Vec<IssueEvent>, StorageError> {
        let done = self.done.of(closed.project).await?;
        let release = SprintRelease {
            organization_id: closed.organization,
            project_id: closed.project,
            sprint: closed.sprint,
            move_to: closed.move_to,
            done,
            actor: closed.actor,
            occurred_at: closed.occurred_at,
        };
        let events = match self.issues.release_sprint(release, self.ids).await? {
            ReleasedSprint::Released(events) => events,
            ReleasedSprint::AlreadyReleased => Vec::new(),
        };
        for event in &events {
            // Already stored with the issues; telling the others is best
            // effort, as in the other use cases.
            let _ = self.events.publish(event.clone()).await;
        }
        Ok(events)
    }
}

/// A version that was released, as `VersionReleased` tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleasedVersion {
    pub organization: OrganizationId,
    pub project: ProjectId,
    pub version: VersionId,
    /// Where its open issues go: another unreleased version, or none.
    pub move_to: Option<VersionId>,
    pub actor: AccountId,
    pub occurred_at: Timestamp,
}

/// Use case: moves the open issues of a released version, those not in a
/// status of the done group, to the version chosen or to none, and records
/// the release so that no issue goes to that version afterwards. Repeating
/// it changes nothing (D29).
pub struct RecordReleasedVersion<'a, R, D, E, G> {
    issues: &'a R,
    done: &'a D,
    events: &'a E,
    ids: &'a G,
}

impl<'a, R, D, E, G> RecordReleasedVersion<'a, R, D, E, G>
where
    R: IssueRepository,
    D: DoneStatuses,
    E: EventPublisher,
    G: IdGenerator + Sync,
{
    pub fn new(issues: &'a R, done: &'a D, events: &'a E, ids: &'a G) -> Self {
        Self {
            issues,
            done,
            events,
            ids,
        }
    }

    pub async fn execute(&self, released: ReleasedVersion) -> Result<(), StorageError> {
        let release = VersionRelease {
            organization_id: released.organization,
            project_id: released.project,
            version: released.version,
            move_to: released.move_to,
            done: self.done.of(released.project).await?,
            actor: released.actor,
            occurred_at: released.occurred_at,
        };
        if let RecordedVersion::Recorded(events) =
            self.issues.release_version(release, self.ids).await?
        {
            for event in events {
                // Already stored with the issues; telling the others is best
                // effort, as in the other use cases.
                let _ = self.events.publish(event).await;
            }
        }
        Ok(())
    }
}
