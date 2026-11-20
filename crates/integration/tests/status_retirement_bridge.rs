//! The retirement bridge answers workflow with what issues decides, and the
//! reaction to `StatusRemoved` makes the retirement permanent (D41), over
//! the in-memory issue repository.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_integration::{IssuesStatusRetirement, STATUS_RETIREMENT, StatusRetirementReaction};
use ceiba_issues::application::ports::{CreateOutcome, IssueRepository};
use ceiba_issues::domain::{
    AccountId, Creation, Issue, IssueId, IssueType, NewIssue, OrganizationId,
    ProjectId as IssuesProjectId, ProjectKey, Status, StatusId as IssuesStatusId,
};
use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_kernel::{Clock, EventHandler, Id, IdGenerator, Timestamp};
use ceiba_workflow::application::ports::{Retirement, StatusRetirement};
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, ProjectId, StatusId, StatusName, WorkflowEvent,
};
use futures::executor::block_on;

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap()
}

struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        now()
    }
}

struct NewIds;

impl IdGenerator for NewIds {
    fn generate(&self) -> Id {
        Id::new_v7(now())
    }
}

fn new_id() -> Id {
    Id::new_v7(now())
}

fn bridge(
    issues: &InMemoryIssueRepository,
) -> IssuesStatusRetirement<InMemoryIssueRepository, FixedClock, NewIds> {
    IssuesStatusRetirement::new(issues.clone(), FixedClock, NewIds)
}

/// Stores an issue of the project in the status.
fn store_issue(issues: &InMemoryIssueRepository, project: ProjectId, status: StatusId) {
    let status = Status {
        id: IssuesStatusId::new(status.as_id()),
        name: "Pendiente".to_owned(),
    };
    let draft = Issue::create(
        NewIssue {
            id: IssueId::new(new_id()),
            project_id: IssuesProjectId::new(project.as_id()),
            organization_id: OrganizationId::new(new_id()),
            project_key: &ProjectKey::new("APP"),
            issue_type: IssueType::Task,
            title: "Publicar la aplicación",
            description: None,
            parent: None,
            status: &status,
        },
        Creation {
            event_id: new_id(),
            actor: AccountId::new(new_id()),
            now: now(),
        },
    )
    .unwrap();
    let outcome = block_on(issues.create(draft, now())).unwrap();
    assert!(matches!(outcome, CreateOutcome::Created(_)));
}

fn retirement_of(
    issues: &InMemoryIssueRepository,
    project: ProjectId,
    status: StatusId,
) -> Option<ceiba_issues::domain::StatusRetirement> {
    block_on(issues.find_retirement(
        IssuesProjectId::new(project.as_id()),
        IssuesStatusId::new(status.as_id()),
    ))
    .unwrap()
}

#[test]
fn a_status_without_issues_is_reserved_for_a_minute() {
    let issues = InMemoryIssueRepository::new();
    let (project, status) = (ProjectId::new(new_id()), StatusId::new(new_id()));
    let Retirement::Reserved(reservation) =
        block_on(bridge(&issues).reserve(project, status)).unwrap()
    else {
        panic!("the status has no issues");
    };
    assert_eq!(
        reservation.until,
        Timestamp::parse_rfc3339("2026-11-20T10:01:00Z").unwrap()
    );
    let held = retirement_of(&issues, project, status)
        .and_then(|mark| mark.reservation())
        .unwrap();
    assert_eq!(held.id.as_id(), reservation.id.as_id());
}

#[test]
fn a_status_with_issues_is_not_reserved() {
    let issues = InMemoryIssueRepository::new();
    let (project, status) = (ProjectId::new(new_id()), StatusId::new(new_id()));
    store_issue(&issues, project, status);
    let answer = block_on(bridge(&issues).reserve(project, status)).unwrap();
    assert_eq!(answer, Retirement::HasIssues);
}

#[test]
fn a_second_reservation_while_the_first_holds_is_a_change_meanwhile() {
    let issues = InMemoryIssueRepository::new();
    let (project, status) = (ProjectId::new(new_id()), StatusId::new(new_id()));
    block_on(bridge(&issues).reserve(project, status)).unwrap();
    let answer = block_on(bridge(&issues).reserve(project, status)).unwrap();
    assert_eq!(answer, Retirement::Changed);
}

#[test]
fn releasing_frees_the_status() {
    let issues = InMemoryIssueRepository::new();
    let (project, status) = (ProjectId::new(new_id()), StatusId::new(new_id()));
    let Retirement::Reserved(reservation) =
        block_on(bridge(&issues).reserve(project, status)).unwrap()
    else {
        panic!("the status has no issues");
    };
    block_on(bridge(&issues).release(project, status, reservation.id)).unwrap();
    let mark = retirement_of(&issues, project, status).unwrap();
    assert_eq!(mark.reservation(), None);
    assert!(!mark.is_retired());
}

#[test]
fn status_removed_makes_the_retirement_permanent_and_can_be_repeated() {
    let issues = InMemoryIssueRepository::new();
    let (project, status) = (ProjectId::new(new_id()), StatusId::new(new_id()));
    let reaction = StatusRetirementReaction::new(issues.clone());
    assert_eq!(reaction.subscription(), STATUS_RETIREMENT);
    let event = WorkflowEvent::StatusRemoved {
        event_id: new_id(),
        project_id: project,
        status_id: status,
        name: StatusName::new("Pendiente").unwrap(),
        account_id: WorkflowAccountId::new(new_id()),
        occurred_at: now(),
    };
    block_on(reaction.handle(&event)).unwrap();
    block_on(reaction.handle(&event)).unwrap();
    let mark = retirement_of(&issues, project, status).unwrap();
    assert!(mark.is_retired());
}
