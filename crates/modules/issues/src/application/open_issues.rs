use super::ports::{DoneStatuses, IssueRepository, StorageError};
use crate::domain::{ProjectId, VersionId};

/// Query use case for the planning module (E2-6, D86): whether releasing a
/// version would leave open issues behind, those `VersionRelease` moves. It
/// has no actor: planning authorizes whoever releases.
pub struct VersionOpenIssues<'a, R, D> {
    issues: &'a R,
    done: &'a D,
}

impl<'a, R, D> VersionOpenIssues<'a, R, D>
where
    R: IssueRepository,
    D: DoneStatuses,
{
    pub fn new(issues: &'a R, done: &'a D) -> Self {
        Self { issues, done }
    }

    pub async fn any(&self, project: ProjectId, version: VersionId) -> Result<bool, StorageError> {
        let done = self.done.of(project).await?;
        let issues = self.issues.list(project).await?;
        Ok(issues
            .iter()
            .any(|issue| issue.version_id() == Some(version) && !done.contains(&issue.status_id())))
    }
}
