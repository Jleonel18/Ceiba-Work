//! What the GitHub plugin asks of the modules (E12, D74).

use ceiba_github::application::ports::{Core, Permission, StorageError};
use ceiba_github::domain::{AccountId, IssueId, OrganizationId, ProjectId};
use ceiba_issues::application::ports::{IssueAction, IssueRepository, ProjectAccess};
use ceiba_issues::application::{DescribeIssue, IssueText};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, IssueId as IssuesIssueId, OrganizationId as IssuesOrganizationId,
    ProjectId as IssuesProjectId,
};
use ceiba_plugins::application::IsPluginChosen;
use ceiba_plugins::application::ports::PluginChoiceRepository;
use ceiba_plugins::domain::{OrganizationId as PluginsOrganizationId, Plugin};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, FindProject, ProjectPermission};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectId as ProjectsProjectId,
};

use crate::ProjectsIssueAccess;

/// The plugin's [`Core`], over the use cases of projects, issues and
/// plugins.
#[derive(Debug, Clone)]
pub struct GitHubCore<P, X, I, L> {
    pub projects: P,
    pub organizations: X,
    pub issues: I,
    pub access: ProjectsIssueAccess<P, X>,
    pub choices: L,
}

fn failed(message: String) -> StorageError {
    StorageError { message }
}

fn projects_place(
    organization: OrganizationId,
    project: ProjectId,
) -> (ProjectsOrganizationId, ProjectsProjectId) {
    (
        ProjectsOrganizationId::new(organization.as_id()),
        ProjectsProjectId::new(project.as_id()),
    )
}

impl<P, X, I, L> Core for GitHubCore<P, X, I, L>
where
    P: ProjectRepository + Sync,
    X: OrganizationAccess + Sync,
    I: IssueRepository + Sync,
    L: PluginChoiceRepository + Sync,
{
    async fn is_chosen(&self, organization: OrganizationId) -> Result<bool, StorageError> {
        IsPluginChosen::new(&self.choices)
            .execute(
                PluginsOrganizationId::new(organization.as_id()),
                Plugin::GitHub,
            )
            .await
            .map_err(|error| failed(error.message))
    }

    async fn may_connect(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Permission, StorageError> {
        let (organization, project) = projects_place(organization, project);
        let answer = CheckProjectPermission::new(&self.projects, &self.organizations)
            .execute(
                ProjectsAccountId::new(account.as_id()),
                organization,
                project,
                ProjectAction::ManageIntegrations,
            )
            .await
            .map_err(|error| failed(error.message))?;
        Ok(match answer {
            ProjectPermission::Allowed { .. } => Permission::Allowed,
            ProjectPermission::NotAllowed => Permission::NotAllowed,
            ProjectPermission::NotFound => Permission::NotFound,
        })
    }

    async fn issue_number(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: IssueId,
    ) -> Result<Option<u32>, StorageError> {
        let organization = IssuesOrganizationId::new(organization.as_id());
        let project = IssuesProjectId::new(project.as_id());
        let answer = self
            .access
            .permission(
                IssuesAccountId::new(account.as_id()),
                organization,
                project,
                IssueAction::View,
            )
            .await
            .map_err(|error| failed(error.message))?;
        if !matches!(
            answer,
            ceiba_issues::application::ports::ProjectPermission::Allowed { .. }
        ) {
            return Ok(None);
        }
        let found = DescribeIssue::new(&self.issues)
            .execute(
                organization,
                project,
                IssuesIssueId::new(issue.as_id()),
                IssueText::None,
            )
            .await
            .map_err(|error| failed(error.message))?;
        Ok(found.map(|issue| issue.number))
    }

    async fn project_exists(
        &self,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<bool, StorageError> {
        let (organization, project) = projects_place(organization, project);
        FindProject::new(&self.projects)
            .exists(organization, project)
            .await
            .map_err(|error| failed(error.message))
    }

    async fn is_key_of(
        &self,
        organization: OrganizationId,
        project: ProjectId,
        key: &str,
    ) -> Result<bool, StorageError> {
        let (organization, project) = projects_place(organization, project);
        FindProject::new(&self.projects)
            .with_key(organization, key)
            .await
            .map(|found| found == Some(project))
            .map_err(|error| failed(error.message))
    }
}
