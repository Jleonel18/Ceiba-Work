//! The contract of [`IssueRepository`]: what every adapter of the port must
//! honour. The in-memory adapter runs it in this crate; the SQL adapters
//! will run the same cases in theirs, on SQLite and PostgreSQL (D40).
//!
//! The issue tables refer to projects, organizations, statuses and accounts
//! only by their identifiers, without foreign keys to other modules (D40),
//! so the cases need nothing else stored. `stored_event_ids` reads which
//! events the adapter stored.

use ceiba_kernel::{Id, IdGenerator, Timestamp};

use std::sync::Mutex;

use futures::channel::oneshot;

use crate::application::ports::{
    CreateOutcome, IssueRepository, ProjectWriters, RecordedVersion, ReleasedSprint,
    RemovedAttachment, SavedAttachment, SavedComment, SavedDeletion, SavedEdit, SavedTransition,
    SavedUnwatch, SavedWatch, StorageError,
};
use crate::domain::{
    AccountId, Attachment, AttachmentId, AttachmentRemoval, Comment, CommentCreation, CommentId,
    Creation, Issue, IssueDeletion, IssueDraft, IssueEdit, IssueEvent, IssueField, IssueId,
    IssueNumber, IssueTitle, IssueTransition, IssueType, Labels, MAX_ATTACHMENTS, NewAttachment,
    NewComment, NewIssue, OrganizationId, Placement, Priority, ProjectId, ProjectKey, Rank,
    RankViolation, RetireAnswer, RetirementDecision, RetirementMark, SprintId, SprintRelease,
    Status, StatusId, StatusRetirement, VersionId, VersionRelease, Watcher,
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
    match repository.create(draft, &[]).await.unwrap() {
        CreateOutcome::Created(created) => *created,
        CreateOutcome::StatusRetired => panic!("the status of the issue is not retired"),
        CreateOutcome::NotAWriter(_) => panic!("nobody was checked"),
        CreateOutcome::ParentGone => panic!("the parent is seen"),
    }
}

fn later() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-21T10:00:00.123Z").unwrap()
}

fn later_still() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-22T10:00:00.123Z").unwrap()
}

fn latest() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-23T10:00:00.123Z").unwrap()
}

fn latest_plus_one() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-23T10:00:01.123Z").unwrap()
}

fn latest_plus_two() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-23T10:00:02.123Z").unwrap()
}

/// An issue edited with every field of E4-2 set to something.
fn edited(issue: &Issue, labels: &[String]) -> Issue {
    issue
        .edit(
            IssueEdit {
                title: "Publicar la aplicación en producción",
                description: Some("Con los datos de producción"),
                assignee: Some(AccountId::new(new_id())),
                priority: Some(Priority::High),
                points: Some(5),
                parent: None,
                labels,
                start_date: Some("2026-12-01"),
                due_date: Some("2026-12-31"),
                // Stored and read back with the rest of the fields (D55).
                sprint: Some(SprintId::new(new_id())),
                version: Some(VersionId::new(new_id())),
                blockers: None,
            },
            later(),
        )
        .unwrap()
        .issue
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
    let (expected, expected_event) = draft
        .clone()
        .numbered(IssueNumber::FIRST, Rank::between(None, None).unwrap());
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
        } = event
        else {
            panic!("a creation emits IssueCreated")
        };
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
    assert!(repository.create(draft, &[]).await.is_err());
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

pub async fn a_project_lists_its_issues_by_number<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let other = Project::new();
    assert!(repository.list(project.id).await.unwrap().is_empty());
    let (epic, _) = created(repository, project.draft(IssueType::Epic, "Acceso", None)).await;
    created(repository, other.draft(IssueType::Task, "De otro", None)).await;
    let (story, _) = created(
        repository,
        project.draft(IssueType::Story, "Iniciar sesión", Some(&epic)),
    )
    .await;
    let listed = repository.list(project.id).await.unwrap();
    assert_eq!(listed, vec![epic, story]);
}

// Retiring statuses (D42)

fn mark(revision: u32) -> RetirementMark {
    RetirementMark::new(revision)
}

async fn retire<R: IssueRepository>(
    repository: &R,
    project: &Project,
    revision: u32,
) -> RetireAnswer {
    repository
        .retire(project.id, project.status.id, mark(revision))
        .await
        .unwrap()
}

async fn decision<R: IssueRepository>(repository: &R, project: &Project) -> StatusRetirement {
    repository
        .find_retirement(project.id, project.status.id)
        .await
        .unwrap()
        .expect("a decision about the status")
}

pub async fn a_status_with_issues_is_kept_in_the_workflow<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    created(repository, project.draft(IssueType::Task, "Tarea", None)).await;
    assert_eq!(
        retire(repository, &project, 2).await,
        RetireAnswer::HasIssues
    );
    let kept = decision(repository, &project).await;
    assert_eq!(kept.mark(), mark(2));
    assert_eq!(kept.decision(), RetirementDecision::HasIssues);
    // Issues keep going into it.
    let outcome = repository
        .create(project.draft(IssueType::Task, "Otra", None), &[])
        .await
        .unwrap();
    assert!(matches!(outcome, CreateOutcome::Created(..)), "{outcome:?}");
}

pub async fn a_retired_status_refuses_every_creation<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    assert_eq!(retire(repository, &project, 2).await, RetireAnswer::Retired);
    let stored = stored_event_ids().await;
    let draft = project.draft(IssueType::Task, "Tarea", None);
    let refused = draft.id();
    let outcome = repository.create(draft, &[]).await.unwrap();
    assert_eq!(outcome, CreateOutcome::StatusRetired);
    assert_eq!(stored_event_ids().await, stored);
    assert_eq!(repository.find(refused).await.unwrap(), None);
    // The same mark gets the same answer, and «retired» never changes.
    assert_eq!(retire(repository, &project, 2).await, RetireAnswer::Retired);
    assert_eq!(retire(repository, &project, 5).await, RetireAnswer::Retired);
    assert_eq!(decision(repository, &project).await.mark(), mark(2));
    // The refused creation spent no number: another status of the project
    // gets the first one.
    let other = Project {
        status: Status {
            id: StatusId::new(new_id()),
            name: "En curso".to_owned(),
        },
        ..project
    };
    let (issue, _) = created(repository, other.draft(IssueType::Task, "Tarea", None)).await;
    assert_eq!(issue.number(), number(1));
}

pub async fn the_latest_mark_decides<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    created(repository, project.draft(IssueType::Task, "Tarea", None)).await;
    assert_eq!(
        retire(repository, &project, 5).await,
        RetireAnswer::HasIssues
    );
    // A request of an older mark, from a removal undone meanwhile.
    assert_eq!(
        retire(repository, &project, 2).await,
        RetireAnswer::Superseded
    );
    assert_eq!(decision(repository, &project).await.mark(), mark(5));
    // A later removal of the status counts again and replaces the decision.
    assert_eq!(
        retire(repository, &project, 8).await,
        RetireAnswer::HasIssues
    );
    assert_eq!(decision(repository, &project).await.mark(), mark(8));
}

pub async fn a_retirement_and_a_creation_at_the_same_time_never_both_win<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (retired, created) = futures::join!(
        retire(repository, &project, 2),
        repository.create(project.draft(IssueType::Task, "Tarea", None), &[]),
    );
    let created = matches!(created.unwrap(), CreateOutcome::Created(..));
    match retired {
        RetireAnswer::Retired => assert!(!created, "both won"),
        RetireAnswer::HasIssues => assert!(created),
        RetireAnswer::Superseded => panic!("no other mark was decided"),
    }
}

/// An edit is stored with every field, and the issue reads as it was
/// edited (E4-2).
pub async fn an_edited_issue_keeps_every_field<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let labels = vec!["backend".to_owned(), "Urgente".to_owned()];
    let edited = edited(&issue, &labels);
    let saved = repository
        .edit(edited.clone(), issue.revision(), &[], &[])
        .await
        .unwrap();
    assert_eq!(saved, SavedEdit::Saved(Box::new(edited.clone())));
    let read = repository.find(issue.id()).await.unwrap().unwrap();
    assert_eq!(read, edited);
    assert_eq!(read.revision(), issue.revision() + 1);
    assert_eq!(read.priority(), Some(Priority::High));
    assert_eq!(read.points().map(|points| points.get()), Some(5));
    let read_labels: Vec<String> = read
        .labels()
        .iter()
        .map(|label| label.to_string())
        .collect();
    assert_eq!(read_labels, ["backend", "Urgente"]);
    assert_eq!(read.start_date().unwrap().to_string(), "2026-12-01");
    assert_eq!(read.due_date().unwrap().to_string(), "2026-12-31");
}

/// An edit made from another revision stores nothing (E4-2).
pub async fn an_edit_from_another_revision_is_stale<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let labels: Vec<String> = Vec::new();
    let edited = edited(&issue, &labels);
    let stale = repository
        .edit(edited, issue.revision() + 1, &[], &[])
        .await
        .unwrap();
    assert_eq!(stale, SavedEdit::Stale);
    assert_eq!(repository.find(issue.id()).await.unwrap().unwrap(), issue);
}

/// The events of an edit are stored with it, in the same transaction
/// (E4-2).
pub async fn an_edit_stores_its_events_with_the_issue<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let labels: Vec<String> = Vec::new();
    let edited = edited(&issue, &labels);
    let event = IssueEvent::IssueFieldChanged {
        event_id: new_id(),
        organization_id: project.organization,
        project_id: project.id,
        issue_id: issue.id(),
        revision: edited.revision(),
        field: IssueField::Priority,
        old_value: None,
        new_value: Some("high".to_owned()),
        account_id: AccountId::new(new_id()),
        occurred_at: later(),
    };
    let before = stored_event_ids().await.len();
    repository
        .edit(
            edited.clone(),
            issue.revision(),
            std::slice::from_ref(&event),
            &[],
        )
        .await
        .unwrap();
    let after = stored_event_ids().await;
    assert_eq!(after.len(), before + 1);
    assert!(after.contains(&event.id()));
}

/// Projects answering always the same about writing.
struct Answers(bool);

impl ProjectWriters for Answers {
    async fn may_write(
        &self,
        _project: ProjectId,
        _account: AccountId,
    ) -> Result<bool, StorageError> {
        Ok(self.0)
    }
}

/// Records in the copy of the writers what projects would answer.
async fn record<R: IssueRepository>(
    repository: &R,
    project: ProjectId,
    account: AccountId,
    may_write: bool,
) {
    let recorded = repository
        .refresh_writer(project, account, &Answers(may_write))
        .await
        .unwrap();
    assert_eq!(recorded, may_write);
}

/// A creation whose writer the copy knows may not write in the project
/// stores nothing and spends no number (D46); one it does not know of, or
/// knows may write, is stored.
pub async fn a_creation_by_someone_who_may_not_write_is_refused<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (writer, former, unknown) = (
        AccountId::new(new_id()),
        AccountId::new(new_id()),
        AccountId::new(new_id()),
    );
    record(repository, project.id, writer, true).await;
    record(repository, project.id, former, true).await;
    // Repeated, and then the answer changes: the last one counts.
    record(repository, project.id, former, false).await;
    record(repository, project.id, former, false).await;
    assert_eq!(
        repository
            .create(project.draft(IssueType::Task, "Tarea", None), &[former])
            .await
            .unwrap(),
        CreateOutcome::NotAWriter(former)
    );
    assert!(repository.list(project.id).await.unwrap().is_empty());
    for account in [writer, unknown] {
        assert!(matches!(
            repository
                .create(project.draft(IssueType::Task, "Tarea", None), &[account])
                .await
                .unwrap(),
            CreateOutcome::Created(..)
        ));
    }
    // No number was spent by the refused one.
    let numbers: Vec<u32> = repository
        .list(project.id)
        .await
        .unwrap()
        .iter()
        .map(|issue| issue.number().get())
        .collect();
    assert_eq!(numbers, [1, 2]);
}

/// What the copy knows of one project says nothing of another (D46).
pub async fn the_copy_of_the_writers_is_per_project<R: IssueRepository>(repository: &R) {
    let (one, other) = (Project::new(), Project::new());
    let account = AccountId::new(new_id());
    record(repository, one.id, account, false).await;
    assert!(matches!(
        repository
            .create(other.draft(IssueType::Task, "Tarea", None), &[account])
            .await
            .unwrap(),
        CreateOutcome::Created(..)
    ));
}

/// An edit whose actor or assignee the copy knows may not write in the
/// project stores nothing, and answers the first such account (D46).
pub async fn an_edit_by_or_for_someone_who_may_not_write_is_refused<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let labels: Vec<String> = Vec::new();
    let edited = edited(&issue, &labels);
    let (actor, assignee) = (AccountId::new(new_id()), AccountId::new(new_id()));
    record(repository, project.id, assignee, false).await;
    assert_eq!(
        repository
            .edit(edited.clone(), issue.revision(), &[], &[actor, assignee])
            .await
            .unwrap(),
        SavedEdit::NotAWriter(assignee)
    );
    record(repository, project.id, actor, false).await;
    assert_eq!(
        repository
            .edit(edited.clone(), issue.revision(), &[], &[actor, assignee])
            .await
            .unwrap(),
        SavedEdit::NotAWriter(actor)
    );
    assert_eq!(repository.find(issue.id()).await.unwrap().unwrap(), issue);
    // Back in the project: the edit is stored.
    record(repository, project.id, actor, true).await;
    record(repository, project.id, assignee, true).await;
    assert_eq!(
        repository
            .edit(edited.clone(), issue.revision(), &[], &[actor, assignee])
            .await
            .unwrap(),
        SavedEdit::Saved(Box::new(edited))
    );
}

/// Hands control to the other futures once.
async fn yield_once() {
    let mut yielded = false;
    std::future::poll_fn(|context| {
        if yielded {
            std::task::Poll::Ready(())
        } else {
            yielded = true;
            context.waker().wake_by_ref();
            std::task::Poll::Pending
        }
    })
    .await;
}

/// The first question of [`two_refreshes_of_a_project_never_overlap`]: it
/// says it started, waits to be released, and answers yes.
struct SlowYes<'a> {
    order: &'a Mutex<Vec<&'static str>>,
    started: Mutex<Option<oneshot::Sender<()>>>,
    release: Mutex<Option<oneshot::Receiver<()>>>,
}

impl ProjectWriters for SlowYes<'_> {
    async fn may_write(
        &self,
        _project: ProjectId,
        _account: AccountId,
    ) -> Result<bool, StorageError> {
        self.order.lock().unwrap().push("first asks");
        let started = self.started.lock().unwrap().take();
        if let Some(started) = started {
            let _ = started.send(());
        }
        let release = self.release.lock().unwrap().take();
        if let Some(release) = release {
            let _ = release.await;
        }
        self.order.lock().unwrap().push("first answers");
        Ok(true)
    }
}

/// The second question: it answers no at once.
struct QuickNo<'a> {
    order: &'a Mutex<Vec<&'static str>>,
}

impl ProjectWriters for QuickNo<'_> {
    async fn may_write(
        &self,
        _project: ProjectId,
        _account: AccountId,
    ) -> Result<bool, StorageError> {
        self.order.lock().unwrap().push("second asks");
        Ok(false)
    }
}

/// Two refreshes of the copy of the writers of a project never overlap:
/// the second asks only after the first recorded its answer, so the answer
/// recorded last is the one asked last (D46).
pub async fn two_refreshes_of_a_project_never_overlap<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let account = AccountId::new(new_id());
    let order = Mutex::new(Vec::new());
    let (started_tx, started_rx) = oneshot::channel::<()>();
    let (release_tx, release_rx) = oneshot::channel::<()>();
    let slow = SlowYes {
        order: &order,
        started: Mutex::new(Some(started_tx)),
        release: Mutex::new(Some(release_rx)),
    };
    let quick = QuickNo { order: &order };
    let first = async {
        let first = repository.refresh_writer(project.id, account, &slow).await;
        // If the first failed before asking, the second stops waiting for
        // it: dropping the sender ends `started_rx`, and the test fails
        // on the error instead of hanging.
        drop(slow.started.lock().unwrap().take());
        first
    };
    let second = async {
        if started_rx.await.is_err() {
            return Err(StorageError {
                message: "the first refresh ended before asking".to_owned(),
            });
        }
        let second = repository.refresh_writer(project.id, account, &quick);
        let release = async {
            // Leave the second every chance to ask before the first ends.
            for _ in 0..50 {
                yield_once().await;
            }
            release_tx.send(()).unwrap();
        };
        futures::join!(second, release).0
    };
    let (first, second) = futures::join!(first, second);
    assert!(first.unwrap());
    assert!(!second.unwrap());
    assert_eq!(
        *order.lock().unwrap(),
        ["first asks", "first answers", "second asks"]
    );
    // The answer recorded last, the one asked last, is what the copy says.
    assert_eq!(
        repository
            .create(project.draft(IssueType::Task, "Tarea", None), &[account])
            .await
            .unwrap(),
        CreateOutcome::NotAWriter(account)
    );
}

// Moving an issue (E4-3, D47)

fn doing() -> Status {
    Status {
        id: StatusId::new(new_id()),
        name: "En curso".to_owned(),
    }
}

/// The move of the issue, as it was read, from the status of the project to
/// `to`.
fn transition(project: &Project, issue: &Issue, to: &Status) -> IssueTransition {
    transition_with_placement(issue, &project.status, to, Placement::Keep)
}

fn transition_with_placement(
    issue: &Issue,
    from: &Status,
    to: &Status,
    placement: Placement,
) -> IssueTransition {
    issue
        .transition(
            from,
            to,
            placement,
            Creation {
                event_id: new_id(),
                actor: AccountId::new(new_id()),
                now: later(),
            },
            new_id(),
        )
        .expect("the transition changes status or placement")
}

fn restored_issue(project: &Project, status: &Status, issue_number: u32, rank: Rank) -> Issue {
    Issue::restore(
        IssueId::new(new_id()),
        project.id,
        project.organization,
        number(issue_number),
        IssueType::Task,
        IssueTitle::new("Stored task").unwrap(),
        None,
        status.id,
        None,
        None,
        None,
        None,
        Labels::default(),
        None,
        None,
        None,
        AccountId::new(new_id()),
        now(),
        now(),
        1,
        rank,
    )
}

/// A move is stored with its event, keeps an edit made after the issue was
/// read, and raises the stored revision once (D47).
pub async fn a_move_is_stored_with_its_event<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let to = doing();
    let planned = transition(&project, &issue, &to);
    // Edited after the move was planned: the move keeps the edit.
    let labels = vec!["backend".to_owned()];
    let edited = edited(&issue, &labels);
    repository
        .edit(edited.clone(), issue.revision(), &[], &[])
        .await
        .unwrap();
    let before = stored_event_ids().await.len();
    let SavedTransition::Moved(moved) = repository.transition(planned, &[]).await.unwrap() else {
        panic!("the issue is still in the status the move leaves");
    };
    let (moved, events) = *moved;
    assert_eq!(events.len(), 1);
    assert_eq!(moved.status_id(), to.id);
    assert_eq!(moved.revision(), edited.revision() + 1);
    assert_eq!(moved.updated_at(), later());
    assert_eq!(moved.title(), edited.title());
    assert_eq!(moved.labels(), edited.labels());
    assert_eq!(
        repository.find(issue.id()).await.unwrap(),
        Some(moved.clone())
    );
    let IssueEvent::IssueTransitioned {
        revision,
        to_status_id,
        ..
    } = &events[0]
    else {
        panic!("a move emits IssueTransitioned");
    };
    assert_eq!(*revision, moved.revision());
    assert_eq!(*to_status_id, to.id);
    let after = stored_event_ids().await;
    assert_eq!(after.len(), before + 1);
    assert!(after.contains(&events[0].id()));
    // It counts in its new status, not in the old one.
    let listed = repository.list(project.id).await.unwrap();
    assert_eq!(listed, [moved]);
}

/// A move from a status the issue already left stores nothing (D47).
pub async fn a_move_from_a_status_the_issue_left_is_stale<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let to = doing();
    let first = transition(&project, &issue, &to);
    let second = transition(&project, &issue, &doing());
    assert!(matches!(
        repository.transition(first, &[]).await.unwrap(),
        SavedTransition::Moved(..)
    ));
    let moved = repository.find(issue.id()).await.unwrap();
    let stored = stored_event_ids().await;
    assert_eq!(
        repository.transition(second, &[]).await.unwrap(),
        SavedTransition::Stale
    );
    assert_eq!(repository.find(issue.id()).await.unwrap(), moved);
    assert_eq!(stored_event_ids().await, stored);
}

/// A move to a status this module retired stores nothing (D42, D47).
pub async fn a_move_to_a_retired_status_is_refused<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let to = doing();
    assert_eq!(
        repository.retire(project.id, to.id, mark(2)).await.unwrap(),
        RetireAnswer::Retired
    );
    assert_eq!(
        repository
            .transition(transition(&project, &issue, &to), &[])
            .await
            .unwrap(),
        SavedTransition::StatusRetired
    );
    assert_eq!(repository.find(issue.id()).await.unwrap(), Some(issue));
}

/// A move to a status and the retirement of that status at the same time:
/// never both win (D47).
pub async fn a_move_and_a_retirement_at_the_same_time_never_both_win<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let to = doing();
    let (retired, moved) = futures::join!(
        repository.retire(project.id, to.id, mark(2)),
        repository.transition(transition(&project, &issue, &to), &[]),
    );
    let moved = matches!(moved.unwrap(), SavedTransition::Moved(..));
    match retired.unwrap() {
        RetireAnswer::Retired => assert!(!moved, "both won"),
        RetireAnswer::HasIssues => assert!(moved),
        RetireAnswer::Superseded => panic!("no other mark was decided"),
    }
}

/// A move by someone the copy knows may not write in the project stores
/// nothing (D46, D47).
pub async fn a_move_by_someone_who_may_not_write_is_refused<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let actor = AccountId::new(new_id());
    record(repository, project.id, actor, false).await;
    let to = doing();
    assert_eq!(
        repository
            .transition(transition(&project, &issue, &to), &[actor])
            .await
            .unwrap(),
        SavedTransition::NotAWriter(actor)
    );
    assert_eq!(
        repository.find(issue.id()).await.unwrap(),
        Some(issue.clone())
    );
    record(repository, project.id, actor, true).await;
    assert!(matches!(
        repository
            .transition(transition(&project, &issue, &to), &[actor])
            .await
            .unwrap(),
        SavedTransition::Moved(..)
    ));
}

// Ordering an issue (E5-4, D54)

pub async fn a_move_after_a_neighbour_sets_an_intermediate_rank<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let destination = doing();
    assert!(matches!(
        repository
            .transition(transition(&project, &neighbour, &destination), &[])
            .await
            .unwrap(),
        SavedTransition::Moved(..)
    ));
    let before = stored_event_ids().await.len();
    let planned = transition_with_placement(
        &moving,
        &project.status,
        &destination,
        Placement::After(neighbour.id()),
    );
    let SavedTransition::Moved(saved) = repository.transition(planned, &[]).await.unwrap() else {
        panic!("a valid neighbour accepts the move");
    };
    let (moved, events) = *saved;
    assert_eq!(moved.status_id(), destination.id);
    assert!(moved.rank() > neighbour.rank());
    assert_eq!(moved.revision(), moving.revision() + 1);
    assert_eq!(events.len(), 2);
    assert!(matches!(&events[0], IssueEvent::IssueTransitioned { .. }));
    assert!(matches!(&events[1], IssueEvent::IssueRanked { .. }));
    assert_ne!(events[0].id(), events[1].id());
    let after = stored_event_ids().await;
    assert_eq!(after.len(), before + 2);
    assert!(after.contains(&events[0].id()));
    assert!(after.contains(&events[1].id()));
}

/// The neighbour is looked for in the status the mover sees it in, which may
/// not be the one the issue goes to (D98); one that is not there any more
/// stores nothing.
pub async fn a_move_next_to_a_neighbour_seen_in_another_status<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let seen = doing();
    assert!(matches!(
        repository
            .transition(transition(&project, &neighbour, &seen), &[])
            .await
            .unwrap(),
        SavedTransition::Moved(..)
    ));
    let before = stored_event_ids().await.len();
    let after_neighbour = || {
        transition_with_placement(
            &moving,
            &project.status,
            &project.status,
            Placement::After(neighbour.id()),
        )
    };
    // Looked for in the destination, where it is not.
    assert_eq!(
        repository.transition(after_neighbour(), &[]).await.unwrap(),
        SavedTransition::Stale
    );
    assert_eq!(stored_event_ids().await.len(), before);
    let planned = after_neighbour().with_neighbour_in(seen.id);
    let SavedTransition::Moved(saved) = repository.transition(planned, &[]).await.unwrap() else {
        panic!("a neighbour in the status it is seen in accepts the move");
    };
    let (moved, events) = *saved;
    assert_eq!(moved.status_id(), project.status.id);
    assert!(moved.rank() > neighbour.rank());
    assert_eq!(moved.revision(), moving.revision());
    assert!(matches!(
        events.as_slice(),
        [IssueEvent::IssueRanked { .. }]
    ));
    assert_eq!(stored_event_ids().await.len(), before + 1);
}

pub async fn a_move_before_a_neighbour_sets_an_intermediate_rank<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let destination = doing();
    assert!(matches!(
        repository
            .transition(transition(&project, &neighbour, &destination), &[])
            .await
            .unwrap(),
        SavedTransition::Moved(..)
    ));
    let planned = transition_with_placement(
        &moving,
        &project.status,
        &destination,
        Placement::Before(neighbour.id()),
    );
    let SavedTransition::Moved(saved) = repository.transition(planned, &[]).await.unwrap() else {
        panic!("a valid neighbour accepts the move");
    };
    let (moved, events) = *saved;
    assert!(moved.rank() < neighbour.rank());
    assert_eq!(events.len(), 2);
    assert!(matches!(&events[1], IssueEvent::IssueRanked { .. }));
}

pub async fn reordering_alone_does_not_raise_revision<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let planned = transition_with_placement(
        &moving,
        &project.status,
        &project.status,
        Placement::After(neighbour.id()),
    );
    let SavedTransition::Moved(saved) = repository.transition(planned, &[]).await.unwrap() else {
        panic!("the issue is still in the same column");
    };
    let (ranked, events) = *saved;
    assert!(ranked.rank() > neighbour.rank());
    assert_eq!(ranked.revision(), moving.revision());
    assert_eq!(ranked.updated_at(), moving.updated_at());
    assert_eq!(events.len(), 1);
    assert!(matches!(&events[0], IssueEvent::IssueRanked { .. }));
}

pub async fn an_invalid_neighbour_is_stale_without_changes_or_events<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let destination = doing();
    let before = stored_event_ids().await;
    let planned = transition_with_placement(
        &moving,
        &project.status,
        &destination,
        Placement::After(neighbour.id()),
    );
    assert_eq!(
        repository.transition(planned, &[]).await.unwrap(),
        SavedTransition::Stale
    );
    assert_eq!(repository.find(moving.id()).await.unwrap(), Some(moving));
    assert_eq!(stored_event_ids().await, before);
}

pub async fn a_new_issue_is_appended_after_deleted_issues<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (first, _) = created(
        repository,
        project.draft(IssueType::Task, "First task", None),
    )
    .await;
    let (last, _) = created(
        repository,
        project.draft(IssueType::Task, "Last task", None),
    )
    .await;
    assert!(matches!(
        repository.delete(deletion(&last), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    let (appended, _) = created(
        repository,
        project.draft(IssueType::Task, "Appended task", None),
    )
    .await;
    assert!(appended.rank() > last.rank());
    assert!(last.rank() > first.rank());
}

/// Creating always ranks the new issue after the highest one, so the ranks
/// of a busy project must not run out: well past the few hundred issues
/// that halving towards the open end allowed (D54).
pub async fn many_new_issues_keep_getting_a_rank<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let mut last: Option<Issue> = None;
    for count in 0..500 {
        let (issue, _) = created(
            repository,
            project.draft(IssueType::Task, "Another task", None),
        )
        .await;
        if let Some(last) = &last {
            assert!(
                issue.rank() > last.rank(),
                "issue {count}: {:?}",
                issue.rank()
            );
        }
        assert!(issue.rank().as_str().len() <= 11, "{:?}", issue.rank());
        last = Some(issue);
    }
}

/// The rank next to the neighbour counts deleted issues: their ranks are
/// still in the unique index, so a placement must not take one (D54).
pub async fn a_move_after_a_neighbour_leaves_the_rank_of_a_deleted_issue<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let (deleted, _) = created(
        repository,
        project.draft(IssueType::Task, "Deleted task", None),
    )
    .await;
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    assert!(matches!(
        repository.delete(deletion(&deleted), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    let planned = transition_with_placement(
        &moving,
        &project.status,
        &project.status,
        Placement::After(neighbour.id()),
    );
    let SavedTransition::Moved(saved) = repository.transition(planned, &[]).await.unwrap() else {
        panic!("a valid neighbour accepts the move");
    };
    let (ranked, _) = *saved;
    assert!(ranked.rank() > neighbour.rank(), "{:?}", ranked.rank());
    assert!(ranked.rank() < deleted.rank(), "{:?}", ranked.rank());
}

/// Reordering inside a status checks nothing about its retirement: nothing
/// new goes into it (D54). The status is retired while empty and the issues
/// are stored in it afterwards, so a check of the decision would refuse.
pub async fn a_reordering_inside_a_retired_status_is_not_refused<R: IssueRepository>(
    repository: &R,
    seed_issue: impl Fn(Issue),
) {
    let project = Project::new();
    let column = doing();
    assert_eq!(
        repository
            .retire(project.id, column.id, mark(2))
            .await
            .unwrap(),
        RetireAnswer::Retired
    );
    let neighbour = restored_issue(&project, &column, 1, Rank::parse("i").unwrap());
    let moving = restored_issue(&project, &column, 2, Rank::parse("r").unwrap());
    seed_issue(neighbour.clone());
    seed_issue(moving.clone());
    let planned =
        transition_with_placement(&moving, &column, &column, Placement::Before(neighbour.id()));
    let SavedTransition::Moved(saved) = repository.transition(planned, &[]).await.unwrap() else {
        panic!("reordering inside a retired status is not refused");
    };
    let (ranked, events) = *saved;
    assert!(ranked.rank() < neighbour.rank(), "{:?}", ranked.rank());
    assert_eq!(ranked.status_id(), column.id);
    assert_eq!(events.len(), 1);
    assert!(matches!(&events[0], IssueEvent::IssueRanked { .. }));
}

pub async fn an_exhausted_rank_is_refused_without_changes<R: IssueRepository>(
    repository: &R,
    seed_issue: impl Fn(Issue),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let lower = Rank::parse(&"a".repeat(Rank::MAX_LEN)).unwrap();
    let upper = Rank::parse(&format!("{}b", "a".repeat(Rank::MAX_LEN - 1))).unwrap();
    assert_eq!(
        Rank::between(Some(&lower), Some(&upper)),
        Err(RankViolation::Exhausted)
    );
    let destination = doing();
    let neighbour = restored_issue(&project, &destination, 100, lower);
    let adjacent = restored_issue(&project, &destination, 101, upper);
    seed_issue(neighbour.clone());
    seed_issue(adjacent);
    let before = stored_event_ids().await;
    let planned = transition_with_placement(
        &moving,
        &project.status,
        &destination,
        Placement::After(neighbour.id()),
    );
    assert_eq!(
        repository.transition(planned, &[]).await.unwrap(),
        SavedTransition::RankExhausted
    );
    assert_eq!(repository.find(moving.id()).await.unwrap(), Some(moving));
    assert_eq!(stored_event_ids().await, before);
}

// Deleting an issue (E4-8, D48)

/// The deletion of the issue, as it was read.
fn deletion(issue: &Issue) -> IssueDeletion {
    issue.delete(Creation {
        event_id: new_id(),
        actor: AccountId::new(new_id()),
        now: later(),
    })
}

/// A deleted issue is stored with its event, is no longer read, listed nor
/// counted, and its number is never given again (D48).
pub async fn a_deleted_issue_is_no_longer_seen<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Tarea", None)).await;
    let planned = deletion(&issue);
    let event_id = planned.event().id();
    assert_eq!(
        repository.delete(planned.clone(), &[]).await.unwrap(),
        SavedDeletion::Deleted(vec![planned.event().clone()])
    );
    assert!(stored_event_ids().await.contains(&event_id));
    assert_eq!(repository.find(issue.id()).await.unwrap(), None);
    assert!(repository.list(project.id).await.unwrap().is_empty());
    // Deleting it again changes nothing.
    assert_eq!(
        repository.delete(deletion(&issue), &[]).await.unwrap(),
        SavedDeletion::Gone
    );
    // It does not count for retiring its status.
    assert_eq!(retire(repository, &project, 2).await, RetireAnswer::Retired);
    // Its number is not given again: another status gets the next one.
    let other = Project {
        status: doing(),
        ..project
    };
    let (next, _) = created(repository, other.draft(IssueType::Task, "Otra", None)).await;
    assert_eq!(next.number(), number(2));
}

/// An edit or a move of a deleted issue stores nothing (D48).
pub async fn a_deleted_issue_is_neither_edited_nor_moved<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Publicar la aplicación", None),
    )
    .await;
    let labels: Vec<String> = Vec::new();
    let edited = edited(&issue, &labels);
    let moved = transition(&project, &issue, &doing());
    assert!(matches!(
        repository.delete(deletion(&issue), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    assert_eq!(
        repository
            .edit(edited, issue.revision(), &[], &[])
            .await
            .unwrap(),
        SavedEdit::Stale
    );
    assert_eq!(
        repository.transition(moved, &[]).await.unwrap(),
        SavedTransition::Stale
    );
}

/// An issue with a child that is seen is not deleted; once the child is
/// deleted, it is (D48). A deleted issue is no parent for a new one.
pub async fn an_issue_with_children_is_not_deleted<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (epic, _) = created(repository, project.draft(IssueType::Epic, "Acceso", None)).await;
    let (story, _) = created(
        repository,
        project.draft(IssueType::Story, "Iniciar sesión", Some(&epic)),
    )
    .await;
    assert_eq!(
        repository.delete(deletion(&epic), &[]).await.unwrap(),
        SavedDeletion::HasChildren
    );
    assert!(repository.find(epic.id()).await.unwrap().is_some());
    assert!(matches!(
        repository.delete(deletion(&story), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    assert!(matches!(
        repository.delete(deletion(&epic), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    // The epic is gone: no new story goes under it, and no number is spent.
    assert_eq!(
        repository
            .create(project.draft(IssueType::Story, "Otra", Some(&epic)), &[])
            .await
            .unwrap(),
        CreateOutcome::ParentGone
    );
    let (next, _) = created(repository, project.draft(IssueType::Task, "Tarea", None)).await;
    assert_eq!(next.number(), number(3));
}

/// The subtasks planned are deleted with their issue, each with its event
/// (E2-6, D86); with one that was not planned, nothing is deleted, and one
/// planned that is no longer its subtask stays.
pub async fn subtasks_are_deleted_with_their_issue<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let plan = |issue: &Issue, subtasks: &[Issue]| {
        issue.delete_with_subtasks(
            subtasks,
            Creation {
                event_id: new_id(),
                actor: AccountId::new(new_id()),
                now: later(),
            },
            new_id,
        )
    };
    let (task, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let (one, _) = created(
        repository,
        project.draft(IssueType::Subtask, "Firmar", Some(&task)),
    )
    .await;
    let early = plan(&task, std::slice::from_ref(&one));
    let (two, _) = created(
        repository,
        project.draft(IssueType::Subtask, "Subir", Some(&task)),
    )
    .await;
    let before = stored_event_ids().await;
    assert_eq!(
        repository.delete(early, &[]).await.unwrap(),
        SavedDeletion::HasChildren
    );
    let seen = repository.list(project.id).await.unwrap();
    assert_eq!(seen, vec![task.clone(), one.clone(), two.clone()]);
    assert_eq!(stored_event_ids().await, before);

    // One of the two planned is deleted on its own meanwhile.
    let planned = plan(&task, &[one.clone(), two.clone()]);
    assert_eq!(planned.subtasks().len(), 2);
    repository.delete(deletion(&one), &[]).await.unwrap();
    let before = stored_event_ids().await;
    let expected = vec![planned.event().clone(), planned.subtasks()[1].1.clone()];
    assert_eq!(
        repository.delete(planned, &[]).await.unwrap(),
        SavedDeletion::Deleted(expected.clone())
    );
    assert_eq!(repository.list(project.id).await.unwrap(), vec![]);
    let stored = stored_event_ids().await;
    assert_eq!(stored.len(), before.len() + 2);
    assert!(expected.iter().all(|event| stored.contains(&event.id())));
}

/// An edit that gives an issue a parent deleted meanwhile stores nothing
/// (D48).
pub async fn an_edit_under_a_deleted_parent_is_refused<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (epic, _) = created(repository, project.draft(IssueType::Epic, "Acceso", None)).await;
    let (task, _) = created(repository, project.draft(IssueType::Task, "Tarea", None)).await;
    let labels: Vec<String> = Vec::new();
    let under_epic = task
        .edit(
            IssueEdit {
                title: "Tarea",
                description: None,
                assignee: None,
                priority: None,
                points: None,
                parent: Some(&epic),
                labels: &labels,
                start_date: None,
                due_date: None,
                sprint: None,
                version: None,
                blockers: None,
            },
            later(),
        )
        .unwrap()
        .issue;
    assert!(matches!(
        repository.delete(deletion(&epic), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    assert_eq!(
        repository
            .edit(under_epic, task.revision(), &[], &[])
            .await
            .unwrap(),
        SavedEdit::ParentGone
    );
    assert_eq!(repository.find(task.id()).await.unwrap(), Some(task));
}

/// Deleting an issue and creating a child of it at the same time: never
/// both win (D48).
pub async fn a_deletion_and_a_new_child_at_the_same_time_never_both_win<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (epic, _) = created(repository, project.draft(IssueType::Epic, "Acceso", None)).await;
    let (deleted, created) = futures::join!(
        repository.delete(deletion(&epic), &[]),
        repository.create(
            project.draft(IssueType::Story, "Iniciar sesión", Some(&epic)),
            &[]
        ),
    );
    let deleted = matches!(deleted.unwrap(), SavedDeletion::Deleted(..));
    let created = matches!(created.unwrap(), CreateOutcome::Created(..));
    assert!(deleted != created, "deleted: {deleted}, created: {created}");
}

/// A deletion by someone the copy knows may not write in the project
/// changes nothing (D46, D48).
pub async fn a_deletion_by_someone_who_may_not_write_is_refused<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Tarea", None)).await;
    let actor = AccountId::new(new_id());
    record(repository, project.id, actor, false).await;
    assert_eq!(
        repository.delete(deletion(&issue), &[actor]).await.unwrap(),
        SavedDeletion::NotAWriter(actor)
    );
    assert!(repository.find(issue.id()).await.unwrap().is_some());
}

// The issues that block another (E4-9, D78).

/// The issue blocked by those, and nothing else changed.
fn blocked_by(issue: &Issue, blockers: &[&Issue]) -> Issue {
    let blockers: Vec<Issue> = blockers.iter().map(|issue| (*issue).clone()).collect();
    let labels: Vec<String> = Vec::new();
    issue
        .edit(
            IssueEdit {
                title: issue.title().as_str(),
                description: None,
                assignee: None,
                priority: None,
                points: None,
                parent: None,
                labels: &labels,
                start_date: None,
                due_date: None,
                sprint: None,
                version: None,
                blockers: Some(&blockers),
            },
            later(),
        )
        .unwrap()
        .issue
}

async fn save<R: IssueRepository>(repository: &R, issue: &Issue) -> SavedEdit {
    repository
        .edit(issue.clone(), issue.revision() - 1, &[], &[])
        .await
        .unwrap()
}

/// What blocks an issue is read back by every read, replaced by an edit and
/// kept by a move; a deleted issue blocks no other.
pub async fn the_blockers_of_an_issue_are_stored_with_it<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (one, _) = created(repository, project.draft(IssueType::Task, "Una", None)).await;
    let (two, _) = created(repository, project.draft(IssueType::Epic, "Dos", None)).await;
    let (last, _) = created(repository, project.draft(IssueType::Task, "Última", None)).await;

    let blocked = blocked_by(&last, &[&two, &one]);
    assert_eq!(blocked.blockers().len(), 2);
    assert_eq!(
        save(repository, &blocked).await,
        SavedEdit::Saved(Box::new(blocked.clone()))
    );
    assert_eq!(
        repository.find(last.id()).await.unwrap(),
        Some(blocked.clone())
    );
    assert_eq!(
        repository.list(project.id).await.unwrap(),
        vec![one.clone(), two.clone(), blocked.clone()]
    );

    let SavedTransition::Moved(moved) = repository
        .transition(transition(&project, &blocked, &doing()), &[])
        .await
        .unwrap()
    else {
        panic!("the issue was not moved");
    };
    assert_eq!(moved.0.blockers(), blocked.blockers());

    let left = blocked_by(&moved.0, &[&one]);
    assert!(matches!(
        save(repository, &left).await,
        SavedEdit::Saved(..)
    ));
    assert_eq!(
        repository.find(last.id()).await.unwrap(),
        Some(left.clone())
    );

    assert!(matches!(
        repository.delete(deletion(&one), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    let found = repository.find(last.id()).await.unwrap().unwrap();
    assert_eq!(found.blockers(), []);
    // Losing a blocker is not an edit of the issue.
    assert_eq!(found.revision(), left.revision());
}

/// An issue deleted meanwhile blocks no other: nothing is stored.
pub async fn an_edit_blocked_by_a_deleted_issue_is_refused<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (one, _) = created(repository, project.draft(IssueType::Task, "Una", None)).await;
    let (other, _) = created(repository, project.draft(IssueType::Task, "Otra", None)).await;
    assert!(matches!(
        repository.delete(deletion(&one), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    assert_eq!(
        save(repository, &blocked_by(&other, &[&one])).await,
        SavedEdit::BlockerGone
    );
    assert_eq!(repository.find(other.id()).await.unwrap(), Some(other));
}

/// Issues never wait for each other, not even when both edits come at the
/// same time.
pub async fn blockers_never_wait_in_circle<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (one, _) = created(repository, project.draft(IssueType::Task, "Una", None)).await;
    let (two, _) = created(repository, project.draft(IssueType::Task, "Dos", None)).await;
    let (three, _) = created(repository, project.draft(IssueType::Task, "Tres", None)).await;
    let (two_waits, one_waits) = (blocked_by(&two, &[&one]), blocked_by(&one, &[&two]));
    let (first, second) =
        futures::join!(save(repository, &two_waits), save(repository, &one_waits));
    let answers = [first, second];
    assert_eq!(
        answers
            .iter()
            .filter(|answer| matches!(answer, SavedEdit::Saved(..)))
            .count(),
        1,
        "{answers:?}"
    );
    assert!(answers.contains(&SavedEdit::BlockedInCircle), "{answers:?}");

    // Nor through a third one, whichever of both was stored.
    let (blocker, blocked) = if matches!(answers[0], SavedEdit::Saved(..)) {
        (&one, &two)
    } else {
        (&two, &one)
    };
    assert!(matches!(
        save(repository, &blocked_by(&three, &[blocked])).await,
        SavedEdit::Saved(..)
    ));
    assert_eq!(
        save(repository, &blocked_by(blocker, &[&three])).await,
        SavedEdit::BlockedInCircle
    );
    assert_eq!(
        repository.find(blocker.id()).await.unwrap().as_ref(),
        Some(blocker)
    );
}

// Comments (E4-4, D49).

/// The comment as the domain writes it, with a new identifier and the
/// moment given.
fn comment_on(
    project: &Project,
    issue: &Issue,
    author: AccountId,
    body: &str,
    moment: Timestamp,
) -> (Comment, IssueEvent) {
    comment_with_id(
        project,
        issue,
        CommentId::new(new_id()),
        author,
        body,
        moment,
    )
}

/// The comment as the domain writes it, with the identifier and the moment
/// given.
fn comment_with_id(
    project: &Project,
    issue: &Issue,
    id: CommentId,
    author: AccountId,
    body: &str,
    moment: Timestamp,
) -> (Comment, IssueEvent) {
    Comment::write(
        NewComment {
            id,
            issue_id: issue.id(),
            organization_id: project.organization,
            project_id: project.id,
            author,
            body,
        },
        CommentCreation {
            event_id: new_id(),
            now: moment,
        },
    )
    .unwrap()
}

/// A comment is stored with its event, listed from the oldest to the
/// newest, and leaves the issue as it was (D49).
pub async fn a_comment_is_stored_and_listed_from_the_oldest<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let author = AccountId::new(new_id());
    let (first, first_event) = comment_on(&project, &issue, author, "Primero", now());
    let (second, second_event) = comment_on(&project, &issue, author, "Segundo", later());
    // Two more at the same moment, after those: the identifier breaks the
    // tie, and the one with the larger identifier is stored first, so the
    // order stored is not the order listed.
    let mut tied = [CommentId::new(new_id()), CommentId::new(new_id())];
    tied.sort();
    let (third, third_event) =
        comment_with_id(&project, &issue, tied[0], author, "Tercero", later_still());
    let (fourth, fourth_event) =
        comment_with_id(&project, &issue, tied[1], author, "Cuarto", later_still());
    for (comment, event) in [
        (&second, &second_event),
        (&first, &first_event),
        (&fourth, &fourth_event),
        (&third, &third_event),
    ] {
        let saved = repository
            .add_comment(comment.clone(), event.clone(), &[author])
            .await
            .unwrap();
        assert_eq!(
            saved,
            SavedComment::Saved(Box::new((comment.clone(), event.clone())))
        );
    }
    let listed = repository
        .list_comments(issue.id())
        .await
        .unwrap()
        .expect("the issue is seen");
    assert_eq!(listed, [first.clone(), second.clone(), third, fourth]);
    let events = stored_event_ids().await;
    assert!(events.contains(&first_event.id()));
    assert!(events.contains(&second_event.id()));
    // Commenting does not touch the issue (D49).
    assert_eq!(repository.find(issue.id()).await.unwrap(), Some(issue));
}

/// A comment on an issue deleted before is refused, and its comments are
/// not listed (D49, D48).
pub async fn a_comment_on_a_deleted_issue_is_refused<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let author = AccountId::new(new_id());
    repository.delete(deletion(&issue), &[]).await.unwrap();
    let (comment, event) = comment_on(&project, &issue, author, "Tarde", later());
    assert_eq!(
        repository
            .add_comment(comment, event, &[author])
            .await
            .unwrap(),
        SavedComment::IssueGone
    );
    assert_eq!(repository.list_comments(issue.id()).await.unwrap(), None);
}

/// A comment by someone the copy knows may not write is refused (D46,
/// D49).
pub async fn a_comment_by_someone_who_may_not_write_is_refused<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let author = AccountId::new(new_id());
    record(repository, project.id, author, false).await;
    let (comment, event) = comment_on(&project, &issue, author, "Listo", now());
    assert_eq!(
        repository
            .add_comment(comment, event, &[author])
            .await
            .unwrap(),
        SavedComment::NotAWriter(author)
    );
    assert!(
        repository
            .list_comments(issue.id())
            .await
            .unwrap()
            .expect("the issue is seen")
            .is_empty()
    );
}

/// A comment and a deletion of the issue at the same time: the deletion
/// always applies, and once the issue is gone its comments are not read
/// (D48, D49).
pub async fn a_comment_and_a_deletion_at_the_same_time_never_show_a_comment<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let author = AccountId::new(new_id());
    let (comment, event) = comment_on(&project, &issue, author, "Listo", now());
    let writers = [author];
    let (written, deleted) = futures::join!(
        repository.add_comment(comment, event, &writers),
        repository.delete(deletion(&issue), &[]),
    );
    assert!(
        matches!(deleted.unwrap(), SavedDeletion::Deleted(..)),
        "the deletion of the issue always applies"
    );
    // Whichever went first, the comment is never read again: the issue is
    // not seen.
    match written.unwrap() {
        SavedComment::Saved(_) | SavedComment::IssueGone => {
            assert_eq!(repository.list_comments(issue.id()).await.unwrap(), None);
        }
        SavedComment::NotAWriter(_) => panic!("nobody was in the copy as refused"),
    }
}

// Attachments (E4-6, D82).

fn file_on(
    project: &Project,
    issue: &Issue,
    uploader: AccountId,
    file_name: &str,
    content: &[u8],
    when: Timestamp,
) -> (Attachment, IssueEvent) {
    Attachment::attach(
        NewAttachment {
            id: AttachmentId::new(new_id()),
            issue_id: issue.id(),
            organization_id: project.organization,
            project_id: project.id,
            uploader,
            file_name,
            content,
        },
        new_id(),
        when,
    )
    .unwrap()
}

fn removal(project: &Project, actor: AccountId) -> AttachmentRemoval {
    AttachmentRemoval {
        event_id: new_id(),
        organization_id: project.organization,
        project_id: project.id,
        actor,
        now: later(),
    }
}

/// A file keeps every byte of its content and is listed without it, from
/// the oldest to the newest; removing it forgets both, and the history has
/// the two events. The issue does not change.
pub async fn a_file_is_stored_read_and_removed<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let (other, _) = created(repository, project.draft(IssueType::Task, "Otra", None)).await;
    let uploader = AccountId::new(new_id());
    let every_byte: Vec<u8> = b"\x89PNG\r\n\x1a\n"
        .iter()
        .copied()
        .chain((0..=255).cycle().take(100_000))
        .collect();
    let (second, second_event) = file_on(
        &project,
        &issue,
        uploader,
        "más \"notas\" 🌱.txt",
        b"\\.\n",
        later(),
    );
    let (first, first_event) = file_on(
        &project,
        &issue,
        uploader,
        "captura.png",
        &every_byte,
        now(),
    );
    for (file, content, event) in [
        (&second, b"\\.\n".as_slice(), &second_event),
        (&first, every_byte.as_slice(), &first_event),
    ] {
        assert_eq!(
            repository
                .add_attachment(file.clone(), content, event.clone(), &[uploader], None)
                .await
                .unwrap(),
            SavedAttachment::Saved(Box::new((file.clone(), event.clone())))
        );
    }
    assert_eq!(
        repository.list_attachments(issue.id()).await.unwrap(),
        Some(vec![first.clone(), second.clone()])
    );
    assert_eq!(
        repository.list_attachments(other.id()).await.unwrap(),
        Some(Vec::new())
    );
    assert_eq!(
        repository
            .read_attachment(issue.id(), first.id())
            .await
            .unwrap(),
        Some((first.clone(), every_byte))
    );
    // Not through another issue.
    assert_eq!(
        repository
            .read_attachment(other.id(), first.id())
            .await
            .unwrap(),
        None
    );

    let gone = first.removed(removal(&project, uploader));
    assert_eq!(
        repository
            .remove_attachment(first.id(), gone.clone(), &[uploader])
            .await
            .unwrap(),
        RemovedAttachment::Removed(Box::new(gone.clone()))
    );
    assert_eq!(
        repository
            .remove_attachment(
                first.id(),
                first.removed(removal(&project, uploader)),
                &[uploader]
            )
            .await
            .unwrap(),
        RemovedAttachment::Gone
    );
    assert_eq!(
        repository
            .read_attachment(issue.id(), first.id())
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        repository.list_attachments(issue.id()).await.unwrap(),
        Some(vec![second])
    );
    let history = repository
        .history(issue.id(), None, 10)
        .await
        .unwrap()
        .unwrap();
    for event in [first_event, second_event, gone] {
        assert!(history.contains(&event), "{event:?}");
    }
    assert_eq!(history.len(), 4);
    assert_eq!(repository.find(issue.id()).await.unwrap(), Some(issue));
}

/// Nothing is stored nor removed by someone who may not write (D46), nor in
/// an issue that is deleted (D48), whose files are not read either.
pub async fn a_file_needs_a_writer_and_an_issue_that_is_seen<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let uploader = AccountId::new(new_id());
    let refused = AccountId::new(new_id());
    record(repository, project.id, refused, false).await;
    let (file, event) = file_on(&project, &issue, uploader, "a.txt", b"a", now());
    let add = async |file: &Attachment, event: &IssueEvent, writer| {
        repository
            .add_attachment(file.clone(), b"a", event.clone(), &[writer], None)
            .await
            .unwrap()
    };
    let remove = async |writer| {
        repository
            .remove_attachment(
                file.id(),
                file.removed(removal(&project, writer)),
                &[writer],
            )
            .await
            .unwrap()
    };
    assert_eq!(
        add(&file, &event, refused).await,
        SavedAttachment::NotAWriter(refused)
    );
    assert_eq!(
        repository.list_attachments(issue.id()).await.unwrap(),
        Some(Vec::new())
    );
    assert!(matches!(
        add(&file, &event, uploader).await,
        SavedAttachment::Saved(_)
    ));
    assert_eq!(
        remove(refused).await,
        RemovedAttachment::NotAWriter(refused)
    );

    repository.delete(deletion(&issue), &[]).await.unwrap();
    let (late, late_event) = file_on(&project, &issue, uploader, "b.txt", b"b", later());
    assert_eq!(
        add(&late, &late_event, uploader).await,
        SavedAttachment::IssueGone
    );
    assert_eq!(remove(uploader).await, RemovedAttachment::Gone);
    assert_eq!(repository.list_attachments(issue.id()).await.unwrap(), None);
    assert_eq!(
        repository
            .read_attachment(issue.id(), file.id())
            .await
            .unwrap(),
        None
    );
}

/// Two files at the same time never leave an issue with more than the most
/// it may have (D82).
pub async fn an_issue_never_has_too_many_files<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let uploader = AccountId::new(new_id());
    let add = async || {
        let (file, event) = file_on(&project, &issue, uploader, "a.txt", b"a", now());
        repository
            .add_attachment(file, b"a", event, &[uploader], None)
            .await
            .unwrap()
    };
    for _ in 1..MAX_ATTACHMENTS {
        assert!(matches!(add().await, SavedAttachment::Saved(_)));
    }
    let (one, other) = futures::join!(add(), add());
    let saved = |answer: &SavedAttachment| matches!(answer, SavedAttachment::Saved(_));
    assert!(saved(&one) != saved(&other), "{one:?} {other:?}");
    assert_eq!(add().await, SavedAttachment::TooMany);
    let files = repository.list_attachments(issue.id()).await.unwrap();
    assert_eq!(files.unwrap().len(), MAX_ATTACHMENTS);
}

/// The files of an organization, whatever their issues, never weigh more than
/// they may together (D82), also when two arrive at the same time; those of
/// another organization do not count, and those of a deleted issue do.
pub async fn the_files_of_an_organization_never_weigh_too_much<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let other = Project::new();
    let uploader = AccountId::new(new_id());
    let (one, _) = created(repository, project.draft(IssueType::Task, "Una", None)).await;
    let (two, _) = created(repository, project.draft(IssueType::Task, "Dos", None)).await;
    let (apart, _) = created(repository, other.draft(IssueType::Task, "Aparte", None)).await;
    let add = async |project: &Project, issue: &Issue, content: &'static [u8]| {
        let (file, event) = file_on(project, issue, uploader, "a.txt", content, now());
        repository
            .add_attachment(file, content, event, &[uploader], Some(10))
            .await
            .unwrap()
    };
    let saved = |answer: &SavedAttachment| matches!(answer, SavedAttachment::Saved(_));
    assert!(saved(&add(&other, &apart, b"1234567890").await));
    assert!(saved(&add(&project, &one, b"1234").await));
    // Only one of the two fits.
    let (first, second) = futures::join!(
        add(&project, &one, b"123456"),
        add(&project, &two, b"123456")
    );
    assert!(saved(&first) != saved(&second), "{first:?} {second:?}");
    assert_eq!(
        add(&project, &two, b"1").await,
        SavedAttachment::OrganizationFull
    );
    repository.delete(deletion(&one), &[]).await.unwrap();
    assert_eq!(
        add(&project, &two, b"1").await,
        SavedAttachment::OrganizationFull
    );
}

fn watch_event(
    project: &Project,
    issue: &Issue,
    account: AccountId,
    occurred_at: Timestamp,
) -> IssueEvent {
    IssueEvent::IssueWatched {
        event_id: new_id(),
        organization_id: project.organization,
        project_id: project.id,
        issue_id: issue.id(),
        account_id: account,
        occurred_at,
    }
}

fn unwatch_event(
    project: &Project,
    issue: &Issue,
    account: AccountId,
    occurred_at: Timestamp,
) -> IssueEvent {
    IssueEvent::IssueUnwatched {
        event_id: new_id(),
        organization_id: project.organization,
        project_id: project.id,
        issue_id: issue.id(),
        account_id: account,
        occurred_at,
    }
}

/// Watching is idempotent and watchers are listed by start time and account
/// identifier without changing the issue (E4-7, D50).
pub async fn watchers_are_idempotent_and_ordered<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let oldest_account = AccountId::new(new_id());
    let mut same_time_accounts = [AccountId::new(new_id()), AccountId::new(new_id())];
    same_time_accounts.sort();
    let oldest = Watcher::new(issue.id(), oldest_account, now());
    let tied = [
        Watcher::new(issue.id(), same_time_accounts[0], later()),
        Watcher::new(issue.id(), same_time_accounts[1], later()),
    ];
    let original_issue = repository.find(issue.id()).await.unwrap();
    let mut saved_events = Vec::new();
    for watcher in [tied[1], oldest, tied[0]] {
        let event = if watcher.since() == now() {
            watch_event(&project, &issue, watcher.account_id(), now())
        } else {
            watch_event(&project, &issue, watcher.account_id(), later())
        };
        let saved = repository.watch(watcher, event.clone()).await.unwrap();
        assert_eq!(saved, SavedWatch::Watched(Box::new(event.clone())));
        saved_events.push(event);
    }
    let duplicate_event = watch_event(&project, &issue, oldest_account, later_still());
    assert_eq!(
        repository
            .watch(oldest, duplicate_event.clone())
            .await
            .unwrap(),
        SavedWatch::AlreadyWatching
    );
    let listed = repository
        .list_watchers(issue.id())
        .await
        .unwrap()
        .expect("the issue is seen");
    assert_eq!(listed, [oldest, tied[0], tied[1]]);
    assert_eq!(repository.find(issue.id()).await.unwrap(), original_issue);
    let stored = stored_event_ids().await;
    assert!(
        saved_events
            .iter()
            .all(|event| stored.contains(&event.id()))
    );
    assert!(!stored.contains(&duplicate_event.id()));
}

/// Changes of the same issue and account never share an instant, even when
/// asked at the same one, so the last one by time is the last one made; the
/// stored event is the one answered (D50).
pub async fn watch_changes_of_a_pair_never_share_an_instant<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let account = AccountId::new(new_id());
    let millis = |event: &IssueEvent| event.occurred_at().as_unix_millis();
    let start = now().as_unix_millis();

    let SavedWatch::Watched(first) = repository
        .watch(
            Watcher::new(issue.id(), account, now()),
            watch_event(&project, &issue, account, now()),
        )
        .await
        .unwrap()
    else {
        panic!("a new watcher is stored");
    };
    let SavedUnwatch::Unwatched(second) = repository
        .unwatch(
            issue.id(),
            account,
            unwatch_event(&project, &issue, account, now()),
        )
        .await
        .unwrap()
    else {
        panic!("a watcher is removed");
    };
    let SavedWatch::Watched(third) = repository
        .watch(
            Watcher::new(issue.id(), account, now()),
            watch_event(&project, &issue, account, now()),
        )
        .await
        .unwrap()
    else {
        panic!("a new watcher is stored");
    };
    assert_eq!(
        [millis(&first), millis(&second), millis(&third)],
        [start, start + 1, start + 2]
    );
    // The preference starts when its event says.
    assert_eq!(
        repository.list_watchers(issue.id()).await.unwrap(),
        Some(vec![Watcher::new(issue.id(), account, third.occurred_at())])
    );
    // Another account is not moved by this one.
    let other = AccountId::new(new_id());
    let SavedWatch::Watched(theirs) = repository
        .watch(
            Watcher::new(issue.id(), other, now()),
            watch_event(&project, &issue, other, now()),
        )
        .await
        .unwrap()
    else {
        panic!("a new watcher is stored");
    };
    assert_eq!(millis(&theirs), start);
}

/// Concurrent requests to start watching the same issue store one preference
/// and one event (E4-7, D50).
pub async fn concurrent_watch_requests_are_idempotent<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let account = AccountId::new(new_id());
    let watcher = Watcher::new(issue.id(), account, now());
    let first_event = watch_event(&project, &issue, account, now());
    let second_event = watch_event(&project, &issue, account, now());

    let (first, second) = futures::join!(
        repository.watch(watcher, first_event.clone()),
        repository.watch(watcher, second_event.clone()),
    );
    let stored_event = match (first.unwrap(), second.unwrap()) {
        (SavedWatch::Watched(event), SavedWatch::AlreadyWatching)
        | (SavedWatch::AlreadyWatching, SavedWatch::Watched(event)) => *event,
        (first, second) => {
            panic!("the duplicate watches had unexpected answers: {first:?}, {second:?}")
        }
    };
    let stored = stored_event_ids().await;
    assert!(stored.contains(&stored_event.id()));
    assert_ne!(
        stored.contains(&first_event.id()),
        stored.contains(&second_event.id())
    );
    assert_eq!(
        repository.list_watchers(issue.id()).await.unwrap(),
        Some(vec![watcher])
    );
}

/// Unwatching removes the preference and stores one event; doing it again
/// is a no-op (E4-7, D50).
pub async fn unwatch_is_idempotent_and_stores_its_event<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let account = AccountId::new(new_id());
    let watcher = Watcher::new(issue.id(), account, now());
    let watched_event = watch_event(&project, &issue, account, now());
    assert_eq!(
        repository
            .watch(watcher, watched_event.clone())
            .await
            .unwrap(),
        SavedWatch::Watched(Box::new(watched_event.clone()))
    );
    let unwatched_event = unwatch_event(&project, &issue, account, later());
    assert_eq!(
        repository
            .unwatch(issue.id(), account, unwatched_event.clone())
            .await
            .unwrap(),
        SavedUnwatch::Unwatched(Box::new(unwatched_event.clone()))
    );
    let duplicate_event = unwatch_event(&project, &issue, account, later_still());
    assert_eq!(
        repository
            .unwatch(issue.id(), account, duplicate_event.clone())
            .await
            .unwrap(),
        SavedUnwatch::NotWatching
    );
    assert_eq!(
        repository.list_watchers(issue.id()).await.unwrap(),
        Some(Vec::new())
    );
    let stored = stored_event_ids().await;
    assert!(stored.contains(&watched_event.id()));
    assert!(stored.contains(&unwatched_event.id()));
    assert!(!stored.contains(&duplicate_event.id()));
}

/// Watching or unwatching an issue no longer seen, or through another
/// project, is refused, and the watchers and history of a deleted issue
/// are not listed (D48, D50).
pub async fn watching_or_unwatching_a_deleted_issue_is_refused<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let account = AccountId::new(new_id());
    let watcher = Watcher::new(issue.id(), account, now());
    assert!(matches!(
        repository
            .watch(watcher, watch_event(&project, &issue, account, now()),)
            .await
            .unwrap(),
        SavedWatch::Watched(_)
    ));
    // The issue is not seen from another project either.
    let elsewhere = Project::new();
    let stranger = AccountId::new(new_id());
    assert_eq!(
        repository
            .watch(
                Watcher::new(issue.id(), stranger, now()),
                watch_event(&elsewhere, &issue, stranger, now()),
            )
            .await
            .unwrap(),
        SavedWatch::IssueGone
    );
    assert_eq!(
        repository
            .unwatch(
                issue.id(),
                account,
                unwatch_event(&elsewhere, &issue, account, now()),
            )
            .await
            .unwrap(),
        SavedUnwatch::IssueGone
    );
    assert_eq!(
        repository.list_watchers(issue.id()).await.unwrap(),
        Some(vec![watcher])
    );
    repository.delete(deletion(&issue), &[]).await.unwrap();
    let other = AccountId::new(new_id());
    assert_eq!(
        repository
            .watch(
                Watcher::new(issue.id(), other, later()),
                watch_event(&project, &issue, other, later()),
            )
            .await
            .unwrap(),
        SavedWatch::IssueGone
    );
    assert_eq!(
        repository
            .unwatch(
                issue.id(),
                account,
                unwatch_event(&project, &issue, account, later()),
            )
            .await
            .unwrap(),
        SavedUnwatch::IssueGone
    );
    assert_eq!(repository.list_watchers(issue.id()).await.unwrap(), None);
    assert_eq!(
        repository.history(issue.id(), None, 100).await.unwrap(),
        None
    );
}

/// A deletion and a watch at the same time never leave watchers visible for
/// the deleted issue (D48, D50).
pub async fn a_watch_and_deletion_at_the_same_time_never_show_a_watcher<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (issue, _) = created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let account = AccountId::new(new_id());
    let watcher = Watcher::new(issue.id(), account, now());
    let event = watch_event(&project, &issue, account, now());
    let event_id = event.id();
    let (watched, deleted) = futures::join!(
        repository.watch(watcher, event),
        repository.delete(deletion(&issue), &[]),
    );
    assert!(matches!(deleted.unwrap(), SavedDeletion::Deleted(..)));
    match watched.unwrap() {
        SavedWatch::Watched(_) => assert!(stored_event_ids().await.contains(&event_id)),
        SavedWatch::IssueGone => assert!(!stored_event_ids().await.contains(&event_id)),
        SavedWatch::AlreadyWatching => panic!("a new watcher was not already watching"),
    }
    assert_eq!(repository.list_watchers(issue.id()).await.unwrap(), None);
    assert_eq!(
        repository.history(issue.id(), None, 100).await.unwrap(),
        None
    );
}

/// History includes only issue changes, and SQL-like repositories must
/// return it chronologically even if the rows were inserted out of order,
/// a page at a time after a cursor event (D50). Every event being compared has a distinct instant.
pub async fn history_is_filtered_and_ordered<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let (issue, created_event) =
        created(repository, project.draft(IssueType::Task, "Publicar", None)).await;
    let account = AccountId::new(new_id());
    let (comment, comment_event) = comment_on(&project, &issue, account, "Listo", latest());
    assert!(matches!(
        repository
            .add_comment(comment, comment_event.clone(), &[])
            .await
            .unwrap(),
        SavedComment::Saved(_)
    ));

    let (other_issue, other_created_event) = created(
        repository,
        project.draft(IssueType::Task, "Otra tarea", None),
    )
    .await;
    let (other_comment, other_comment_event) =
        comment_on(&project, &other_issue, account, "También listo", later());
    assert!(matches!(
        repository
            .add_comment(other_comment, other_comment_event.clone(), &[])
            .await
            .unwrap(),
        SavedComment::Saved(_)
    ));

    let labels: Vec<String> = issue
        .labels()
        .iter()
        .map(|label| label.as_str().to_owned())
        .collect();
    let start_date = issue.start_date().map(|date| date.to_string());
    let due_date = issue.due_date().map(|date| date.to_string());
    let edited = issue
        .edit(
            IssueEdit {
                title: "Publicar versión nueva",
                description: issue.description(),
                assignee: issue.assignee_id(),
                priority: issue.priority(),
                points: issue.points().map(|points| points.get()),
                parent: None,
                labels: &labels,
                start_date: start_date.as_deref(),
                due_date: due_date.as_deref(),
                sprint: issue.sprint_id(),
                version: issue.version_id(),
                blockers: None,
            },
            later(),
        )
        .unwrap();
    let edit_events: Vec<IssueEvent> = edited
        .changes
        .iter()
        .map(|change| IssueEvent::IssueFieldChanged {
            event_id: new_id(),
            organization_id: project.organization,
            project_id: project.id,
            issue_id: issue.id(),
            revision: edited.issue.revision(),
            field: change.field,
            old_value: change.old.clone(),
            new_value: change.new.clone(),
            account_id: account,
            occurred_at: later(),
        })
        .collect();
    assert_eq!(edit_events.len(), 1);
    let field_event = edit_events[0].clone();
    let edited_issue = match repository
        .edit(edited.issue, issue.revision(), &edit_events, &[])
        .await
        .unwrap()
    {
        SavedEdit::Saved(issue) => *issue,
        other => panic!("the title edit was not saved: {other:?}"),
    };

    let destination = Status {
        id: StatusId::new(new_id()),
        name: "En curso".to_owned(),
    };
    let transition = edited_issue
        .transition(
            &project.status,
            &destination,
            Placement::Keep,
            Creation {
                event_id: new_id(),
                actor: account,
                now: later_still(),
            },
            new_id(),
        )
        .expect("the destination differs from the original status");
    let (_, transition_events) = match repository.transition(transition, &[]).await.unwrap() {
        SavedTransition::Moved(moved) => *moved,
        other => panic!("the transition was not saved: {other:?}"),
    };
    let [transition_event] = transition_events.as_slice() else {
        panic!("a status move emits one transition event");
    };

    let watcher = Watcher::new(issue.id(), account, latest_plus_one());
    let watched_event = watch_event(&project, &issue, account, latest_plus_one());
    assert!(matches!(
        repository.watch(watcher, watched_event).await.unwrap(),
        SavedWatch::Watched(_)
    ));
    let unwatched_event = unwatch_event(&project, &issue, account, latest_plus_two());
    assert!(matches!(
        repository
            .unwatch(issue.id(), account, unwatched_event)
            .await
            .unwrap(),
        SavedUnwatch::Unwatched(_)
    ));

    let history = repository
        .history(issue.id(), None, 100)
        .await
        .unwrap()
        .expect("the issue is seen");
    assert_eq!(
        history.iter().map(IssueEvent::name).collect::<Vec<_>>(),
        [
            "IssueCreated",
            "IssueFieldChanged",
            "IssueTransitioned",
            "CommentAdded"
        ]
    );
    assert_eq!(history[0], created_event);
    assert_eq!(history[1], field_event);
    assert_eq!(history[2], *transition_event);
    assert_eq!(history[3], comment_event);
    assert!(
        history
            .iter()
            .all(|event| event.issue_id() != other_issue.id())
    );
    assert!(!history.contains(&other_created_event));
    assert!(!history.contains(&other_comment_event));

    // Pages by cursor: what follows an event, at most `limit` of them.
    let first_page = repository
        .history(issue.id(), None, 2)
        .await
        .unwrap()
        .expect("the issue is seen");
    assert_eq!(first_page, history[..2]);
    let second_page = repository
        .history(issue.id(), Some(history[1].id()), 10)
        .await
        .unwrap()
        .expect("the issue is seen");
    assert_eq!(second_page, history[2..]);
    assert_eq!(
        repository
            .history(issue.id(), Some(history[3].id()), 10)
            .await
            .unwrap(),
        Some(Vec::new())
    );
    // A cursor that is not an event of this issue's history: nothing.
    for cursor in [new_id(), other_created_event.id()] {
        assert_eq!(
            repository
                .history(issue.id(), Some(cursor), 10)
                .await
                .unwrap(),
            Some(Vec::new())
        );
    }
}

// Closing a sprint (E6-3, D56)

/// New identifiers for the events of a release.
struct NewIds;

impl IdGenerator for NewIds {
    fn generate(&self) -> Id {
        new_id()
    }
}

/// The issue planned in `sprint`, stored and read back.
async fn planned_in<R: IssueRepository>(
    repository: &R,
    issue: &Issue,
    sprint: Option<SprintId>,
) -> Issue {
    let labels: Vec<String> = Vec::new();
    let planned = issue
        .edit(
            IssueEdit {
                title: issue.title().as_str(),
                description: issue.description(),
                assignee: issue.assignee_id(),
                priority: issue.priority(),
                points: issue.points().map(|points| points.get()),
                parent: None,
                labels: &labels,
                start_date: None,
                due_date: None,
                sprint,
                version: None,
                blockers: None,
            },
            later(),
        )
        .unwrap()
        .issue;
    assert_eq!(
        repository
            .edit(planned.clone(), issue.revision(), &[], &[])
            .await
            .unwrap(),
        SavedEdit::Saved(Box::new(planned.clone()))
    );
    planned
}

fn release(
    project: &Project,
    sprint: SprintId,
    move_to: Option<SprintId>,
    done: &Status,
) -> SprintRelease {
    SprintRelease {
        organization_id: project.organization,
        project_id: project.id,
        sprint,
        move_to,
        done: vec![done.id],
        actor: AccountId::new(new_id()),
        occurred_at: later_still(),
    }
}

/// Releasing a closed sprint moves its unfinished issues that are seen, with
/// their events, and leaves the finished ones, the deleted ones and those of
/// other sprints as they are; releasing it again changes nothing (D56).
pub async fn closing_a_sprint_moves_its_unfinished_issues<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let done = doing();
    let (sprint, next, other) = (
        SprintId::new(new_id()),
        SprintId::new(new_id()),
        SprintId::new(new_id()),
    );
    let mut issues = Vec::new();
    for title in [
        "Pendiente",
        "Terminada",
        "Eliminada",
        "En el backlog",
        "En otro",
    ] {
        let (issue, _) = created(repository, project.draft(IssueType::Task, title, None)).await;
        issues.push(issue);
    }
    let pending = planned_in(repository, &issues[0], Some(sprint)).await;
    let finished = planned_in(repository, &issues[1], Some(sprint)).await;
    let deleted = planned_in(repository, &issues[2], Some(sprint)).await;
    let in_other = planned_in(repository, &issues[4], Some(other)).await;
    let to_done = transition(&project, &finished, &done);
    let SavedTransition::Moved(moved) = repository.transition(to_done, &[]).await.unwrap() else {
        panic!("the finished issue moves to its done status");
    };
    let finished = moved.0;
    assert!(matches!(
        repository.delete(deletion(&deleted), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));

    let ReleasedSprint::Released(events) = repository
        .release_sprint(release(&project, sprint, Some(next), &done), &NewIds)
        .await
        .unwrap()
    else {
        panic!("the sprint was not released before");
    };
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].issue_id(), pending.id());
    let stored = stored_event_ids().await;
    assert!(stored.contains(&events[0].id()));
    let moved = repository.find(pending.id()).await.unwrap().unwrap();
    assert_eq!(moved.sprint_id(), Some(next));
    assert_eq!(moved.revision(), pending.revision() + 1);
    assert_eq!(moved.updated_at(), later_still());
    assert_eq!(
        repository.find(finished.id()).await.unwrap(),
        Some(finished.clone())
    );
    assert_eq!(
        repository.find(issues[3].id()).await.unwrap(),
        Some(issues[3].clone())
    );
    assert_eq!(
        repository.find(in_other.id()).await.unwrap(),
        Some(in_other)
    );

    // Delivered again: nothing changes and no event is stored.
    assert_eq!(
        repository
            .release_sprint(release(&project, sprint, Some(next), &done), &NewIds)
            .await
            .unwrap(),
        ReleasedSprint::AlreadyReleased
    );
    assert_eq!(stored_event_ids().await, stored);
    assert_eq!(repository.find(pending.id()).await.unwrap(), Some(moved));
}

/// Once a sprint is released, no edit puts an issue in it, whatever planning
/// answered before; an issue that was in it keeps it while its other fields
/// change (D56).
pub async fn no_issue_goes_to_a_released_sprint<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let done = doing();
    let sprint = SprintId::new(new_id());
    let (stays, _) = created(repository, project.draft(IssueType::Task, "Se queda", None)).await;
    let (outside, _) = created(repository, project.draft(IssueType::Task, "Fuera", None)).await;
    let stays = planned_in(repository, &stays, Some(sprint)).await;
    let to_done = transition(&project, &stays, &done);
    let SavedTransition::Moved(moved) = repository.transition(to_done, &[]).await.unwrap() else {
        panic!("the issue moves to its done status");
    };
    let stays = moved.0;
    repository
        .release_sprint(release(&project, sprint, None, &done), &NewIds)
        .await
        .unwrap();

    let labels: Vec<String> = Vec::new();
    let into_closed = outside
        .edit(
            IssueEdit {
                title: outside.title().as_str(),
                description: outside.description(),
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
            later(),
        )
        .unwrap()
        .issue;
    assert_eq!(
        repository
            .edit(into_closed, outside.revision(), &[], &[])
            .await
            .unwrap(),
        SavedEdit::SprintClosed
    );
    assert_eq!(repository.find(outside.id()).await.unwrap(), Some(outside));
    let renamed = stays
        .edit(
            IssueEdit {
                title: "Se queda en el sprint cerrado",
                description: stays.description(),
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
            later(),
        )
        .unwrap()
        .issue;
    assert_eq!(
        repository
            .edit(renamed.clone(), stays.revision(), &[], &[])
            .await
            .unwrap(),
        SavedEdit::Saved(Box::new(renamed))
    );
}

/// An issue edited into a sprint, another taken out of it to the backlog,
/// and the release of that sprint, all at the same time (D56): the first
/// is never left in the closed sprint, and the second either keeps the
/// backlog its edit chose, or the edit is refused and it went where the
/// release said; never both, and never two states at the same revision.
pub async fn edits_racing_a_release_leave_nothing_in_the_closed_sprint<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let done = doing();
    for round in 0..8 {
        let (sprint, next) = (SprintId::new(new_id()), SprintId::new(new_id()));
        let (going, _) = created(
            repository,
            project.draft(IssueType::Task, &format!("Entra {round}"), None),
        )
        .await;
        let (leaving, _) = created(
            repository,
            project.draft(IssueType::Task, &format!("Sale {round}"), None),
        )
        .await;
        let leaving = planned_in(repository, &leaving, Some(sprint)).await;
        let labels: Vec<String> = Vec::new();
        let edit_of = |issue: &Issue, to: Option<SprintId>| {
            issue
                .edit(
                    IssueEdit {
                        title: issue.title().as_str(),
                        description: issue.description(),
                        assignee: None,
                        priority: None,
                        points: None,
                        parent: None,
                        labels: &labels,
                        start_date: None,
                        due_date: None,
                        sprint: to,
                        version: None,
                        blockers: None,
                    },
                    later(),
                )
                .unwrap()
                .issue
        };
        let into = edit_of(&going, Some(sprint));
        let out = edit_of(&leaving, None);
        let (went, left, released) = futures::join!(
            repository.edit(into, going.revision(), &[], &[]),
            repository.edit(out, leaving.revision(), &[], &[]),
            repository.release_sprint(release(&project, sprint, Some(next), &done), &NewIds),
        );
        let (went, left) = (went.unwrap(), left.unwrap());
        assert!(matches!(released.unwrap(), ReleasedSprint::Released(_)));

        let going_now = repository.find(going.id()).await.unwrap().unwrap();
        assert_ne!(going_now.sprint_id(), Some(sprint), "round {round}");
        match went {
            SavedEdit::Saved(_) => assert_eq!(going_now.sprint_id(), Some(next)),
            SavedEdit::SprintClosed => assert_eq!(going_now, going),
            other => panic!("round {round}: {other:?}"),
        }

        let leaving_now = repository.find(leaving.id()).await.unwrap().unwrap();
        assert_eq!(
            leaving_now.revision(),
            leaving.revision() + 1,
            "round {round}"
        );
        match left {
            SavedEdit::Saved(_) => assert_eq!(leaving_now.sprint_id(), None, "round {round}"),
            SavedEdit::Stale => assert_eq!(leaving_now.sprint_id(), Some(next), "round {round}"),
            other => panic!("round {round}: {other:?}"),
        }
    }
}

/// A release whose chosen sprint was released before sends what is left to
/// the backlog: no issue goes to a closed sprint, whatever the order the
/// deliveries arrived in (D29, D56).
pub async fn a_release_to_a_closed_sprint_goes_to_the_backlog<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let done = doing();
    let (sprint, next) = (SprintId::new(new_id()), SprintId::new(new_id()));
    let (issue, _) = created(
        repository,
        project.draft(IssueType::Task, "Pendiente", None),
    )
    .await;
    let issue = planned_in(repository, &issue, Some(sprint)).await;
    repository
        .release_sprint(release(&project, next, None, &done), &NewIds)
        .await
        .unwrap();

    let ReleasedSprint::Released(events) = repository
        .release_sprint(release(&project, sprint, Some(next), &done), &NewIds)
        .await
        .unwrap()
    else {
        panic!("the sprint was not released before");
    };
    let moved = repository.find(issue.id()).await.unwrap().unwrap();
    assert_eq!(moved.sprint_id(), None);
    assert!(matches!(
        &events[..],
        [IssueEvent::IssueFieldChanged {
            new_value: None,
            ..
        }]
    ));
}

// Releasing a version (E7-1, D84)

/// The issue edited into `version`, not stored yet.
fn edit_into(issue: &Issue, title: &str, version: Option<VersionId>) -> Issue {
    let labels: Vec<String> = Vec::new();
    issue
        .edit(
            IssueEdit {
                title,
                description: issue.description(),
                assignee: issue.assignee_id(),
                priority: issue.priority(),
                points: issue.points().map(|points| points.get()),
                parent: None,
                labels: &labels,
                start_date: None,
                due_date: None,
                sprint: issue.sprint_id(),
                version,
                blockers: None,
            },
            later(),
        )
        .unwrap()
        .issue
}

/// The issue in `version`, stored and read back.
async fn versioned_in<R: IssueRepository>(
    repository: &R,
    issue: &Issue,
    version: VersionId,
) -> Issue {
    let versioned = edit_into(issue, issue.title().as_str(), Some(version));
    assert_eq!(
        repository
            .edit(versioned.clone(), issue.revision(), &[], &[])
            .await
            .unwrap(),
        SavedEdit::Saved(Box::new(versioned.clone()))
    );
    assert_eq!(
        repository.find(issue.id()).await.unwrap(),
        Some(versioned.clone())
    );
    versioned
}

fn version_release(
    project: &Project,
    version: VersionId,
    move_to: Option<VersionId>,
    done: &Status,
) -> VersionRelease {
    VersionRelease {
        organization_id: project.organization,
        project_id: project.id,
        version,
        move_to,
        done: vec![done.id],
        actor: AccountId::new(new_id()),
        occurred_at: later_still(),
    }
}

/// Releasing a version moves its open issues that are seen, with their
/// events, and leaves the done ones, the deleted ones and those of other
/// versions as they are; delivering it again changes nothing (D84).
pub async fn releasing_a_version_moves_its_open_issues<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let done = doing();
    let (version, next, other) = (
        VersionId::new(new_id()),
        VersionId::new(new_id()),
        VersionId::new(new_id()),
    );
    let mut issues = Vec::new();
    for title in ["Abierta", "Hecha", "Eliminada", "Sin versión", "En otra"] {
        let (issue, _) = created(repository, project.draft(IssueType::Task, title, None)).await;
        issues.push(issue);
    }
    let open = versioned_in(repository, &issues[0], version).await;
    let finished = versioned_in(repository, &issues[1], version).await;
    let deleted = versioned_in(repository, &issues[2], version).await;
    let in_other = versioned_in(repository, &issues[4], other).await;
    let to_done = transition(&project, &finished, &done);
    let SavedTransition::Moved(moved) = repository.transition(to_done, &[]).await.unwrap() else {
        panic!("the finished issue moves to its done status");
    };
    let finished = moved.0;
    assert_eq!(finished.version_id(), Some(version));
    assert!(matches!(
        repository.delete(deletion(&deleted), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));

    let release = version_release(&project, version, Some(next), &done);
    let RecordedVersion::Recorded(events) = repository
        .release_version(release.clone(), &NewIds)
        .await
        .unwrap()
    else {
        panic!("the version was not released before");
    };
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].issue_id(), open.id());
    let stored = stored_event_ids().await;
    assert!(stored.contains(&events[0].id()));
    let moved = repository.find(open.id()).await.unwrap().unwrap();
    assert_eq!(moved.version_id(), Some(next));
    assert_eq!(moved.revision(), open.revision() + 1);
    assert_eq!(moved.updated_at(), later_still());
    for unchanged in [finished, issues[3].clone(), in_other] {
        assert_eq!(
            repository.find(unchanged.id()).await.unwrap(),
            Some(unchanged)
        );
    }

    // Delivered again: nothing changes and no event is stored.
    assert_eq!(
        repository.release_version(release, &NewIds).await.unwrap(),
        RecordedVersion::AlreadyRecorded
    );
    assert_eq!(stored_event_ids().await, stored);
    assert_eq!(repository.find(open.id()).await.unwrap(), Some(moved));
}

/// Once a version is released, no edit puts an issue in it, whatever
/// planning answered before; an issue that was in it keeps it while its
/// other fields change (D84). What another release would send there is left
/// without a version.
pub async fn no_issue_goes_to_a_released_version<R: IssueRepository>(repository: &R) {
    let project = Project::new();
    let done = doing();
    let (version, previous) = (VersionId::new(new_id()), VersionId::new(new_id()));
    let (stays, _) = created(repository, project.draft(IssueType::Task, "Se queda", None)).await;
    let (outside, _) = created(repository, project.draft(IssueType::Task, "Fuera", None)).await;
    let (late, _) = created(repository, project.draft(IssueType::Epic, "Tarde", None)).await;
    let stays = versioned_in(repository, &stays, version).await;
    let late = versioned_in(repository, &late, previous).await;
    let to_done = transition(&project, &stays, &done);
    let SavedTransition::Moved(moved) = repository.transition(to_done, &[]).await.unwrap() else {
        panic!("the issue moves to its done status");
    };
    let stays = moved.0;
    repository
        .release_version(version_release(&project, version, None, &done), &NewIds)
        .await
        .unwrap();

    let into_released = edit_into(&outside, "Fuera", Some(version));
    assert_eq!(
        repository
            .edit(into_released, outside.revision(), &[], &[])
            .await
            .unwrap(),
        SavedEdit::VersionReleased
    );
    assert_eq!(repository.find(outside.id()).await.unwrap(), Some(outside));
    let renamed = edit_into(&stays, "Se queda en la versión publicada", Some(version));
    assert_eq!(
        repository
            .edit(renamed.clone(), stays.revision(), &[], &[])
            .await
            .unwrap(),
        SavedEdit::Saved(Box::new(renamed))
    );

    let to_released = version_release(&project, previous, Some(version), &done);
    let RecordedVersion::Recorded(events) = repository
        .release_version(to_released, &NewIds)
        .await
        .unwrap()
    else {
        panic!("the version was not released before");
    };
    assert!(matches!(
        &events[..],
        [IssueEvent::IssueFieldChanged {
            field: IssueField::Version,
            new_value: None,
            ..
        }]
    ));
    let late = repository.find(late.id()).await.unwrap().unwrap();
    assert_eq!(late.version_id(), None);
}

/// An issue edited into a version, another taken out of it, and the release
/// of that version, all at the same time (D84): nothing open is left in the
/// released version, and no change is lost.
pub async fn edits_racing_a_release_leave_nothing_open_in_the_released_version<
    R: IssueRepository,
>(
    repository: &R,
) {
    let project = Project::new();
    let done = doing();
    for round in 0..8 {
        let (version, next) = (VersionId::new(new_id()), VersionId::new(new_id()));
        let (going, _) = created(
            repository,
            project.draft(IssueType::Task, &format!("Entra {round}"), None),
        )
        .await;
        let (leaving, _) = created(
            repository,
            project.draft(IssueType::Task, &format!("Sale {round}"), None),
        )
        .await;
        let leaving = versioned_in(repository, &leaving, version).await;
        let into = edit_into(&going, "Entra", Some(version));
        let out = edit_into(&leaving, "Sale", None);
        let (went, left, released) = futures::join!(
            repository.edit(into, going.revision(), &[], &[]),
            repository.edit(out, leaving.revision(), &[], &[]),
            repository.release_version(
                version_release(&project, version, Some(next), &done),
                &NewIds
            ),
        );
        assert!(matches!(released.unwrap(), RecordedVersion::Recorded(_)));

        let going_now = repository.find(going.id()).await.unwrap().unwrap();
        match went.unwrap() {
            SavedEdit::Saved(_) => {
                assert_eq!(going_now.version_id(), Some(next), "round {round}");
            }
            SavedEdit::VersionReleased => assert_eq!(going_now, going, "round {round}"),
            other => panic!("round {round}: {other:?}"),
        }
        let leaving_now = repository.find(leaving.id()).await.unwrap().unwrap();
        assert_eq!(leaving_now.revision(), leaving.revision() + 1);
        let expected = match left.unwrap() {
            SavedEdit::Saved(_) => None,
            SavedEdit::Stale => Some(next),
            other => panic!("round {round}: {other:?}"),
        };
        assert_eq!(leaving_now.version_id(), expected, "round {round}");
    }
}

// Ordering the backlog (E6-4, D57)

/// The reordering of the issue, as it was read, in the backlog view: it
/// keeps the status of the project and goes next to `placement`.
fn reordering_in_plan(project: &Project, issue: &Issue, placement: Placement) -> IssueTransition {
    reordering_in_status(&project.status, issue, placement)
}

/// The reordering of the issue, as it was read, in the backlog view, in
/// `status`, the one it is in.
fn reordering_in_status(status: &Status, issue: &Issue, placement: Placement) -> IssueTransition {
    issue
        .reorder_in_plan(
            status,
            placement,
            Creation {
                event_id: new_id(),
                actor: AccountId::new(new_id()),
                now: latest(),
            },
            new_id(),
        )
        .expect("a story, a task or a bug is ordered in the backlog view")
        .expect("the reordering places the issue")
}

/// In the backlog view the neighbour may be in any status, as long as it is,
/// like the issue, in no sprint; the reordering keeps the status, the
/// revision and the last update, and stores one `IssueRanked` (D57).
pub async fn a_backlog_reordering_ignores_the_status_of_the_neighbour<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let destination = doing();
    assert!(matches!(
        repository
            .transition(transition(&project, &neighbour, &destination), &[])
            .await
            .unwrap(),
        SavedTransition::Moved(..)
    ));
    let neighbour = repository.find(neighbour.id()).await.unwrap().unwrap();
    let before = stored_event_ids().await.len();
    let SavedTransition::Moved(saved) = repository
        .transition(
            reordering_in_plan(&project, &moving, Placement::After(neighbour.id())),
            &[],
        )
        .await
        .unwrap()
    else {
        panic!("a neighbour of the backlog accepts the reordering");
    };
    let (ranked, events) = *saved;
    assert!(ranked.rank() > neighbour.rank());
    assert_eq!(ranked.status_id(), project.status.id);
    assert_eq!(ranked.revision(), moving.revision());
    assert_eq!(ranked.updated_at(), moving.updated_at());
    assert_eq!(ranked.sprint_id(), None);
    assert_eq!(events.len(), 1);
    assert!(matches!(&events[0], IssueEvent::IssueRanked { .. }));
    assert_eq!(repository.find(moving.id()).await.unwrap(), Some(ranked));
    let after = stored_event_ids().await;
    assert_eq!(after.len(), before + 1);
    assert!(after.contains(&events[0].id()));
}

/// An issue of the backlog does not go next to one planned in a sprint: the
/// reordering is stale and changes nothing (D57).
pub async fn a_backlog_reordering_next_to_a_planned_issue_is_stale<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let neighbour = planned_in(repository, &neighbour, Some(SprintId::new(new_id()))).await;
    let before = stored_event_ids().await;
    assert_eq!(
        repository
            .transition(
                reordering_in_plan(&project, &moving, Placement::Before(neighbour.id())),
                &[],
            )
            .await
            .unwrap(),
        SavedTransition::Stale
    );
    assert_eq!(repository.find(moving.id()).await.unwrap(), Some(moving));
    assert_eq!(stored_event_ids().await, before);
}

/// Inside a sprint an issue goes next to another of the same sprint, but not
/// next to one of another sprint (D57).
pub async fn a_sprint_reordering_stays_inside_its_sprint<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (sprint, other_sprint) = (SprintId::new(new_id()), SprintId::new(new_id()));
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (elsewhere, _) = created(
        repository,
        project.draft(IssueType::Task, "Task of another sprint", None),
    )
    .await;
    let neighbour = planned_in(repository, &neighbour, Some(sprint)).await;
    let moving = planned_in(repository, &moving, Some(sprint)).await;
    let elsewhere = planned_in(repository, &elsewhere, Some(other_sprint)).await;
    let SavedTransition::Moved(saved) = repository
        .transition(
            reordering_in_plan(&project, &moving, Placement::Before(neighbour.id())),
            &[],
        )
        .await
        .unwrap()
    else {
        panic!("an issue of the same sprint accepts the reordering");
    };
    let (ranked, events) = *saved;
    assert!(ranked.rank() < neighbour.rank());
    assert_eq!(ranked.sprint_id(), Some(sprint));
    assert_eq!(ranked.revision(), moving.revision());
    assert_eq!(events.len(), 1);
    assert!(matches!(&events[0], IssueEvent::IssueRanked { .. }));
    let before = stored_event_ids().await;
    assert_eq!(
        repository
            .transition(
                reordering_in_plan(&project, &ranked, Placement::After(elsewhere.id())),
                &[],
            )
            .await
            .unwrap(),
        SavedTransition::Stale
    );
    assert_eq!(repository.find(moving.id()).await.unwrap(), Some(ranked));
    assert_eq!(stored_event_ids().await, before);
}

/// Told where the neighbour is seen, in another sprint or in none, the issue
/// goes next to it and keeps its own sprint; one that is no longer there is
/// stale and changes nothing (E5-3, D100).
pub async fn a_reordering_finds_the_neighbour_where_it_is_seen<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (own, other) = (SprintId::new(new_id()), SprintId::new(new_id()));
    let (elsewhere, _) = created(
        repository,
        project.draft(IssueType::Task, "Task of another sprint", None),
    )
    .await;
    let (unplanned, _) = created(
        repository,
        project.draft(IssueType::Task, "Unplanned task", None),
    )
    .await;
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let elsewhere = planned_in(repository, &elsewhere, Some(other)).await;
    let moving = planned_in(repository, &moving, Some(own)).await;

    // In another sprint, then in none.
    let mut moving_now = moving.clone();
    for (neighbour, seen) in [(&elsewhere, Some(other)), (&unplanned, None)] {
        let reordering =
            reordering_in_plan(&project, &moving_now, Placement::Before(neighbour.id()))
                .with_neighbour_in_sprint(seen);
        let SavedTransition::Moved(saved) = repository.transition(reordering, &[]).await.unwrap()
        else {
            panic!("the neighbour is where it is seen: {seen:?}");
        };
        let (ranked, events) = *saved;
        assert!(ranked.rank() < neighbour.rank(), "{seen:?}");
        assert_eq!(ranked.sprint_id(), Some(own));
        assert_eq!(ranked.revision(), moving.revision());
        assert!(matches!(&events[..], [IssueEvent::IssueRanked { .. }]));
        moving_now = ranked;
    }

    // No longer where it was seen.
    let before = stored_event_ids().await;
    for (neighbour, seen) in [
        (&elsewhere, None),
        (&elsewhere, Some(own)),
        (&unplanned, Some(other)),
    ] {
        let reordering =
            reordering_in_plan(&project, &moving_now, Placement::After(neighbour.id()))
                .with_neighbour_in_sprint(seen);
        assert_eq!(
            repository.transition(reordering, &[]).await.unwrap(),
            SavedTransition::Stale,
            "{seen:?}"
        );
    }
    assert_eq!(
        repository.find(moving.id()).await.unwrap(),
        Some(moving_now)
    );
    assert_eq!(stored_event_ids().await, before);
}

/// Inside a sprint the neighbour may be in another status too (D57.9).
pub async fn a_sprint_reordering_ignores_the_status_of_the_neighbour<R: IssueRepository>(
    repository: &R,
) {
    let project = Project::new();
    let sprint = SprintId::new(new_id());
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Bug, "Neighbour bug", None),
    )
    .await;
    let moving = planned_in(repository, &moving, Some(sprint)).await;
    let neighbour = planned_in(repository, &neighbour, Some(sprint)).await;
    let SavedTransition::Moved(..) = repository
        .transition(transition(&project, &neighbour, &doing()), &[])
        .await
        .unwrap()
    else {
        panic!("the neighbour moves to another status");
    };
    let neighbour = repository.find(neighbour.id()).await.unwrap().unwrap();
    let SavedTransition::Moved(saved) = repository
        .transition(
            reordering_in_plan(&project, &moving, Placement::After(neighbour.id())),
            &[],
        )
        .await
        .unwrap()
    else {
        panic!("a neighbour of the same sprint in another status accepts the reordering");
    };
    let (ranked, _) = *saved;
    assert!(ranked.rank() > neighbour.rank());
    assert_eq!(ranked.status_id(), project.status.id);
    assert_eq!(ranked.revision(), moving.revision());
}

/// In the backlog view a neighbour that is deleted, the issue itself, one
/// of another project, an epic or a subtask is no neighbour: the
/// reordering is stale and changes nothing (D57).
pub async fn a_backlog_reordering_refuses_neighbours_out_of_the_view<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let other = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (deleted, _) = created(
        repository,
        project.draft(IssueType::Task, "Deleted task", None),
    )
    .await;
    assert!(matches!(
        repository.delete(deletion(&deleted), &[]).await.unwrap(),
        SavedDeletion::Deleted(..)
    ));
    let (elsewhere, _) = created(
        repository,
        other.draft(IssueType::Task, "Task of another project", None),
    )
    .await;
    let (epic, _) = created(repository, project.draft(IssueType::Epic, "Epic", None)).await;
    let (story, _) = created(
        repository,
        project.draft(IssueType::Story, "Story", Some(&epic)),
    )
    .await;
    let (subtask, _) = created(
        repository,
        project.draft(IssueType::Subtask, "Subtask", Some(&story)),
    )
    .await;
    let before = stored_event_ids().await;
    for neighbour in [
        deleted.id(),
        moving.id(),
        elsewhere.id(),
        epic.id(),
        subtask.id(),
    ] {
        for placement in [Placement::After(neighbour), Placement::Before(neighbour)] {
            assert_eq!(
                repository
                    .transition(reordering_in_plan(&project, &moving, placement), &[])
                    .await
                    .unwrap(),
                SavedTransition::Stale,
                "{placement:?}"
            );
        }
    }
    assert_eq!(
        repository.find(moving.id()).await.unwrap(),
        Some(moving.clone())
    );
    assert_eq!(stored_event_ids().await, before);
    // A story of the backlog is a neighbour.
    assert!(matches!(
        repository
            .transition(
                reordering_in_plan(&project, &moving, Placement::After(story.id())),
                &[],
            )
            .await
            .unwrap(),
        SavedTransition::Moved(..)
    ));
}

/// The sprint compared is the one the issue has as stored, not the one it
/// had when the reordering was planned: planned in a sprint meanwhile, it
/// no longer goes next to an issue of the backlog (D57).
pub async fn a_backlog_reordering_looks_at_the_sprint_stored<R: IssueRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let sprint = SprintId::new(new_id());
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let (neighbour, _) = created(
        repository,
        project.draft(IssueType::Task, "Neighbour task", None),
    )
    .await;
    // Planned from the issue as it was read, in the backlog.
    let reordering = reordering_in_plan(&project, &moving, Placement::After(neighbour.id()));
    let planned = planned_in(repository, &moving, Some(sprint)).await;
    let before = stored_event_ids().await;
    assert_eq!(
        repository.transition(reordering, &[]).await.unwrap(),
        SavedTransition::Stale
    );
    assert_eq!(repository.find(moving.id()).await.unwrap(), Some(planned));
    assert_eq!(stored_event_ids().await, before);
}

/// A reordering in the backlog view inside a status that is retired is not
/// refused: nothing new goes into it (D57.5).
pub async fn a_backlog_reordering_inside_a_retired_status_is_not_refused<R: IssueRepository>(
    repository: &R,
    seed_issue: impl Fn(Issue),
) {
    let project = Project::new();
    let column = doing();
    assert_eq!(
        repository
            .retire(project.id, column.id, mark(2))
            .await
            .unwrap(),
        RetireAnswer::Retired
    );
    let neighbour = restored_issue(&project, &column, 1, Rank::parse("i").unwrap());
    let moving = restored_issue(&project, &column, 2, Rank::parse("r").unwrap());
    seed_issue(neighbour.clone());
    seed_issue(moving.clone());
    let planned = reordering_in_status(&column, &moving, Placement::Before(neighbour.id()));
    let SavedTransition::Moved(saved) = repository.transition(planned, &[]).await.unwrap() else {
        panic!("reordering in the backlog view inside a retired status is not refused");
    };
    let (ranked, events) = *saved;
    assert!(ranked.rank() < neighbour.rank());
    assert_eq!(ranked.status_id(), column.id);
    assert!(matches!(
        events.as_slice(),
        [IssueEvent::IssueRanked { .. }]
    ));
}

/// With no rank left between the neighbour and the next issue, the
/// reordering in the backlog view is refused and changes nothing (D54).
pub async fn a_backlog_reordering_with_an_exhausted_rank_is_refused<R: IssueRepository>(
    repository: &R,
    seed_issue: impl Fn(Issue),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = Project::new();
    let (moving, _) = created(
        repository,
        project.draft(IssueType::Task, "Moving task", None),
    )
    .await;
    let lower = Rank::parse(&"a".repeat(Rank::MAX_LEN)).unwrap();
    let upper = Rank::parse(&format!("{}b", "a".repeat(Rank::MAX_LEN - 1))).unwrap();
    let neighbour = restored_issue(&project, &doing(), 100, lower);
    seed_issue(neighbour.clone());
    seed_issue(restored_issue(&project, &doing(), 101, upper));
    let before = stored_event_ids().await;
    assert_eq!(
        repository
            .transition(
                reordering_in_plan(&project, &moving, Placement::After(neighbour.id())),
                &[],
            )
            .await
            .unwrap(),
        SavedTransition::RankExhausted
    );
    assert_eq!(repository.find(moving.id()).await.unwrap(), Some(moving));
    assert_eq!(stored_event_ids().await, before);
}
