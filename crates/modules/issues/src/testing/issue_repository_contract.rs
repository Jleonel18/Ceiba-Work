//! The contract of [`IssueRepository`]: what every adapter of the port must
//! honour. The in-memory adapter runs it in this crate; the SQL adapters
//! will run the same cases in theirs, on SQLite and PostgreSQL (D40).
//!
//! The issue tables refer to projects, organizations, statuses and accounts
//! only by their identifiers, without foreign keys to other modules (D40),
//! so the cases need nothing else stored. `stored_event_ids` reads which
//! events the adapter stored.

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::IssueRepository;
use crate::domain::{
    AccountId, Creation, Issue, IssueDraft, IssueEvent, IssueId, IssueNumber, IssueType, NewIssue,
    OrganizationId, ProjectId, ProjectKey, Status, StatusId,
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
    let (issue, event) = repository.create(draft).await.unwrap();
    assert_eq!(issue, expected);
    assert_eq!(event, expected_event);
    let found = repository.find(issue.id()).await.unwrap();
    assert_eq!(found, Some(issue));
    assert!(stored_event_ids().await.contains(&event.id()));
}

pub async fn the_parent_is_kept<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (epic, _) = repository
        .create(project.draft(IssueType::Epic, "Acceso", None))
        .await
        .unwrap();
    let (story, _) = repository
        .create(project.draft(IssueType::Story, "Entrar", Some(&epic)))
        .await
        .unwrap();
    let found = repository.find(story.id()).await.unwrap().unwrap();
    assert_eq!(found.parent_id(), Some(epic.id()));
}

pub async fn each_project_numbers_its_issues_from_one<R: IssueRepository>(repository: &R) {
    let first = Project::new();
    let second = Project::new();
    let mut numbers = Vec::new();
    for project in [&first, &first, &second, &first] {
        let (issue, event) = repository
            .create(project.draft(IssueType::Task, "Tarea", None))
            .await
            .unwrap();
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
    repository.create(draft.clone()).await.unwrap();
    let stored = stored_event_ids().await;
    // The same issue again: its identifier is already stored.
    assert!(repository.create(draft).await.is_err());
    assert_eq!(stored_event_ids().await, stored);
    let (next, _) = repository
        .create(project.draft(IssueType::Task, "Escribir la guía", None))
        .await
        .unwrap();
    assert_eq!(next.number(), number(2));
}

pub async fn two_creations_at_the_same_time_get_consecutive_numbers<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (one, other) = futures::join!(
        repository.create(project.draft(IssueType::Task, "Una", None)),
        repository.create(project.draft(IssueType::Bug, "Otra", None)),
    );
    let (one, one_event) = one.unwrap();
    let (other, other_event) = other.unwrap();
    let mut numbers = [one.number(), other.number()];
    numbers.sort();
    assert_eq!(numbers, [number(1), number(2)]);
    let stored = stored_event_ids().await;
    assert!(stored.contains(&one_event.id()));
    assert!(stored.contains(&other_event.id()));
}
