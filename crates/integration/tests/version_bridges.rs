//! The bridges between issues and planning about the versions (E7-1, D84):
//! what a version is before an issue goes to it, and the reaction to a
//! released one, over their in-memory adapters.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_integration::{
    PlanningVersions, VERSION_RELEASED, VersionReleasedReaction, WorkflowDoneStatuses,
};
use ceiba_issues::application::ports::{
    EventPublisher, IssueRepository, PlanningVersion, SavedEdit, StorageError, VersionInPlanning,
};
use ceiba_issues::domain::{
    AccountId, Creation, Issue, IssueEdit, IssueEvent, IssueId, IssueType, NewIssue,
    OrganizationId, ProjectId, ProjectKey, Status, StatusId, VersionId,
};
use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_kernel::{EventHandler, Id, IdGenerator, Timestamp};
use ceiba_planning::application::ports::VersionRepository;
use ceiba_planning::domain::{
    AccountId as PlanningAccountId, OrganizationId as PlanningOrganizationId,
    ProjectId as PlanningProjectId, Version, VersionAttributes, VersionChange,
    VersionId as PlanningVersionId,
};
use ceiba_planning::testing::InMemoryVersionRepository;
use ceiba_workflow::testing::InMemoryWorkflowRepository;
use futures::executor::block_on;

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-12-24T10:00:00Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

struct NewIds;

impl IdGenerator for NewIds {
    fn generate(&self) -> Id {
        new_id()
    }
}

/// Tells nobody.
struct Nobody;

impl EventPublisher for Nobody {
    async fn publish(&self, _event: IssueEvent) -> Result<(), StorageError> {
        Ok(())
    }
}

fn change() -> VersionChange {
    VersionChange {
        event_id: new_id(),
        actor: PlanningAccountId::new(new_id()),
        now: now(),
    }
}

async fn version_in(versions: &InMemoryVersionRepository, project: ProjectId) -> Version {
    let (version, event) = Version::create(
        PlanningVersionId::new(new_id()),
        PlanningOrganizationId::new(new_id()),
        PlanningProjectId::new(project.as_id()),
        VersionAttributes {
            name: &new_id().to_string(),
            description: None,
            release_date: None,
        },
        change(),
    )
    .unwrap();
    versions.create(version.clone(), event).await.unwrap();
    version
}

#[test]
fn a_version_is_open_released_or_missing_as_planning_says() {
    block_on(async {
        let versions = InMemoryVersionRepository::new();
        let project = ProjectId::new(new_id());
        let open = version_in(&versions, project).await;
        let released = version_in(&versions, project).await;
        let (saved, event) = released.release(None, change()).unwrap();
        versions.save(saved, 1, event).await.unwrap();
        let elsewhere = version_in(&versions, ProjectId::new(new_id())).await;
        let bridge = PlanningVersions::new(versions);
        for (version, expected) in [
            (open.id().as_id(), VersionInPlanning::Open),
            (released.id().as_id(), VersionInPlanning::Released),
            (elsewhere.id().as_id(), VersionInPlanning::Missing),
            (new_id(), VersionInPlanning::Missing),
        ] {
            assert_eq!(
                bridge.find(project, VersionId::new(version)).await.unwrap(),
                expected
            );
        }
    });
}

#[test]
fn releasing_a_version_moves_its_open_issues_once() {
    block_on(async {
        let issues = InMemoryIssueRepository::new();
        let versions = InMemoryVersionRepository::new();
        let project = ProjectId::new(new_id());
        let version = version_in(&versions, project).await;
        let next = version_in(&versions, project).await;
        let draft = Issue::create(
            NewIssue {
                id: IssueId::new(new_id()),
                project_id: project,
                organization_id: OrganizationId::new(version.organization_id().as_id()),
                project_key: &ProjectKey::new("PC"),
                issue_type: IssueType::Epic,
                title: "Acceso",
                description: None,
                parent: None,
                status: &Status {
                    id: StatusId::new(new_id()),
                    name: "Por hacer".to_owned(),
                },
            },
            Creation {
                event_id: new_id(),
                actor: AccountId::new(new_id()),
                now: now(),
            },
        )
        .unwrap();
        let ceiba_issues::application::ports::CreateOutcome::Created(created) =
            issues.create(draft, &[]).await.unwrap()
        else {
            panic!("the issue is created");
        };
        let inside = created
            .0
            .edit(
                IssueEdit {
                    title: "Acceso",
                    description: None,
                    assignee: None,
                    priority: None,
                    points: None,
                    parent: None,
                    labels: &[],
                    start_date: None,
                    due_date: None,
                    sprint: None,
                    version: Some(VersionId::new(version.id().as_id())),
                    blockers: None,
                },
                now(),
            )
            .unwrap()
            .issue;
        assert!(matches!(
            issues.edit(inside.clone(), 1, &[], &[]).await.unwrap(),
            SavedEdit::Saved(_)
        ));

        let reaction = VersionReleasedReaction::new(
            issues.clone(),
            WorkflowDoneStatuses::new(InMemoryWorkflowRepository::new()),
            Nobody,
            NewIds,
        );
        assert_eq!(reaction.subscription(), VERSION_RELEASED);
        let (_, released) = version.release(Some(next.id()), change()).unwrap();
        reaction.handle(&released).await.unwrap();
        let moved = issues.find(inside.id()).await.unwrap().unwrap();
        assert_eq!(moved.version_id(), Some(VersionId::new(next.id().as_id())));
        // Delivered again (D29): nothing moves twice.
        let events = issues.stored_event_ids().len();
        reaction.handle(&released).await.unwrap();
        assert_eq!(issues.stored_event_ids().len(), events);
        assert_eq!(issues.find(inside.id()).await.unwrap(), Some(moved));
    });
}
