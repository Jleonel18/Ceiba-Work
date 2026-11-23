//! The copy of the writers of each project (D46): what the issues module
//! knows, in its own store, about who may write in the issues of a project.
//! The saves of creating and editing look at it in their transaction, so
//! that someone who lost the right to write while their change was under
//! way is not saved once the copy knows it.

use ceiba_kernel::Clock;

use super::ports::{
    IssueAction, IssueRepository, ProjectAccess, ProjectPermission, ProjectWriters, StorageError,
};
use crate::domain::{AccountId, OrganizationId, ProjectId};

/// Use case: records what the projects module answers now about whether
/// the account may write in the issues of the project. The reaction to the
/// membership events of projects runs it; it reads the current answer and
/// not the event, so the order in which the events arrive does not matter
/// and repeating it changes nothing (D29). The answer is stamped with the
/// instant before asking, so an answer read earlier never replaces one read
/// later, whatever order the two are stored in.
pub struct RecordWriter<'a, R, W, C> {
    issues: &'a R,
    writers: &'a W,
    clock: &'a C,
}

impl<'a, R, W, C> RecordWriter<'a, R, W, C>
where
    R: IssueRepository,
    W: ProjectWriters,
    C: Clock,
{
    pub fn new(issues: &'a R, writers: &'a W, clock: &'a C) -> Self {
        Self {
            issues,
            writers,
            clock,
        }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<(), StorageError> {
        let observed_at = self.clock.now();
        let may_write = self.writers.may_write(project, account).await?;
        self.issues
            .record_writer(project, account, may_write, observed_at)
            .await
    }
}

/// When the copy refused `account` in a save, asks projects again (D46).
/// If the account may write now, the copy was out of date (a reaction
/// stored out of order, or an account reactivated): it is corrected and
/// the answer is `true`, so the save is tried once more. If it may not,
/// the copy keeps saying so and the answer is `false`. Either way the copy
/// learns what projects answers now.
pub(crate) async fn may_write_now<R, A, C>(
    issues: &R,
    access: &A,
    clock: &C,
    account: AccountId,
    organization: OrganizationId,
    project: ProjectId,
) -> Result<bool, StorageError>
where
    R: IssueRepository,
    A: ProjectAccess,
    C: Clock,
{
    let observed_at = clock.now();
    let may_write = matches!(
        access
            .permission(account, organization, project, IssueAction::Write)
            .await?,
        ProjectPermission::Allowed { .. }
    );
    issues
        .record_writer(project, account, may_write, observed_at)
        .await?;
    Ok(may_write)
}
