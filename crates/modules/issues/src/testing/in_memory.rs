use std::collections::HashMap;
use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Poll;

use ceiba_kernel::Id;

use crate::application::ports::{IssueRepository, StorageError};
use crate::domain::{Issue, IssueDraft, IssueEvent, IssueId, IssueNumber, ProjectId};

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
    async fn create(&self, draft: IssueDraft) -> Result<(Issue, IssueEvent), StorageError> {
        yield_now().await;
        // One lock for the counter, the issue and the event: one
        // transaction.
        let mut state = self.state();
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
        Ok((issue, event))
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
}
