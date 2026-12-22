use super::ports::{IssueRepository, StorageError};
use crate::domain::{AccountId, CommentId, IssueId, OrganizationId, ProjectId};

/// Which text of the issue is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueText {
    None,
    Description,
    Comment(CommentId),
}

/// What an issue is now, for whoever reacts to its events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueDescription {
    pub number: u32,
    pub title: String,
    pub assignee: Option<AccountId>,
    pub watchers: Vec<AccountId>,
    /// `None` too if there is no such text.
    pub text: Option<String>,
}

/// Query use case for the plugins (E9-1, D72): what an issue is, with who
/// watches it and one of its texts, which the events do not carry (D40,
/// D49). It has no actor: it is not a person's request but the reaction to
/// an event, and whoever shows the answer to someone asks first whether
/// they may see the project. `None` when the issue is not seen any more.
pub struct DescribeIssue<'a, R> {
    issues: &'a R,
}

impl<'a, R: IssueRepository> DescribeIssue<'a, R> {
    pub fn new(issues: &'a R) -> Self {
        Self { issues }
    }

    pub async fn execute(
        &self,
        organization: OrganizationId,
        project: ProjectId,
        id: IssueId,
        text: IssueText,
    ) -> Result<Option<IssueDescription>, StorageError> {
        let Some(issue) = self.issues.find(id).await?.filter(|issue| {
            issue.project_id() == project && issue.organization_id() == organization
        }) else {
            return Ok(None);
        };
        let Some(watchers) = self.issues.list_watchers(id).await? else {
            return Ok(None);
        };
        let text = match text {
            IssueText::None => None,
            IssueText::Description => issue.description().map(str::to_owned),
            IssueText::Comment(comment) => self
                .issues
                .list_comments(id)
                .await?
                .unwrap_or_default()
                .iter()
                .find(|written| written.id() == comment)
                .map(|written| written.body().to_owned()),
        };
        Ok(Some(IssueDescription {
            number: issue.number().get(),
            title: issue.title().as_str().to_owned(),
            assignee: issue.assignee_id(),
            watchers: watchers
                .iter()
                .map(|watcher| watcher.account_id())
                .collect(),
            text,
        }))
    }
}
