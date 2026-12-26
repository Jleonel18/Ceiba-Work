use std::collections::{HashMap, HashSet};
use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Poll;

use ceiba_kernel::{Id, IdGenerator, Timestamp};

use crate::application::ports::{
    CreateOutcome, IssueRepository, ProjectWriters, RecordedVersion, ReleasedSprint,
    RemovedAttachment, SavedAttachment, SavedComment, SavedDeletion, SavedEdit, SavedTransition,
    SavedUnwatch, SavedWatch, StorageError,
};
use crate::domain::{
    AccountId, Attachment, AttachmentId, Blockers, Comment, Creation, Dependency, Issue,
    IssueDeletion, IssueDraft, IssueEdit, IssueEvent, IssueId, IssueNumber, IssueTransition,
    MAX_ATTACHMENTS, NeighbourFacts, Placement, ProjectId, Rank, RankViolation, RetireAnswer,
    RetirementMark, SprintId, SprintRelease, Status, StatusId, StatusRetirement, VersionId,
    VersionRelease, Watcher, rank_for, waits_in_circle,
};

/// Hands control to the other tasks once, as a real database call would.
/// Without it two creations "at the same time" would run one after the
/// other and no scenario could catch a race.
async fn yield_now() {
    let mut yielded = false;
    poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

#[derive(Debug, Default)]
struct State {
    issues: Vec<Issue>,
    /// The next number of each project that has issues (D40).
    counters: HashMap<ProjectId, IssueNumber>,
    events: Vec<IssueEvent>,
    /// The decisions about the statuses being removed (D42).
    retirements: HashMap<(ProjectId, StatusId), StatusRetirement>,
    /// The copy of the writers of each project (D46): whether each account
    /// it knows of may write in it.
    writers: HashMap<(ProjectId, AccountId), bool>,
    /// The issues deleted (D48): stored, but no longer seen.
    deleted: HashSet<IssueId>,
    /// The comments of the issues (E4-4, D49).
    comments: Vec<Comment>,
    /// The files of the issues with their content (E4-6, D82).
    attachments: Vec<(Attachment, Vec<u8>)>,
    /// The accounts watching each issue (E4-7, D50).
    watchers: Vec<Watcher>,
    /// The sprints whose closing was recorded (E6-3, D56).
    closed_sprints: HashSet<SprintId>,
    /// The versions recorded as released (E7-1, D84).
    released_versions: HashSet<VersionId>,
    /// The titles someone else gives to an issue while an edit of it is
    /// being saved, one per save (E8-4).
    retitles: Vec<(IssueId, String)>,
    /// The statuses someone else moves an issue to while a move of it is
    /// being saved, one per save (E8-4).
    moves: Vec<(IssueId, StatusId)>,
}

impl State {
    /// The instant of the last watch or unwatch of `issue` by `account`.
    fn last_watch_change(&self, issue: IssueId, account: AccountId) -> Option<Timestamp> {
        self.events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    IssueEvent::IssueWatched { .. } | IssueEvent::IssueUnwatched { .. }
                ) && event.issue_id() == issue
                    && event.actor() == account
            })
            .map(IssueEvent::occurred_at)
            .max()
    }

    /// The issue with that identifier, if it is seen (D48).
    fn seen(&self, issue: IssueId) -> Option<&Issue> {
        self.issues
            .iter()
            .find(|stored| stored.id() == issue && !self.deleted.contains(&stored.id()))
    }

    /// Whether `parent` is an issue of the project that is seen (D48).
    /// Applies the next title someone else gives to `issue`, if any.
    fn apply_retitle(&mut self, issue: IssueId) -> Result<(), StorageError> {
        let Some(next) = self.retitles.iter().position(|(id, _)| *id == issue) else {
            return Ok(());
        };
        let (_, title) = self.retitles.remove(next);
        let Some(index) = self.issues.iter().position(|stored| stored.id() == issue) else {
            return Ok(());
        };
        let stored = &self.issues[index];
        let parent = stored.parent_id().and_then(|parent| self.seen(parent));
        let labels: Vec<String> = stored.labels().iter().map(ToString::to_string).collect();
        let start_date = stored.start_date().map(|date| date.to_string());
        let due_date = stored.due_date().map(|date| date.to_string());
        let edited = stored
            .edit(
                IssueEdit {
                    title: &title,
                    description: stored.description(),
                    assignee: stored.assignee_id(),
                    priority: stored.priority(),
                    points: stored.points().map(|points| points.get()),
                    parent,
                    labels: &labels,
                    start_date: start_date.as_deref(),
                    due_date: due_date.as_deref(),
                    sprint: stored.sprint_id(),
                    version: stored.version_id(),
                    blockers: None,
                },
                stored.updated_at(),
            )
            .map_err(|violation| StorageError {
                message: format!("could not retitle an issue: {violation:?}"),
            })?;
        self.issues[index] = edited.issue;
        Ok(())
    }

    /// Applies the next move someone else makes of `issue`, if any.
    fn apply_move(&mut self, issue: IssueId) {
        let Some(next) = self.moves.iter().position(|(id, _)| *id == issue) else {
            return;
        };
        let (_, to) = self.moves.remove(next);
        let Some(index) = self.issues.iter().position(|stored| stored.id() == issue) else {
            return;
        };
        let stored = &self.issues[index];
        let status = |id| Status {
            id,
            name: String::new(),
        };
        let moved = stored
            .transition(
                &status(stored.status_id()),
                &status(to),
                Placement::Keep,
                Creation {
                    event_id: Id::NIL,
                    actor: stored.reporter_id(),
                    now: stored.updated_at(),
                },
                Id::NIL,
            )
            .and_then(|transition| transition.applied_to(stored, None));
        if let Some((moved, _)) = moved {
            self.issues[index] = moved;
        }
    }

    /// Every issue that waits for another.
    fn dependencies(&self) -> Vec<Dependency> {
        self.issues
            .iter()
            .flat_map(|issue| {
                issue.blockers().iter().map(|blocker| Dependency {
                    blocker: *blocker,
                    blocked: issue.id(),
                })
            })
            .collect()
    }

    fn parent_seen(&self, project: ProjectId, parent: Option<IssueId>) -> bool {
        parent.is_none_or(|parent| {
            self.seen(parent)
                .is_some_and(|parent| parent.project_id() == project)
        })
    }

    /// The first of `writers` that the copy knows may not write in the
    /// project (D46).
    fn not_a_writer(&self, project: ProjectId, writers: &[AccountId]) -> Option<AccountId> {
        writers
            .iter()
            .copied()
            .find(|account| self.writers.get(&(project, *account)) == Some(&false))
    }
}

/// Issue repository kept in memory, for tests. Clones share the same
/// storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryIssueRepository {
    state: Arc<Mutex<State>>,
    /// Held by a refresh of the copy of the writers from before it asks
    /// until it records, and by the saves, which take it first (D46).
    copy: Arc<futures::lock::Mutex<()>>,
}

impl InMemoryIssueRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// Seeds an already restored issue for repository contract cases that
    /// need persisted ranks which ordinary creation cannot produce quickly.
    pub fn seed_issue(&self, issue: Issue) -> Result<(), StorageError> {
        let mut state = self.state();
        if state.issues.iter().any(|stored| stored.id() == issue.id()) {
            return Err(StorageError {
                message: "an issue with that identifier is already stored".to_owned(),
            });
        }
        let next = issue.number().next().ok_or_else(|| StorageError {
            message: "the project has run out of issue numbers".to_owned(),
        })?;
        if state
            .counters
            .get(&issue.project_id())
            .is_none_or(|current| *current < next)
        {
            state.counters.insert(issue.project_id(), next);
        }
        state.issues.push(issue);
        Ok(())
    }

    /// Someone else gives the issue this title while its next edit is being
    /// saved, after it was read: that edit finds it changed.
    pub fn retitle_before_next_edit(&self, issue: IssueId, title: &str) {
        self.state().retitles.push((issue, title.to_owned()));
    }

    /// Someone else moves the issue to this status while its next move is
    /// being saved, after it was read.
    pub fn move_before_next_move(&self, issue: IssueId, status: StatusId) {
        self.state().moves.push((issue, status));
    }

    /// Whether the issue was deleted (D48).
    pub fn is_deleted(&self, issue: IssueId) -> bool {
        self.state().deleted.contains(&issue)
    }

    /// Every stored issue of the project, by number, the deleted ones too.
    pub fn issues_of(&self, project: ProjectId) -> Vec<Issue> {
        let mut issues: Vec<Issue> = self
            .state()
            .issues
            .iter()
            .filter(|issue| issue.project_id() == project)
            .cloned()
            .collect();
        issues.sort_by_key(Issue::number);
        issues
    }

    /// Every stored event, in the order they were stored.
    pub fn stored_events(&self) -> Vec<IssueEvent> {
        self.state().events.clone()
    }

    /// Every stored comment of the issue, in the order they were stored.
    pub fn comments_of(&self, issue: IssueId) -> Vec<Comment> {
        self.state()
            .comments
            .iter()
            .filter(|comment| comment.issue_id() == issue)
            .cloned()
            .collect()
    }

    /// Every stored file of the issue, in the order they were stored.
    pub fn attachments_of(&self, issue: IssueId) -> Vec<Attachment> {
        self.state()
            .attachments
            .iter()
            .map(|(attachment, _)| attachment)
            .filter(|attachment| attachment.issue_id() == issue)
            .cloned()
            .collect()
    }

    /// What the copy of the writers knows of the account in the project
    /// (D46), if anything.
    pub fn writer(&self, project: ProjectId, account: AccountId) -> Option<bool> {
        self.state().writers.get(&(project, account)).copied()
    }

    /// The identifiers of every stored event.
    pub fn stored_event_ids(&self) -> Vec<Id> {
        self.state().events.iter().map(IssueEvent::id).collect()
    }
}

impl IssueRepository for InMemoryIssueRepository {
    async fn release_sprint<G: IdGenerator + Sync>(
        &self,
        release: SprintRelease,
        ids: &G,
    ) -> Result<ReleasedSprint, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        // One lock for the record of the closing, the issues and their
        // events: one transaction (D56).
        let mut state = self.state();
        if !state.closed_sprints.insert(release.sprint) {
            return Ok(ReleasedSprint::AlreadyReleased);
        }
        // The sprint chosen was closed before this release arrived: what is
        // left goes to the backlog, never to a closed sprint (D56).
        let release = match release.move_to {
            Some(to) if state.closed_sprints.contains(&to) => release.to_backlog(),
            _ => release,
        };
        let mut events = Vec::new();
        let deleted = state.deleted.clone();
        for stored in state.issues.iter_mut() {
            if deleted.contains(&stored.id()) || !release.takes(stored) {
                continue;
            }
            let (moved, event) = release.applied_to(stored, ids.generate());
            *stored = moved;
            events.push(event);
        }
        state.events.extend(events.iter().cloned());
        Ok(ReleasedSprint::Released(events))
    }

    async fn release_version<G: IdGenerator + Sync>(
        &self,
        release: VersionRelease,
        ids: &G,
    ) -> Result<RecordedVersion, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        // One lock, one transaction, as `release_sprint` (D84).
        let mut state = self.state();
        if !state.released_versions.insert(release.version) {
            return Ok(RecordedVersion::AlreadyRecorded);
        }
        let release = match release.move_to {
            Some(to) if state.released_versions.contains(&to) => release.to_none(),
            _ => release,
        };
        let mut events = Vec::new();
        let deleted = state.deleted.clone();
        for stored in state.issues.iter_mut() {
            if deleted.contains(&stored.id()) || !release.takes(stored) {
                continue;
            }
            let (moved, event) = release.applied_to(stored, ids.generate());
            *stored = moved;
            events.push(event);
        }
        state.events.extend(events.iter().cloned());
        Ok(RecordedVersion::Recorded(events))
    }

    async fn create(
        &self,
        draft: IssueDraft,
        writers: &[AccountId],
    ) -> Result<CreateOutcome, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        // One lock for the decision, the counter, the issue and the event:
        // one transaction, never at the same time as a retirement.
        let mut state = self.state();
        let refused = state
            .retirements
            .get(&(draft.project_id(), draft.status_id()))
            .is_some_and(|decision| !decision.admits_issues());
        if refused {
            return Ok(CreateOutcome::StatusRetired);
        }
        if let Some(account) = state.not_a_writer(draft.project_id(), writers) {
            return Ok(CreateOutcome::NotAWriter(account));
        }
        if !state.parent_seen(draft.project_id(), draft.parent_id()) {
            return Ok(CreateOutcome::ParentGone);
        }
        if state.issues.iter().any(|issue| issue.id() == draft.id()) {
            return Err(StorageError {
                message: "an issue with that identifier is already stored".to_owned(),
            });
        }
        let number = state
            .counters
            .get(&draft.project_id())
            .copied()
            .unwrap_or(IssueNumber::FIRST);
        let next = number.next().ok_or_else(|| StorageError {
            message: "the project has run out of issue numbers".to_owned(),
        })?;
        // The project-wide order includes deleted issues, just like the
        // unique rank index will (D54).
        let last_rank = state
            .issues
            .iter()
            .filter(|issue| issue.project_id() == draft.project_id())
            .map(Issue::rank)
            .max();
        let rank = Rank::between(last_rank, None).map_err(|violation| StorageError {
            message: format!("could not rank a new issue: {violation:?}"),
        })?;
        state.counters.insert(draft.project_id(), next);
        let (issue, event) = draft.numbered(number, rank);
        state.issues.push(issue.clone());
        state.events.push(event.clone());
        Ok(CreateOutcome::Created(Box::new((issue, event))))
    }

    async fn list(&self, project: ProjectId) -> Result<Vec<Issue>, StorageError> {
        yield_now().await;
        // The issues and the deletions under one lock: one snapshot.
        let state = self.state();
        let mut issues: Vec<Issue> = state
            .issues
            .iter()
            .filter(|issue| issue.project_id() == project && !state.deleted.contains(&issue.id()))
            .cloned()
            .collect();
        issues.sort_by_key(Issue::number);
        Ok(issues)
    }

    async fn find(&self, issue: IssueId) -> Result<Option<Issue>, StorageError> {
        yield_now().await;
        Ok(self.state().seen(issue).cloned())
    }

    async fn edit(
        &self,
        issue: Issue,
        expected_revision: u64,
        events: &[IssueEvent],
        writers: &[AccountId],
    ) -> Result<SavedEdit, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        // One lock for the revision, the issue and its events: one
        // transaction (E4-2).
        let mut state = self.state();
        state.apply_retitle(issue.id())?;
        let Some(stored) = state.seen(issue.id()) else {
            return Ok(SavedEdit::Stale);
        };
        if stored.revision() != expected_revision {
            return Ok(SavedEdit::Stale);
        }
        let before = stored.sprint_id();
        let version_before = stored.version_id();
        let blocked_before = stored.blockers().to_vec();
        if let Some(account) = state.not_a_writer(issue.project_id(), writers) {
            return Ok(SavedEdit::NotAWriter(account));
        }
        if !state.parent_seen(issue.project_id(), issue.parent_id()) {
            return Ok(SavedEdit::ParentGone);
        }
        // A sprint the issue goes to now, whose closing is recorded (D56).
        if let Some(sprint) = issue.sprint_id()
            && before != Some(sprint)
            && state.closed_sprints.contains(&sprint)
        {
            return Ok(SavedEdit::SprintClosed);
        }
        // The same for a version already released (D84).
        if let Some(version) = issue.version_id()
            && version_before != Some(version)
            && state.released_versions.contains(&version)
        {
            return Ok(SavedEdit::VersionReleased);
        }
        // Under the same lock: no other edit closes the circle meanwhile,
        // and no blocker is deleted (D78).
        if blocked_before != issue.blockers() {
            if issue
                .blockers()
                .iter()
                .any(|blocker| !state.parent_seen(issue.project_id(), Some(*blocker)))
            {
                return Ok(SavedEdit::BlockerGone);
            }
            if waits_in_circle(issue.id(), issue.blockers(), &state.dependencies()) {
                return Ok(SavedEdit::BlockedInCircle);
            }
        }
        let Some(stored) = state
            .issues
            .iter_mut()
            .find(|stored| stored.id() == issue.id())
        else {
            return Ok(SavedEdit::Stale);
        };
        *stored = issue.clone();
        state.events.extend(events.iter().cloned());
        Ok(SavedEdit::Saved(Box::new(issue)))
    }

    async fn transition(
        &self,
        transition: IssueTransition,
        writers: &[AccountId],
    ) -> Result<SavedTransition, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        // One lock for the decision, the status of the issue, the issue and
        // its event: one transaction, never at the same time as a
        // retirement (D47).
        let mut state = self.state();
        state.apply_move(transition.issue_id());
        let project = transition.project_id();
        let refused = transition.changes_status()
            && state
                .retirements
                .get(&(project, transition.to_status_id()))
                .is_some_and(|decision| !decision.admits_issues());
        if refused {
            return Ok(SavedTransition::StatusRetired);
        }
        // Found by its identifier alone, as the two SQL adapters do.
        let Some(index) = state.issues.iter().position(|stored| {
            stored.id() == transition.issue_id() && !state.deleted.contains(&stored.id())
        }) else {
            return Ok(SavedTransition::Stale);
        };
        if state.issues[index].status_id() != transition.from_status_id() {
            // Someone moved it meanwhile: answered before the neighbour is
            // looked at, as the SQL adapters do (D47, D54).
            return Ok(SavedTransition::Stale);
        }
        let rank = match *transition.placement() {
            Placement::Keep => None,
            placement @ (Placement::After(neighbour_id) | Placement::Before(neighbour_id)) => {
                let stored = &state.issues[index];
                let Some(neighbour) = state.issues.iter().find(|candidate| {
                    candidate.id() == neighbour_id
                        && candidate.project_id() == project
                        && !state.deleted.contains(&candidate.id())
                        && transition.admits_neighbour(
                            stored,
                            &NeighbourFacts {
                                id: candidate.id(),
                                issue_type: candidate.issue_type(),
                                status: candidate.status_id(),
                                sprint: candidate.sprint_id(),
                            },
                        )
                }) else {
                    return Ok(SavedTransition::Stale);
                };
                // Ranks are unique project-wide, so the adjacent rank is
                // searched across all issues, including deleted ones.
                let adjacent = match placement {
                    Placement::After(_) => state
                        .issues
                        .iter()
                        .filter(|candidate| {
                            candidate.project_id() == project
                                && candidate.id() != transition.issue_id()
                                && candidate.rank() > neighbour.rank()
                        })
                        .map(Issue::rank)
                        .min(),
                    Placement::Before(_) => state
                        .issues
                        .iter()
                        .filter(|candidate| {
                            candidate.project_id() == project
                                && candidate.id() != transition.issue_id()
                                && candidate.rank() < neighbour.rank()
                        })
                        .map(Issue::rank)
                        .max(),
                    Placement::Keep => None,
                };
                Some(match rank_for(&placement, neighbour.rank(), adjacent) {
                    Ok(rank) => rank,
                    Err(RankViolation::Exhausted) => return Ok(SavedTransition::RankExhausted),
                    Err(violation) => {
                        return Err(StorageError {
                            message: format!("could not rank an issue: {violation:?}"),
                        });
                    }
                })
            }
        };
        let Some((moved, events)) = transition.applied_to(&state.issues[index], rank) else {
            return Ok(SavedTransition::Stale);
        };
        if let Some(account) = state.not_a_writer(project, writers) {
            return Ok(SavedTransition::NotAWriter(account));
        }
        state.issues[index] = moved.clone();
        state.events.extend(events.iter().cloned());
        Ok(SavedTransition::Moved(Box::new((moved, events))))
    }

    async fn delete(
        &self,
        deletion: IssueDeletion,
        writers: &[AccountId],
    ) -> Result<SavedDeletion, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        // One lock for the issue, its children, the mark and the event: one
        // transaction, never at the same time as a creation (D48).
        let mut state = self.state();
        let issue = deletion.issue_id();
        if state
            .seen(issue)
            .is_none_or(|stored| stored.project_id() != deletion.project_id())
        {
            return Ok(SavedDeletion::Gone);
        }
        let children: Vec<IssueId> = state
            .issues
            .iter()
            .filter(|child| {
                child.parent_id() == Some(issue) && !state.deleted.contains(&child.id())
            })
            .map(Issue::id)
            .collect();
        let Some(deleted) = deletion.with_children(&children) else {
            return Ok(SavedDeletion::HasChildren);
        };
        if let Some(account) = state.not_a_writer(deletion.project_id(), writers) {
            return Ok(SavedDeletion::NotAWriter(account));
        }
        let (gone, events): (Vec<IssueId>, Vec<IssueEvent>) = deleted.into_iter().unzip();
        state.deleted.extend(gone.iter().copied());
        // They no longer block any other, nor are blocked (D78).
        for stored in &mut state.issues {
            let left = stored
                .blockers()
                .iter()
                .copied()
                .filter(|blocker| !gone.contains(blocker) && !gone.contains(&stored.id()))
                .collect();
            *stored = stored.clone().with_blockers(Blockers::restore(left));
        }
        state.events.extend(events.iter().cloned());
        Ok(SavedDeletion::Deleted(events))
    }

    async fn refresh_writer<W: ProjectWriters + Sync>(
        &self,
        project: ProjectId,
        account: AccountId,
        writers: &W,
    ) -> Result<bool, StorageError> {
        // Held from before asking until the answer is recorded: refreshes
        // never overlap, and no save runs meanwhile.
        let _copy = self.copy.lock().await;
        let may_write = writers.may_write(project, account).await?;
        yield_now().await;
        self.state().writers.insert((project, account), may_write);
        Ok(may_write)
    }

    async fn retire(
        &self,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
    ) -> Result<RetireAnswer, StorageError> {
        yield_now().await;
        // Counting and deciding under one lock: one atomic operation.
        let mut state = self.state();
        if let Some(answer) = state
            .retirements
            .get(&(project, status))
            .and_then(|decision| decision.settles(mark))
        {
            return Ok(answer);
        }
        let issues = state
            .issues
            .iter()
            .filter(|issue| {
                issue.project_id() == project
                    && issue.status_id() == status
                    && !state.deleted.contains(&issue.id())
            })
            .count() as u64;
        let decision = StatusRetirement::decide(project, status, mark, issues);
        let answer = decision.decision().into();
        state.retirements.insert((project, status), decision);
        Ok(answer)
    }

    async fn find_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<Option<StatusRetirement>, StorageError> {
        yield_now().await;
        Ok(self.state().retirements.get(&(project, status)).cloned())
    }

    async fn add_comment(
        &self,
        comment: Comment,
        event: IssueEvent,
        writers: &[AccountId],
    ) -> Result<SavedComment, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        // One lock for the issue, the comment and the event: one
        // transaction, never at the same time as a deletion (D48).
        let mut state = self.state();
        if state.seen(comment.issue_id()).is_none() {
            return Ok(SavedComment::IssueGone);
        }
        let project = event.project_id();
        if let Some(account) = state.not_a_writer(project, writers) {
            return Ok(SavedComment::NotAWriter(account));
        }
        if state
            .comments
            .iter()
            .any(|stored| stored.id() == comment.id())
        {
            return Err(StorageError {
                message: "a comment with that identifier is already stored".to_owned(),
            });
        }
        state.comments.push(comment.clone());
        state.events.push(event.clone());
        Ok(SavedComment::Saved(Box::new((comment, event))))
    }

    async fn list_comments(&self, issue: IssueId) -> Result<Option<Vec<Comment>>, StorageError> {
        yield_now().await;
        // One snapshot for the issue and its comments.
        let state = self.state();
        if state.seen(issue).is_none() {
            return Ok(None);
        }
        let mut comments: Vec<Comment> = state
            .comments
            .iter()
            .filter(|comment| comment.issue_id() == issue)
            .cloned()
            .collect();
        comments.sort_by(|one, other| {
            one.created_at()
                .cmp(&other.created_at())
                .then_with(|| one.id().as_id().cmp(&other.id().as_id()))
        });
        Ok(Some(comments))
    }

    async fn add_attachment(
        &self,
        attachment: Attachment,
        content: &[u8],
        event: IssueEvent,
        writers: &[AccountId],
        room: Option<u64>,
    ) -> Result<SavedAttachment, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        // One lock for the issue, the count, the file and the event.
        let mut state = self.state();
        let issue = attachment.issue_id();
        if state.seen(issue).is_none() {
            return Ok(SavedAttachment::IssueGone);
        }
        if let Some(account) = state.not_a_writer(event.project_id(), writers) {
            return Ok(SavedAttachment::NotAWriter(account));
        }
        let stored = state
            .attachments
            .iter()
            .filter(|(stored, _)| stored.issue_id() == issue)
            .count();
        if stored >= MAX_ATTACHMENTS {
            return Ok(SavedAttachment::TooMany);
        }
        if let Some(room) = room {
            // Those of deleted issues too: they are still stored.
            let weight: u64 = state
                .attachments
                .iter()
                .filter(|(stored, _)| {
                    state.issues.iter().any(|issue| {
                        issue.id() == stored.issue_id()
                            && issue.organization_id() == event.organization_id()
                    })
                })
                .map(|(stored, _)| stored.size())
                .sum();
            if weight.saturating_add(attachment.size()) > room {
                return Ok(SavedAttachment::OrganizationFull);
            }
        }
        state
            .attachments
            .push((attachment.clone(), content.to_vec()));
        state.events.push(event.clone());
        Ok(SavedAttachment::Saved(Box::new((attachment, event))))
    }

    async fn list_attachments(
        &self,
        issue: IssueId,
    ) -> Result<Option<Vec<Attachment>>, StorageError> {
        yield_now().await;
        if self.state().seen(issue).is_none() {
            return Ok(None);
        }
        let mut attachments = self.attachments_of(issue);
        attachments.sort_by_key(|attachment| (attachment.created_at(), attachment.id()));
        Ok(Some(attachments))
    }

    async fn read_attachment(
        &self,
        issue: IssueId,
        attachment: AttachmentId,
    ) -> Result<Option<(Attachment, Vec<u8>)>, StorageError> {
        yield_now().await;
        let state = self.state();
        if state.seen(issue).is_none() {
            return Ok(None);
        }
        Ok(state
            .attachments
            .iter()
            .find(|(stored, _)| stored.id() == attachment && stored.issue_id() == issue)
            .cloned())
    }

    async fn remove_attachment(
        &self,
        attachment: AttachmentId,
        event: IssueEvent,
        writers: &[AccountId],
    ) -> Result<RemovedAttachment, StorageError> {
        let _copy = self.copy.lock().await;
        yield_now().await;
        let mut state = self.state();
        let issue = event.issue_id();
        let Some(place) = state
            .attachments
            .iter()
            .position(|(stored, _)| stored.id() == attachment && stored.issue_id() == issue)
            .filter(|_| state.seen(issue).is_some())
        else {
            return Ok(RemovedAttachment::Gone);
        };
        if let Some(account) = state.not_a_writer(event.project_id(), writers) {
            return Ok(RemovedAttachment::NotAWriter(account));
        }
        state.attachments.remove(place);
        state.events.push(event.clone());
        Ok(RemovedAttachment::Removed(Box::new(event)))
    }

    async fn watch(&self, watcher: Watcher, event: IssueEvent) -> Result<SavedWatch, StorageError> {
        yield_now().await;
        // One lock for visibility, preference and event: a watch never wins
        // after deletion (D48, D50).
        let mut state = self.state();
        if state
            .seen(watcher.issue_id())
            .is_none_or(|found| found.project_id() != event.project_id())
        {
            return Ok(SavedWatch::IssueGone);
        }
        if state.watchers.iter().any(|stored| {
            stored.issue_id() == watcher.issue_id() && stored.account_id() == watcher.account_id()
        }) {
            return Ok(SavedWatch::AlreadyWatching);
        }
        // Never the instant of the last change of this pair (D50).
        let event = event
            .occurring_after(state.last_watch_change(watcher.issue_id(), watcher.account_id()));
        state.watchers.push(Watcher::new(
            watcher.issue_id(),
            watcher.account_id(),
            event.occurred_at(),
        ));
        state.events.push(event.clone());
        Ok(SavedWatch::Watched(Box::new(event)))
    }

    async fn unwatch(
        &self,
        issue: IssueId,
        account: AccountId,
        event: IssueEvent,
    ) -> Result<SavedUnwatch, StorageError> {
        yield_now().await;
        // One lock for visibility, preference and event: an unwatch never
        // wins after deletion (D48, D50).
        let mut state = self.state();
        if state
            .seen(issue)
            .is_none_or(|found| found.project_id() != event.project_id())
        {
            return Ok(SavedUnwatch::IssueGone);
        }
        let Some(index) = state
            .watchers
            .iter()
            .position(|stored| stored.issue_id() == issue && stored.account_id() == account)
        else {
            return Ok(SavedUnwatch::NotWatching);
        };
        state.watchers.remove(index);
        // Never the instant of the last change of this pair (D50).
        let event = event.occurring_after(state.last_watch_change(issue, account));
        state.events.push(event.clone());
        Ok(SavedUnwatch::Unwatched(Box::new(event)))
    }

    async fn list_watchers(&self, issue: IssueId) -> Result<Option<Vec<Watcher>>, StorageError> {
        yield_now().await;
        let state = self.state();
        if state.seen(issue).is_none() {
            return Ok(None);
        }
        let mut watchers: Vec<Watcher> = state
            .watchers
            .iter()
            .copied()
            .filter(|watcher| watcher.issue_id() == issue)
            .collect();
        watchers.sort_by(|one, other| {
            one.since()
                .cmp(&other.since())
                .then_with(|| one.account_id().cmp(&other.account_id()))
        });
        Ok(Some(watchers))
    }

    async fn history(
        &self,
        issue: IssueId,
        after: Option<Id>,
        limit: usize,
    ) -> Result<Option<Vec<IssueEvent>>, StorageError> {
        yield_now().await;
        let state = self.state();
        if state.seen(issue).is_none() {
            return Ok(None);
        }
        let mut events: Vec<IssueEvent> = state
            .events
            .iter()
            .filter(|event| event.issue_id() == issue && event.belongs_to_history())
            .cloned()
            .collect();
        events.sort_by_key(|event| (event.occurred_at(), event.id()));
        // Keyset: what comes after the cursor event; an unknown cursor
        // gives nothing, as in SQL.
        let start = match after {
            None => 0,
            Some(cursor) => match events.iter().position(|event| event.id() == cursor) {
                Some(index) => index + 1,
                None => events.len(),
            },
        };
        Ok(Some(events.into_iter().skip(start).take(limit).collect()))
    }
}
