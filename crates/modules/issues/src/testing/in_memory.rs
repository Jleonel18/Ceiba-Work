use std::collections::HashMap;
use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Poll;

use ceiba_kernel::Id;

use crate::application::ports::{
    CreateOutcome, IssueRepository, SavedEdit, StorageError, WriterObservation,
};
use crate::domain::{
    AccountId, Issue, IssueDraft, IssueEvent, IssueId, IssueNumber, ProjectId, RetireAnswer,
    RetirementMark, StatusId, StatusRetirement,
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
    /// it knows of may write in it, and the number of the question.
    writers: HashMap<(ProjectId, AccountId), (bool, WriterObservation)>,
    /// The number of the last question about the copy of the writers.
    observations: u64,
}

impl State {
    /// The first of `writers` that the copy knows may not write in the
    /// project (D46).
    fn not_a_writer(&self, project: ProjectId, writers: &[AccountId]) -> Option<AccountId> {
        writers.iter().copied().find(|account| {
            self.writers
                .get(&(project, *account))
                .is_some_and(|(may_write, _)| !may_write)
        })
    }
}

/// Issue repository kept in memory, for tests. Clones share the same
/// storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryIssueRepository {
    state: Arc<Mutex<State>>,
}

impl InMemoryIssueRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// Every stored issue of the project, by number.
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

    /// What the copy of the writers knows of the account in the project
    /// (D46), if anything.
    pub fn writer(&self, project: ProjectId, account: AccountId) -> Option<bool> {
        self.state()
            .writers
            .get(&(project, account))
            .map(|(may_write, _)| *may_write)
    }

    /// The identifiers of every stored event.
    pub fn stored_event_ids(&self) -> Vec<Id> {
        self.state().events.iter().map(IssueEvent::id).collect()
    }
}

impl IssueRepository for InMemoryIssueRepository {
    async fn create(
        &self,
        draft: IssueDraft,
        writers: &[AccountId],
    ) -> Result<CreateOutcome, StorageError> {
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
        state.counters.insert(draft.project_id(), next);
        let (issue, event) = draft.numbered(number);
        state.issues.push(issue.clone());
        state.events.push(event.clone());
        Ok(CreateOutcome::Created(Box::new((issue, event))))
    }

    async fn list(&self, project: ProjectId) -> Result<Vec<Issue>, StorageError> {
        yield_now().await;
        Ok(self.issues_of(project))
    }

    async fn find(&self, issue: IssueId) -> Result<Option<Issue>, StorageError> {
        yield_now().await;
        Ok(self
            .state()
            .issues
            .iter()
            .find(|stored| stored.id() == issue)
            .cloned())
    }

    async fn edit(
        &self,
        issue: Issue,
        expected_revision: u64,
        events: &[IssueEvent],
        writers: &[AccountId],
    ) -> Result<SavedEdit, StorageError> {
        yield_now().await;
        // One lock for the revision, the issue and its events: one
        // transaction (E4-2).
        let mut state = self.state();
        let Some(stored) = state
            .issues
            .iter_mut()
            .find(|stored| stored.id() == issue.id())
        else {
            return Ok(SavedEdit::Stale);
        };
        if stored.revision() != expected_revision {
            return Ok(SavedEdit::Stale);
        }
        if let Some(account) = state.not_a_writer(issue.project_id(), writers) {
            return Ok(SavedEdit::NotAWriter(account));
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

    async fn record_writer(
        &self,
        project: ProjectId,
        account: AccountId,
        may_write: bool,
        observation: WriterObservation,
    ) -> Result<(), StorageError> {
        yield_now().await;
        // Under the same lock as the saves: never at the same time as one.
        let mut state = self.state();
        let known = state.writers.get(&(project, account));
        if known.is_none_or(|(_, known)| *known < observation) {
            state
                .writers
                .insert((project, account), (may_write, observation));
        }
        Ok(())
    }

    async fn observe_writer(&self) -> Result<WriterObservation, StorageError> {
        yield_now().await;
        let mut state = self.state();
        state.observations += 1;
        Ok(WriterObservation::new(state.observations))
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
            .filter(|issue| issue.project_id() == project && issue.status_id() == status)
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
}
