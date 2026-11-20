//! Retiring a status of the workflow (D42). The workflow module asks for it
//! after marking the status as retiring, through its own port, which the
//! composition root implements with this use case. It does not authorize:
//! whoever calls it already checked that the actor may configure the
//! workflow, as with `FindInitialStatus`.

use super::ports::{IssueRepository, StorageError};
use crate::domain::{ProjectId, RetireAnswer, RetirementMark, StatusId};

/// Use case: retire a status of a project for a mark if it has no issues,
/// counting them and deciding in one atomic operation (D42). The decision
/// of a mark is final: asking again answers the same.
pub struct RetireStatus<'a, R> {
    issues: &'a R,
}

impl<'a, R> RetireStatus<'a, R>
where
    R: IssueRepository,
{
    pub fn new(issues: &'a R) -> Self {
        Self { issues }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
    ) -> Result<RetireAnswer, StorageError> {
        self.issues.retire(project, status, mark).await
    }
}
