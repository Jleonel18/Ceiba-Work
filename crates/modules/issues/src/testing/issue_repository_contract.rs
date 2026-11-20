//! The contract of [`IssueRepository`]: what every adapter of the port must
//! honour. The in-memory adapter runs it in this crate; the SQL adapters
//! will run the same cases in theirs, on SQLite and PostgreSQL (D40).
//!
//! The issue tables refer to projects, organizations, statuses and accounts
//! only by their identifiers, without foreign keys to other modules (D40),
//! so the cases need nothing else stored. `stored_event_ids` reads which
//! events the adapter stored.

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{CreateOutcome, IssueRepository, ReserveOutcome};
use crate::domain::{
    AccountId, Creation, Issue, IssueDraft, IssueEvent, IssueId, IssueNumber, IssueType, NewIssue,
    OrganizationId, ProjectId, ProjectKey, ReservationId, ReservationRefusal, Status, StatusId,
};

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-20T10:00:00.123Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

/// A project of the cases: only identifiers, as the tables keep them.
struct Project {
    id: ProjectId,
    organization: OrganizationId,
    key: ProjectKey,
    status: Status,
}

impl Project {
    fn new() -> Self {
        Self {
            id: ProjectId::new(new_id()),
            organization: OrganizationId::new(new_id()),
            key: ProjectKey::new("PC"),
            status: Status {
                id: StatusId::new(new_id()),
                name: "Por hacer".to_owned(),
            },
        }
    }

    fn draft(&self, issue_type: IssueType, title: &str, parent: Option<&Issue>) -> IssueDraft {
        Issue::create(
            NewIssue {
                id: IssueId::new(new_id()),
                project_id: self.id,
                organization_id: self.organization,
                project_key: &self.key,
                issue_type,
                title,
                description: Some("Como **usuario**\n\n- Uno\n"),
                parent,
                status: &self.status,
            },
            Creation {
                event_id: new_id(),
                actor: AccountId::new(new_id()),
                now: now(),
            },
        )
        .unwrap()
    }
}

/// Stores the draft, read with the workflow just now, and expects it stored.
async fn created<R: IssueRepository>(repository: &R, draft: IssueDraft) -> (Issue, IssueEvent) {
    match repository.create(draft, now()).await.unwrap() {
        CreateOutcome::Created(created) => *created,
        CreateOutcome::StatusRetired => panic!("the status of the issue is not retired"),
    }
}

fn number(value: u32) -> IssueNumber {
    IssueNumber::new(value).unwrap()
}

pub async fn an_unknown_issue_is_not_found<R: IssueRepository>(repository: &R) {
    let found = repository.find(IssueId::new(new_id())).await.unwrap();
    assert_eq!(found, None);
}

pub async fn a_new_issue_is_found_as_it_was_created<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let draft = project.draft(IssueType::Story, "Iniciar sesión con correo", None);
    // What the domain makes of the draft: every field must survive.
    let (expected, expected_event) = draft.clone().numbered(IssueNumber::FIRST);
    let (issue, event) = created(repository, draft).await;
    assert_eq!(issue, expected);
    assert_eq!(event, expected_event);
    let found = repository.find(issue.id()).await.unwrap();
    assert_eq!(found, Some(issue));
    assert!(stored_event_ids().await.contains(&event.id()));
}

pub async fn the_parent_is_kept<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (epic, _) = created(repository, project.draft(IssueType::Epic, "Acceso", None)).await;
    let (story, _) = created(
        repository,
        project.draft(IssueType::Story, "Entrar", Some(&epic)),
    )
    .await;
    let found = repository.find(story.id()).await.unwrap().unwrap();
    assert_eq!(found.parent_id(), Some(epic.id()));
}

pub async fn each_project_numbers_its_issues_from_one<R: IssueRepository>(repository: &R) {
    let first = Project::new();
    let second = Project::new();
    let mut numbers = Vec::new();
    for project in [&first, &first, &second, &first] {
        let (issue, event) =
            created(repository, project.draft(IssueType::Task, "Tarea", None)).await;
        let IssueEvent::IssueCreated {
            number: in_event, ..
        } = event;
        assert_eq!(in_event, issue.number());
        numbers.push(issue.number());
    }
    assert_eq!(numbers, [number(1), number(2), number(1), number(3)]);
}

pub async fn a_failed_creation_spends_no_number<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let draft = project.draft(IssueType::Task, "Publicar la aplicación", None);
    created(repository, draft.clone()).await;
    let stored = stored_event_ids().await;
    // The same issue again: its identifier is already stored.
    assert!(repository.create(draft, now()).await.is_err());
    assert_eq!(stored_event_ids().await, stored);
    let (next, _) = created(
        repository,
        project.draft(IssueType::Task, "Escribir la guía", None),
    )
    .await;
    assert_eq!(next.number(), number(2));
}

pub async fn two_creations_at_the_same_time_get_consecutive_numbers<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (one, other) = futures::join!(
        created(repository, project.draft(IssueType::Task, "Una", None)),
        created(repository, project.draft(IssueType::Bug, "Otra", None)),
    );
    let (one, one_event) = one;
    let (other, other_event) = other;
    let mut numbers = [one.number(), other.number()];
    numbers.sort();
    assert_eq!(numbers, [number(1), number(2)]);
    let stored = stored_event_ids().await;
    assert!(stored.contains(&one_event.id()));
    assert!(stored.contains(&other_event.id()));
}

// Retiring statuses (D41)

fn at(text: &str) -> Timestamp {
    Timestamp::parse_rfc3339(text).unwrap()
}

fn reservation() -> ReservationId {
    ReservationId::new(new_id())
}

async fn reserve<R: IssueRepository>(
    repository: &R,
    project: &Project,
    id: ReservationId,
    now: &str,
) -> ReserveOutcome {
    repository
        .reserve_retirement(project.id, project.status.id, id, at(now))
        .await
        .unwrap()
}

pub async fn a_status_with_issues_is_not_reserved<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    created(repository, project.draft(IssueType::Task, "Tarea", None)).await;
    let outcome = reserve(repository, &project, reservation(), "2026-11-20T10:00:00Z").await;
    assert_eq!(outcome, ReserveOutcome::HasIssues);
    let mark = repository
        .find_retirement(project.id, project.status.id)
        .await
        .unwrap();
    assert_eq!(mark, None);
}

pub async fn a_reserved_status_refuses_creations_until_released<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let id = reservation();
    let ReserveOutcome::Reserved(reserved) =
        reserve(repository, &project, id, "2026-11-20T10:00:00Z").await
    else {
        panic!("the status has no issues");
    };
    assert_eq!(reserved.until, at("2026-11-20T10:01:00Z"));
    // Another reservation of the status, while the first holds.
    let busy = reserve(repository, &project, reservation(), "2026-11-20T10:00:30Z").await;
    assert_eq!(busy, ReserveOutcome::Refused(ReservationRefusal::Busy));
    let stored = stored_event_ids().await;
    let draft = project.draft(IssueType::Task, "Tarea", None);
    let outcome = repository
        .create(draft.clone(), at("2026-11-20T10:00:10Z"))
        .await
        .unwrap();
    assert_eq!(outcome, CreateOutcome::StatusRetired);
    assert_eq!(stored_event_ids().await, stored);
    repository
        .release_retirement(
            project.id,
            project.status.id,
            id,
            at("2026-11-20T10:00:20Z"),
        )
        .await
        .unwrap();
    // A read before the release stays refused; a later one creates, and
    // the refused creation spent no number.
    let stale = repository
        .create(draft.clone(), at("2026-11-20T10:00:15Z"))
        .await
        .unwrap();
    assert_eq!(stale, CreateOutcome::StatusRetired);
    let CreateOutcome::Created(created) = repository
        .create(draft, at("2026-11-20T10:00:25Z"))
        .await
        .unwrap()
    else {
        panic!("the reservation was released");
    };
    assert_eq!(created.0.number(), number(1));
    let mark = repository
        .find_retirement(project.id, project.status.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(mark.reservation(), None);
    assert_eq!(mark.stale_before(), Some(at("2026-11-20T10:00:20Z")));
}

pub async fn a_confirmed_retirement_is_permanent<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let id = reservation();
    reserve(repository, &project, id, "2026-11-20T10:00:00Z").await;
    for _ in 0..2 {
        repository
            .confirm_retirement(project.id, project.status.id)
            .await
            .unwrap();
    }
    repository
        .release_retirement(
            project.id,
            project.status.id,
            id,
            at("2026-11-20T10:00:10Z"),
        )
        .await
        .unwrap();
    let outcome = repository
        .create(
            project.draft(IssueType::Task, "Tarea", None),
            at("2026-11-20T11:00:00Z"),
        )
        .await
        .unwrap();
    assert_eq!(outcome, CreateOutcome::StatusRetired);
    let mark = repository
        .find_retirement(project.id, project.status.id)
        .await
        .unwrap()
        .unwrap();
    assert!(mark.is_retired());
    // A status removed without a mark gets one too.
    let other = Project::new();
    repository
        .confirm_retirement(other.id, other.status.id)
        .await
        .unwrap();
    let mark = repository
        .find_retirement(other.id, other.status.id)
        .await
        .unwrap()
        .unwrap();
    assert!(mark.is_retired());
}

pub async fn a_reservation_and_a_creation_at_the_same_time_never_both_win<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let now = "2026-11-20T10:00:00Z";
    let (reserved, created) = futures::join!(
        reserve(repository, &project, reservation(), now),
        repository.create(project.draft(IssueType::Task, "Tarea", None), at(now)),
    );
    let created = matches!(created.unwrap(), CreateOutcome::Created(..));
    match reserved {
        ReserveOutcome::Reserved(_) => assert!(!created, "both won"),
        ReserveOutcome::HasIssues => assert!(created),
        ReserveOutcome::Refused(refusal) => panic!("refused: {refusal:?}"),
    }
}
