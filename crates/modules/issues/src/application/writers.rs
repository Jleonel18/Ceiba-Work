//! The copy of the writers of each project (D46): what the issues module
//! knows, in its own store, about who may write in the issues of a project.
//! The saves of creating and editing look at it in their transaction, so
//! that someone who lost the right to write while their change was under
//! way is not saved once the copy knows it.

use super::ports::{IssueRepository, ProjectWriters, StorageError};
use crate::domain::{AccountId, ProjectId};

/// Use case: records what the projects module answers now about whether
/// the account may write in the issues of the project. The reaction to the
/// membership events of projects runs it; it reads the current answer and
/// not the event, so the order in which the events arrive does not matter
/// and repeating it changes nothing (D29).
pub struct RecordWriter<'a, R, W> {
    issues: &'a R,
    writers: &'a W,
}

impl<'a, R, W> RecordWriter<'a, R, W>
where
    R: IssueRepository,
    W: ProjectWriters,
{
    pub fn new(issues: &'a R, writers: &'a W) -> Self {
        Self { issues, writers }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<(), StorageError> {
        let may_write = self.writers.may_write(project, account).await?;
        self.issues.record_writer(project, account, may_write).await
    }
}
