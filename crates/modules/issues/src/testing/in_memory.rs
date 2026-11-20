use std::collections::HashMap;
use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Poll;

use ceiba_kernel::Id;

use ceiba_kernel::Timestamp;

use crate::application::ports::{CreateOutcome, IssueRepository, ReserveOutcome, StorageError};
use crate::domain::{
    Issue, IssueDraft, IssueEvent, IssueId, IssueNumber, ProjectId, ReservationId, StatusId,
    StatusRetirement,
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
    /// The marks of the statuses being removed, or removed (D41).
    retirements: HashMap<(ProjectId, StatusId), StatusRetirement>,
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

    /// The identifiers of every stored event.
    pub fn stored_event_ids(&self) -> Vec<Id> {
        self.state().events.iter().map(IssueEvent::id).collect()
    }
}

impl IssueRepository for InMemoryIssueRepository {
    async fn create(
        &self,
        draft: IssueDraft,
        read_at: Timestamp,
    ) -> Result<CreateOutcome, StorageError> {
        yield_now().await;
        // One lock for the mark, the counter, the issue and the event: one
        // transaction, never at the same time as a reservation.
        let mut state = self.state();
        let refused = state
            .retirements
            .get(&(draft.project_id(), draft.status_id()))
            .is_some_and(|mark| mark.refuses(read_at));
        if refused {
            return Ok(CreateOutcome::StatusRetired);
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

    async fn find(&self, issue: IssueId) -> Result<Option<Issue>, StorageError> {
        yield_now().await;
        Ok(self
            .state()
            .issues
            .iter()
            .find(|stored| stored.id() == issue)
            .cloned())
    }

    async fn reserve_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
        reservation: ReservationId,
        now: Timestamp,
    ) -> Result<ReserveOutcome, StorageError> {
        yield_now().await;
        // Counting and marking under one lock: one atomic operation.
        let mut state = self.state();
        let has_issues = state
            .issues
            .iter()
            .any(|issue| issue.project_id() == project && issue.status_id() == status);
        if has_issues {
            return Ok(ReserveOutcome::HasIssues);
        }
        let outcome = match state.retirements.get_mut(&(project, status)) {
            Some(mark) => match mark.reserve(reservation, now) {
                Ok(reserved) => ReserveOutcome::Reserved(reserved),
                Err(refusal) => ReserveOutcome::Refused(refusal),
            },
            None => {
                let (mark, reserved) =
                    StatusRetirement::reserved(project, status, reservation, now);
                state.retirements.insert((project, status), mark);
                ReserveOutcome::Reserved(reserved)
            }
        };
        Ok(outcome)
    }

    async fn release_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
        reservation: ReservationId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        yield_now().await;
        if let Some(mark) = self.state().retirements.get_mut(&(project, status)) {
            mark.release(reservation, now);
        }
        Ok(())
    }

    async fn confirm_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<(), StorageError> {
        yield_now().await;
        self.state()
            .retirements
            .entry((project, status))
            .or_insert_with(|| StatusRetirement::retired(project, status))
            .confirm();
        Ok(())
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
