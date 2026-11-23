//! The copy of the writers of each project (D46): what the issues module
//! knows, in its own store, about who may write in the issues of a project.
//! The saves of creating and editing look at it in their transaction, so
//! that someone who lost the right to write while their change was under
//! way is not saved once the copy knows it.

use super::ports::{
    IssueAction, IssueRepository, ProjectAccess, ProjectPermission, ProjectWriters, StorageError,
};
use crate::domain::{AccountId, OrganizationId, ProjectId};

/// Use case: records what the projects module answers now about whether
/// the account may write in the issues of the project. The reaction to the
/// membership events of projects runs it; it reads the current answer and
/// not the event, so the order in which the events arrive does not matter
/// and repeating it changes nothing (D29). The question and the record run
/// with the copy of the project held alone
/// ([`IssueRepository::refresh_writer`]), so an answer read earlier never
/// replaces one read later.
pub struct RecordWriter<'a, R, W> {
    issues: &'a R,
    writers: &'a W,
}

impl<'a, R, W> RecordWriter<'a, R, W>
where
    R: IssueRepository,
    W: ProjectWriters + Sync,
{
    pub fn new(issues: &'a R, writers: &'a W) -> Self {
        Self { issues, writers }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<(), StorageError> {
        self.issues
            .refresh_writer(project, account, self.writers)
            .await?;
        Ok(())
    }
}

/// The question of [`may_write_now`]: what projects answers to the
/// account about writing in the project, in its organization.
struct AccessWriters<'a, A> {
    access: &'a A,
    organization: OrganizationId,
}

impl<A> ProjectWriters for AccessWriters<'_, A>
where
    A: ProjectAccess + Sync,
{
    async fn may_write(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<bool, StorageError> {
        Ok(matches!(
            self.access
                .permission(account, self.organization, project, IssueAction::Write)
                .await?,
            ProjectPermission::Allowed { .. }
        ))
    }
}

/// When the copy refused `account` in a save, asks projects again (D46).
/// If the account may write now, the copy was out of date (a reaction
/// stored out of order, or an account reactivated): it is corrected and
/// the answer is `true`, so the save is tried once more. If it may not,
/// the copy keeps saying so and the answer is `false`. Either way the copy
/// learns what projects answers now, with the copy of the project held
/// alone like any refresh.
pub(crate) async fn may_write_now<R, A>(
    issues: &R,
    access: &A,
    account: AccountId,
    organization: OrganizationId,
    project: ProjectId,
) -> Result<bool, StorageError>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
{
    issues
        .refresh_writer(
            project,
            account,
            &AccessWriters {
                access,
                organization,
            },
        )
        .await
}
