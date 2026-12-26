//! Where an import writes, kept in memory for tests. It refuses what the
//! issues module would, as far as the scenarios need.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ceiba_kernel::{IdGenerator, SystemClock, UuidV7Generator};

use crate::application::ports::{CreateOutcome, CreateStatusOutcome, ImportTarget, StorageError};
use crate::domain::{
    AccountId, ImportContext, IssueId, IssueToImport, IssueType, Named, OrganizationId, ProjectId,
    RowProblem, StatusGroup, StatusId,
};

/// An issue an import created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedIssue {
    pub id: IssueId,
    pub issue: IssueToImport,
    pub parent: Option<IssueId>,
}

/// A status an import created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedStatus {
    pub id: StatusId,
    pub name: String,
    pub group: StatusGroup,
}

#[derive(Debug, Default)]
struct Target {
    context: ImportContext,
    issues: Vec<CreatedIssue>,
    statuses: Vec<CreatedStatus>,
    refusals: HashMap<String, RowProblem>,
    later_refusals: HashMap<String, RowProblem>,
    failures: Vec<String>,
}

/// Clones share what they hold.
#[derive(Debug, Clone, Default)]
pub struct InMemoryImportTarget {
    target: Arc<Mutex<Target>>,
}

impl InMemoryImportTarget {
    pub fn new() -> Self {
        Self::default()
    }

    fn locked(&self) -> MutexGuard<'_, Target> {
        self.target.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces what the project has.
    pub fn put(&self, context: ImportContext) {
        self.locked().context = context;
    }

    /// Refuses creating the issue with that title, as a rule that only the
    /// creation sees.
    pub fn refuse(&self, title: &str, problem: RowProblem) {
        self.locked().refusals.insert(title.to_owned(), problem);
    }

    /// Creates the issue with that title and refuses a step after it.
    pub fn refuse_later(&self, title: &str, problem: RowProblem) {
        let mut target = self.locked();
        target.later_refusals.insert(title.to_owned(), problem);
    }

    /// Fails as a storage would when asked to create that title.
    pub fn fail_at(&self, title: &str) {
        self.locked().failures.push(title.to_owned());
    }

    pub fn issues(&self) -> Vec<CreatedIssue> {
        self.locked().issues.clone()
    }

    pub fn statuses(&self) -> Vec<CreatedStatus> {
        self.locked().statuses.clone()
    }
}

fn new_id() -> ceiba_kernel::Id {
    UuidV7Generator::new(SystemClock).generate()
}

impl ImportTarget for InMemoryImportTarget {
    async fn context(
        &self,
        _actor: AccountId,
        _organization: OrganizationId,
        _project: ProjectId,
    ) -> Result<ImportContext, StorageError> {
        Ok(self.locked().context.clone())
    }

    fn check(&self, issue: &IssueToImport, parent: Option<IssueType>) -> Option<RowProblem> {
        let title = issue.title.trim();
        if title.is_empty() {
            return Some(RowProblem::TitleMissing);
        }
        if title.chars().count() > 255 {
            return Some(RowProblem::TitleTooLong);
        }
        let fits = match (issue.issue_type, parent) {
            (IssueType::Subtask, None) => return Some(RowProblem::ParentMissing),
            (IssueType::Subtask, Some(parent)) => {
                !matches!(parent, IssueType::Epic | IssueType::Subtask)
            }
            (IssueType::Epic, parent) => parent.is_none(),
            (_, parent) => parent.is_none_or(|parent| parent == IssueType::Epic),
        };
        if !fits {
            return Some(RowProblem::ParentNotAllowed);
        }
        if issue.issue_type == IssueType::Epic && issue.points.is_some() {
            return Some(RowProblem::PointsNotAllowed);
        }
        if issue
            .start
            .zip(issue.due)
            .is_some_and(|(start, due)| start > due)
        {
            return Some(RowProblem::StartAfterDue);
        }
        if issue.labels.len() > 10 || issue.labels.iter().any(|label| label.chars().count() > 32) {
            return Some(RowProblem::InvalidLabels);
        }
        None
    }

    fn check_status(&self, name: &str) -> Option<RowProblem> {
        (name.chars().count() > 40).then_some(RowProblem::InvalidStatus)
    }

    async fn create(
        &self,
        _actor: AccountId,
        _organization: OrganizationId,
        _project: ProjectId,
        issue: &IssueToImport,
        parent: Option<IssueId>,
    ) -> Result<CreateOutcome, StorageError> {
        let mut target = self.locked();
        if target.failures.contains(&issue.title) {
            return Err(StorageError {
                message: "the storage is not available".to_owned(),
            });
        }
        if let Some(problem) = target.refusals.get(&issue.title) {
            return Ok(CreateOutcome::Refused(*problem));
        }
        let id = IssueId::new(new_id());
        target.issues.push(CreatedIssue {
            id,
            issue: issue.clone(),
            parent,
        });
        let problem = target.later_refusals.get(&issue.title).copied();
        Ok(CreateOutcome::Created { id, problem })
    }

    async fn create_status(
        &self,
        _actor: AccountId,
        _organization: OrganizationId,
        _project: ProjectId,
        name: &str,
        group: StatusGroup,
    ) -> Result<CreateStatusOutcome, StorageError> {
        let mut target = self.locked();
        let id = StatusId::new(new_id());
        target.statuses.push(CreatedStatus {
            id,
            name: name.to_owned(),
            group,
        });
        target.context.statuses.push(Named {
            id,
            name: name.to_owned(),
        });
        Ok(CreateStatusOutcome::Created(id))
    }
}
