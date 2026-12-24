//! The bridges between issues and planning (E6-2, E6-3): what a sprint is
//! before an issue goes to it (D55), which statuses are done when a sprint
//! closes, and the reaction that moves the unfinished issues of a closed
//! sprint (D56), over their in-memory adapters.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_integration::{
    PlanningSprints, SPRINT_CLOSED, SprintClosedReaction, WorkflowDoneStatuses,
};
use ceiba_issues::application::ports::{
    DoneStatuses, EventPublisher, IssueRepository, PlanningSprint, SavedEdit, SavedTransition,
    SprintInPlanning, StorageError,
};
use ceiba_issues::domain::{
    AccountId, Creation, Issue, IssueEdit, IssueEvent, IssueId, IssueType, NewIssue,
    OrganizationId, Placement, ProjectId, ProjectKey, SprintId, Status, StatusId,
};
use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_kernel::{EventHandler, Id, IdGenerator, Language, Timestamp};
use ceiba_planning::application::ports::SprintRepository;
use ceiba_planning::domain::{
    AccountId as PlanningAccountId, OrganizationId as PlanningOrganizationId,
    ProjectId as PlanningProjectId, Sprint, SprintAttributes, SprintCreation, SprintEvent,
    SprintId as PlanningSprintId, SprintName, SprintState,
};
use ceiba_planning::testing::InMemorySprintRepository;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId, StatusCategory, Workflow, WorkflowTemplate,
};
use ceiba_workflow::testing::InMemoryWorkflowRepository;
use futures::executor::block_on;

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-30T10:00:00Z").unwrap()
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

async fn sprint_in(
    sprints: &InMemorySprintRepository,
    project: PlanningProjectId,
    state: SprintState,
) -> Sprint {
    let (created, event) = Sprint::create(
        PlanningSprintId::new(new_id()),
        PlanningOrganizationId::new(new_id()),
        project,
        SprintAttributes {
            name: "Sprint 1",
            goal: None,
            start_date: None,
            end_date: None,
        },
        SprintCreation {
            event_id: new_id(),
            actor: PlanningAccountId::new(new_id()),
            now: now(),
        },
    )
    .unwrap();
    let sprint = Sprint::restore(
        created.id(),
        created.organization_id(),
        created.project_id(),
        created.name().clone(),
        None,
        None,
        None,
        state,
        1,
        now(),
        now(),
    );
    sprints.create(sprint.clone(), event).await.unwrap();
    sprint
}

#[test]
fn a_sprint_is_open_closed_or_missing_as_planning_says() {
    block_on(async {
        let sprints = InMemorySprintRepository::new();
        let project = PlanningProjectId::new(new_id());
        let planned = sprint_in(&sprints, project, SprintState::Planned).await;
        let active = sprint_in(&sprints, project, SprintState::Active).await;
        let closed = sprint_in(&sprints, project, SprintState::Closed).await;
        let elsewhere = sprint_in(
            &sprints,
            PlanningProjectId::new(new_id()),
            SprintState::Planned,
        )
        .await;
        let bridge = PlanningSprints::new(sprints);
        let ask = |sprint: PlanningSprintId| {
            bridge.find(
                ProjectId::new(project.as_id()),
                SprintId::new(sprint.as_id()),
            )
        };
        assert_eq!(ask(planned.id()).await.unwrap(), SprintInPlanning::Open);
        assert_eq!(ask(active.id()).await.unwrap(), SprintInPlanning::Open);
        assert_eq!(ask(closed.id()).await.unwrap(), SprintInPlanning::Closed);
        assert_eq!(
            ask(elsewhere.id()).await.unwrap(),
            SprintInPlanning::Missing
        );
        assert_eq!(
            ask(PlanningSprintId::new(new_id())).await.unwrap(),
            SprintInPlanning::Missing
        );
    });
}

/// A prepared Scrum workflow, and the statuses issues knows of it.
async fn workflow(workflows: &InMemoryWorkflowRepository, project: WorkflowProjectId) -> Workflow {
    let (workflow, event) = Workflow::from_template(
        project,
        WorkflowOrganizationId::new(new_id()),
        WorkflowTemplate::Scrum,
        Language::Spanish,
        new_id,
        new_id(),
        WorkflowAccountId::new(new_id()),
        now(),
    );
    workflows.save_new(&workflow, &[event]).await.unwrap();
    workflow
}

#[test]
fn the_done_statuses_are_those_of_the_done_group() {
    block_on(async {
        let workflows = InMemoryWorkflowRepository::new();
        let project = WorkflowProjectId::new(new_id());
        let done = WorkflowDoneStatuses::new(workflows.clone());
        // Not prepared yet: no status is done.
        assert!(
            done.of(ProjectId::new(project.as_id()))
                .await
                .unwrap()
                .is_empty()
        );
        let workflow = workflow(&workflows, project).await;
        let expected: Vec<StatusId> = workflow
            .statuses()
            .iter()
            .filter(|status| status.category() == StatusCategory::Done)
            .map(|status| StatusId::new(status.id().as_id()))
            .collect();
        assert_eq!(
            done.of(ProjectId::new(project.as_id())).await.unwrap(),
            expected
        );
        assert_eq!(expected.len(), 1);
    });
}

async fn issue_in(
    issues: &InMemoryIssueRepository,
    project: ProjectId,
    organization: OrganizationId,
    status: &Status,
    sprint: SprintId,
) -> Issue {
    let draft = Issue::create(
        NewIssue {
            id: IssueId::new(new_id()),
            project_id: project,
            organization_id: organization,
            project_key: &ProjectKey::new("PC"),
            issue_type: IssueType::Task,
            title: "Tarea",
            description: None,
            parent: None,
            status,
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
    let issue = created.0;
    let labels: Vec<String> = Vec::new();
    let planned = issue
        .edit(
            IssueEdit {
                title: "Tarea",
                description: None,
                assignee: None,
                priority: None,
                points: None,
                parent: None,
                labels: &labels,
                start_date: None,
                due_date: None,
                sprint: Some(sprint),
                version: None,
                blockers: None,
            },
            now(),
        )
        .unwrap()
        .issue;
    assert!(matches!(
        issues.edit(planned.clone(), 1, &[], &[]).await.unwrap(),
        SavedEdit::Saved(_)
    ));
    planned
}

#[test]
fn closing_a_sprint_moves_its_unfinished_issues_once() {
    block_on(async {
        let workflows = InMemoryWorkflowRepository::new();
        let workflow_project = WorkflowProjectId::new(new_id());
        let workflow = workflow(&workflows, workflow_project).await;
        let status_of = |category: StatusCategory| {
            let status = workflow
                .statuses()
                .iter()
                .find(|status| status.category() == category)
                .unwrap();
            Status {
                id: StatusId::new(status.id().as_id()),
                name: status.name().as_str().to_owned(),
            }
        };
        let (to_do, done) = (
            status_of(StatusCategory::ToDo),
            status_of(StatusCategory::Done),
        );
        let issues = InMemoryIssueRepository::new();
        let project = ProjectId::new(workflow_project.as_id());
        let organization = OrganizationId::new(new_id());
        let (sprint, next) = (SprintId::new(new_id()), SprintId::new(new_id()));
        let pending = issue_in(&issues, project, organization, &to_do, sprint).await;
        let finished = issue_in(&issues, project, organization, &to_do, sprint).await;
        let to_done = finished
            .transition(
                &to_do,
                &done,
                Placement::Keep,
                Creation {
                    event_id: new_id(),
                    actor: AccountId::new(new_id()),
                    now: now(),
                },
                new_id(),
            )
            .unwrap();
        assert!(matches!(
            issues.transition(to_done, &[]).await.unwrap(),
            SavedTransition::Moved(_)
        ));
        let reaction = SprintClosedReaction::new(
            issues.clone(),
            WorkflowDoneStatuses::new(workflows),
            Nobody,
            NewIds,
        );
        assert_eq!(reaction.subscription(), SPRINT_CLOSED);
        let closed = SprintEvent::SprintClosed {
            event_id: new_id(),
            organization_id: PlanningOrganizationId::new(organization.as_id()),
            project_id: PlanningProjectId::new(project.as_id()),
            sprint_id: PlanningSprintId::new(sprint.as_id()),
            revision: 3,
            name: SprintName::new("Sprint 1").unwrap(),
            move_to: Some(PlanningSprintId::new(next.as_id())),
            account_id: PlanningAccountId::new(new_id()),
            occurred_at: now(),
        };
        reaction.handle(&closed).await.unwrap();
        let moved = issues.find(pending.id()).await.unwrap().unwrap();
        assert_eq!(moved.sprint_id(), Some(next));
        let stayed = issues.find(finished.id()).await.unwrap().unwrap();
        assert_eq!(stayed.sprint_id(), Some(sprint));
        // Delivered again (D29): nothing moves twice.
        let events = issues.stored_event_ids().len();
        reaction.handle(&closed).await.unwrap();
        assert_eq!(issues.stored_event_ids().len(), events);
        assert_eq!(issues.find(pending.id()).await.unwrap().unwrap(), moved);
    });
}
