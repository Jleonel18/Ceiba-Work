//! Removing a status across the two modules (D42), over their in-memory
//! adapters: the retirement bridge answers workflow with what issues
//! decides, the reaction to `StatusRetiring` ends a removal left halfway,
//! and a process frozen for an hour in the middle of a removal never leaves
//! an issue in a removed status.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Mutex;

use ceiba_integration::{
    IssuesStatusRetirement, STATUS_REMOVAL, StatusRemovalReaction, WorkflowInitialStatus,
};
use ceiba_issues::application::ports::{
    CreateOutcome, EventPublisher as IssuesEvents, IssueAction, IssueRepository, ProjectAccess,
    ProjectPermission, StorageError as IssuesStorageError,
};
use ceiba_issues::application::{CreateIssue, CreateIssueCommand, CreateIssueError};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, Creation, Issue, IssueEvent, IssueId, IssueType, NewIssue,
    OrganizationId as IssuesOrganizationId, ProjectId as IssuesProjectId, ProjectKey, Status,
    StatusId as IssuesStatusId,
};
use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_kernel::{Clock, EventHandler, Id, IdGenerator, Timestamp};
use ceiba_workflow::application::ports::{
    EventPublisher, Retirement, SaveOutcome, StatusRetirement, StorageError, WorkflowRepository,
};
use ceiba_workflow::application::{
    PrepareProjectWorkflow, ProjectCreatedNotice, RemovalOutcome, ResumeStatusRemoval,
};
use ceiba_workflow::domain::{
    AccountId, Change, OrganizationId, ProjectId, RetirementMark, StatusCategory, StatusId,
    Workflow, WorkflowEvent, WorkflowTemplate,
};
use ceiba_workflow::testing::InMemoryWorkflowRepository;
use futures::executor::block_on;

/// A clock the test moves forward.
struct TestClock(Mutex<Timestamp>);

impl TestClock {
    fn at(text: &str) -> Self {
        Self(Mutex::new(Timestamp::parse_rfc3339(text).unwrap()))
    }

    fn set(&self, text: &str) {
        *self.0.lock().unwrap() = Timestamp::parse_rfc3339(text).unwrap();
    }
}

impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

struct NewIds;

impl IdGenerator for NewIds {
    fn generate(&self) -> Id {
        Id::new_v7(Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap())
    }
}

/// Keeps nothing: the stored events are what count.
struct NoEvents;

impl EventPublisher for NoEvents {
    async fn publish(&self, _event: WorkflowEvent) -> Result<(), StorageError> {
        Ok(())
    }
}

impl IssuesEvents for NoEvents {
    async fn publish(&self, _event: IssueEvent) -> Result<(), IssuesStorageError> {
        Ok(())
    }
}

/// Everyone may write in every project, whose key is `APP`.
struct EveryoneWrites;

impl ProjectAccess for EveryoneWrites {
    async fn permission(
        &self,
        _actor: IssuesAccountId,
        _organization: IssuesOrganizationId,
        _project: IssuesProjectId,
        _action: IssueAction,
    ) -> Result<ProjectPermission, IssuesStorageError> {
        Ok(ProjectPermission::Allowed {
            key: ProjectKey::new("APP"),
        })
    }
}

/// The two modules of one server, in memory.
struct System {
    workflows: InMemoryWorkflowRepository,
    issues: InMemoryIssueRepository,
    clock: TestClock,
    project: ProjectId,
    organization: OrganizationId,
    admin: AccountId,
}

impl System {
    /// A project with the Scrum workflow and «Pendiente» as its first
    /// status, of the to-do group: the initial status of new issues.
    fn new() -> Self {
        let system = Self {
            workflows: InMemoryWorkflowRepository::new(),
            issues: InMemoryIssueRepository::new(),
            clock: TestClock::at("2026-11-20T10:00:00Z"),
            project: ProjectId::new(NewIds.generate()),
            organization: OrganizationId::new(NewIds.generate()),
            admin: AccountId::new(NewIds.generate()),
        };
        block_on(
            PrepareProjectWorkflow::new(&system.workflows, &NoEvents, &system.clock, &NewIds)
                .execute(ProjectCreatedNotice {
                    project: system.project,
                    organization: system.organization,
                    template: WorkflowTemplate::Scrum,
                    language: None,
                    creator: system.admin,
                }),
        )
        .unwrap();
        let mut workflow = system.workflow();
        let pending = StatusId::new(NewIds.generate());
        let added = workflow
            .add_status(pending, "Pendiente", StatusCategory::ToDo, system.change())
            .unwrap();
        system.save(&workflow, added);
        let mut order: Vec<StatusId> = workflow.statuses().iter().map(|s| s.id()).collect();
        order.rotate_right(1);
        let reordered = workflow.reorder(&order, system.change()).unwrap();
        system.save(&workflow, reordered);
        system
    }

    fn change(&self) -> Change {
        Change {
            event_id: NewIds.generate(),
            actor: self.admin,
            now: self.clock.now(),
        }
    }

    fn workflow(&self) -> Workflow {
        block_on(self.workflows.find(self.project))
            .unwrap()
            .unwrap()
    }

    fn save(&self, workflow: &Workflow, event: WorkflowEvent) {
        let saved = block_on(self.workflows.save(workflow, &[event])).unwrap();
        assert_eq!(saved, SaveOutcome::Saved);
    }

    fn status(&self, name: &str) -> StatusId {
        self.workflow()
            .statuses()
            .iter()
            .find(|status| status.name().as_str() == name)
            .map(|status| status.id())
            .unwrap()
    }

    fn bridge(&self) -> IssuesStatusRetirement<InMemoryIssueRepository> {
        IssuesStatusRetirement::new(self.issues.clone())
    }

    /// The first step of removing the status, as `ConfigureWorkflow` does
    /// it: the process stops right after.
    fn mark(&self, status: StatusId) -> RetirementMark {
        let mut workflow = self.workflow();
        let retiring = workflow.begin_removal(status, self.change()).unwrap();
        self.save(&workflow, retiring);
        workflow.status(status).unwrap().retiring().unwrap()
    }

    /// A member creates an issue through the use case: it reads the initial
    /// status from the workflow, as the server does.
    fn create_issue(&self, title: &str) -> Result<Issue, CreateIssueError> {
        let statuses = WorkflowInitialStatus::new(self.workflows.clone());
        block_on(
            CreateIssue::new(
                &self.issues,
                &EveryoneWrites,
                &statuses,
                &NoEvents,
                &self.clock,
                &NewIds,
            )
            .execute(
                IssuesAccountId::new(NewIds.generate()),
                IssuesOrganizationId::new(self.organization.as_id()),
                IssuesProjectId::new(self.project.as_id()),
                CreateIssueCommand {
                    issue_type: IssueType::Task,
                    title: title.to_owned(),
                    description: None,
                    parent: None,
                },
            ),
        )
        .map(|created| created.issue)
    }

    /// A creation that read the workflow before the mark, when the status
    /// was still offered, and reaches its save now.
    fn create_from_an_old_read(&self, status: StatusId) -> CreateOutcome {
        let status = Status {
            id: IssuesStatusId::new(status.as_id()),
            name: "Pendiente".to_owned(),
        };
        let draft = Issue::create(
            NewIssue {
                id: IssueId::new(NewIds.generate()),
                project_id: IssuesProjectId::new(self.project.as_id()),
                organization_id: IssuesOrganizationId::new(self.organization.as_id()),
                project_key: &ProjectKey::new("APP"),
                issue_type: IssueType::Task,
                title: "Leída antes de la marca",
                description: None,
                parent: None,
                status: &status,
            },
            Creation {
                event_id: NewIds.generate(),
                actor: IssuesAccountId::new(NewIds.generate()),
                now: self.clock.now(),
            },
        )
        .unwrap();
        block_on(self.issues.create(draft, &[])).unwrap()
    }

    fn resume(&self, status: StatusId, mark: RetirementMark) -> RemovalOutcome {
        let bridge = self.bridge();
        block_on(
            ResumeStatusRemoval::new(&self.workflows, &bridge, &NoEvents, &self.clock, &NewIds)
                .execute(self.admin, self.project, status, mark),
        )
        .unwrap()
    }

    fn issues_in(&self, status: StatusId) -> usize {
        self.issues
            .issues_of(IssuesProjectId::new(self.project.as_id()))
            .iter()
            .filter(|issue| issue.status_id().as_id() == status.as_id())
            .count()
    }
}

#[test]
fn the_bridge_answers_what_issues_decides_for_each_mark() {
    let system = System::new();
    let pending = system.status("Pendiente");
    let mark = system.mark(pending);
    let bridge = system.bridge();
    assert_eq!(
        block_on(bridge.retire(system.project, pending, mark)).unwrap(),
        Retirement::Retired
    );
    // The same mark again: the same answer, without counting again.
    assert_eq!(
        block_on(bridge.retire(system.project, pending, mark)).unwrap(),
        Retirement::Retired
    );
    // A status with issues, and then an older mark of it.
    let to_do = system.status("Por hacer");
    system.create_issue("Publicar la aplicación").unwrap();
    assert_eq!(system.issues_in(to_do), 1);
    let later = RetirementMark::new(9);
    assert_eq!(
        block_on(bridge.retire(system.project, to_do, later)).unwrap(),
        Retirement::HasIssues
    );
    assert_eq!(
        block_on(bridge.retire(system.project, to_do, RetirementMark::new(8))).unwrap(),
        Retirement::Superseded
    );
}

/// The sequence of the review of CodeRabbit on `41b2f5d`: the process that
/// removes the status freezes, an hour goes by, other members create
/// issues, and the process wakes up and saves the removal.
#[test]
fn a_process_frozen_for_an_hour_never_leaves_an_issue_in_a_removed_status() {
    let system = System::new();
    let pending = system.status("Pendiente");
    assert_eq!(
        system.create_issue("Antes").unwrap().status_id().as_id(),
        pending.as_id()
    );
    let to_do = system.status("Por hacer");
    // Moved away (E4-3 will do it); for this test, a status without issues.
    let mut workflow = system.workflow();
    let empty = StatusId::new(NewIds.generate());
    let added = workflow
        .add_status(empty, "Vacía", StatusCategory::ToDo, system.change())
        .unwrap();
    system.save(&workflow, added);
    let mut order: Vec<StatusId> = workflow.statuses().iter().map(|s| s.id()).collect();
    order.rotate_right(1);
    let reordered = workflow.reorder(&order, system.change()).unwrap();
    system.save(&workflow, reordered);

    // Marked and retired; the process freezes before the last step.
    let mark = system.mark(empty);
    assert_eq!(
        block_on(system.bridge().retire(system.project, empty, mark)).unwrap(),
        Retirement::Retired
    );
    system.clock.set("2026-11-20T11:00:00Z");
    // Nobody is offered the status any more…
    let created = system.create_issue("Durante").unwrap();
    assert_eq!(created.status_id().as_id(), pending.as_id());
    // …and a creation that read the workflow before the mark is refused,
    // however late it arrives.
    assert_eq!(
        system.create_from_an_old_read(empty),
        CreateOutcome::StatusRetired
    );

    // The process wakes up and ends the removal.
    let RemovalOutcome::Removed(workflow) = system.resume(empty, mark) else {
        panic!("the removal did not end");
    };
    assert!(workflow.status(empty).is_none());
    assert_eq!(system.issues_in(empty), 0);
    assert!(workflow.status(to_do).is_some());
}

#[test]
fn the_reaction_to_status_retiring_ends_a_removal_left_halfway() {
    let system = System::new();
    let pending = system.status("Pendiente");
    system.mark(pending);
    let event = system
        .workflows
        .stored_events()
        .into_iter()
        .rfind(|event| event.name() == "StatusRetiring")
        .unwrap();
    let reaction = StatusRemovalReaction::new(
        system.workflows.clone(),
        system.bridge(),
        NoEvents,
        TestClock::at("2026-11-20T10:00:05Z"),
        NewIds,
    );
    assert_eq!(reaction.subscription(), STATUS_REMOVAL);
    block_on(reaction.handle(&event)).unwrap();
    assert!(system.workflow().status(pending).is_none());
    // Delivered again: the removal already ended, nothing changes.
    let stored = system.workflows.stored_events().len();
    block_on(reaction.handle(&event)).unwrap();
    assert_eq!(system.workflows.stored_events().len(), stored);
    let removed: Vec<WorkflowEvent> = system
        .workflows
        .stored_events()
        .into_iter()
        .filter(|event| event.name() == "StatusRemoved")
        .collect();
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].actor(), system.admin);
}

#[test]
fn the_reaction_brings_back_a_status_with_issues() {
    let system = System::new();
    let pending = system.status("Pendiente");
    system.create_issue("Publicar la aplicación").unwrap();
    system.mark(pending);
    let event = system
        .workflows
        .stored_events()
        .into_iter()
        .rfind(|event| event.name() == "StatusRetiring")
        .unwrap();
    let reaction = StatusRemovalReaction::new(
        system.workflows.clone(),
        system.bridge(),
        NoEvents,
        TestClock::at("2026-11-20T10:00:05Z"),
        NewIds,
    );
    block_on(reaction.handle(&event)).unwrap();
    let workflow = system.workflow();
    assert!(!workflow.status(pending).unwrap().is_retiring());
    // Back in the workflow, it is again the initial status.
    assert_eq!(workflow.initial_status().id(), pending);
}

#[test]
fn a_failing_reaction_leaves_the_event_to_try_again() {
    let system = System::new();
    let pending = system.status("Pendiente");
    system.mark(pending);
    let event = system
        .workflows
        .stored_events()
        .into_iter()
        .rfind(|event| event.name() == "StatusRetiring")
        .unwrap();
    let reaction = StatusRemovalReaction::new(
        system.workflows.clone(),
        system.bridge(),
        NoEvents,
        TestClock::at("2026-11-20T10:00:05Z"),
        NewIds,
    );
    system.workflows.fail_next_save("the database is down");
    assert!(block_on(reaction.handle(&event)).is_err());
    assert!(system.workflow().status(pending).unwrap().is_retiring());
    // The delivery tries again later, and then it ends.
    block_on(reaction.handle(&event)).unwrap();
    assert!(system.workflow().status(pending).is_none());
}
