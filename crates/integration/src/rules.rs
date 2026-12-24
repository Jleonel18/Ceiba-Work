//! The rules of a project (E2-6, D86), which `projects` keeps, for the
//! modules that enforce them, and what planning asks issues to enforce one.

use ceiba_issues::application::VersionOpenIssues;
use ceiba_issues::application::ports::{
    IssueRepository, ProjectRules as IssuesRules, StorageError as IssuesStorageError,
};
use ceiba_issues::domain::{ProjectId as IssuesProjectId, VersionId as IssuesVersionId};
use ceiba_planning::application::ports::{
    OpenIssues, PlanningRules, ProjectRules as PlanningProjectRules, StorageError,
};
use ceiba_planning::domain::{ProjectId, VersionId};
use ceiba_projects::application::FindProjectRules;
use ceiba_projects::application::ports::{ProjectRepository, StorageError as ProjectsStorageError};
use ceiba_projects::domain::{ProjectId as ProjectsProjectId, ProjectRules};
use ceiba_workflow::application::ports::WorkflowRepository;

use crate::planning::WorkflowDoneStatuses;

/// Planning's and issues' ports of the rules over projects'
/// `FindProjectRules`: always the rules of now.
#[derive(Debug, Clone)]
pub struct RulesOfProjects<P> {
    projects: P,
}

impl<P: ProjectRepository> RulesOfProjects<P> {
    pub fn new(projects: P) -> Self {
        Self { projects }
    }

    /// Those a project is born with if it was just deleted: whoever asks
    /// authorized its actor in it a moment before.
    async fn find(&self, project: ProjectsProjectId) -> Result<ProjectRules, ProjectsStorageError> {
        let found = FindProjectRules::new(&self.projects)
            .execute(project)
            .await?;
        Ok(found.unwrap_or_default())
    }
}

impl<P: ProjectRepository + Sync> PlanningProjectRules for RulesOfProjects<P> {
    async fn of(&self, project: ProjectId) -> Result<PlanningRules, StorageError> {
        let rules = self
            .find(ProjectsProjectId::new(project.as_id()))
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })?;
        Ok(PlanningRules {
            parallel_sprints: rules.parallel_sprints,
            release_with_open_issues: rules.release_with_open_issues,
        })
    }
}

impl<P: ProjectRepository + Sync> IssuesRules for RulesOfProjects<P> {
    async fn delete_with_subtasks(
        &self,
        project: IssuesProjectId,
    ) -> Result<bool, IssuesStorageError> {
        self.find(ProjectsProjectId::new(project.as_id()))
            .await
            .map(|rules| rules.delete_with_subtasks)
            .map_err(|error| IssuesStorageError {
                message: error.message,
            })
    }
}

/// Planning's [`OpenIssues`] over issues' `VersionOpenIssues`.
#[derive(Debug, Clone)]
pub struct OpenIssuesOfVersions<R, W> {
    issues: R,
    done: WorkflowDoneStatuses<W>,
}

impl<R, W> OpenIssuesOfVersions<R, W> {
    pub fn new(issues: R, workflows: W) -> Self {
        Self {
            issues,
            done: WorkflowDoneStatuses::new(workflows),
        }
    }
}

impl<R, W> OpenIssues for OpenIssuesOfVersions<R, W>
where
    R: IssueRepository + Sync,
    W: WorkflowRepository + Sync,
{
    async fn in_version(
        &self,
        project: ProjectId,
        version: VersionId,
    ) -> Result<bool, StorageError> {
        VersionOpenIssues::new(&self.issues, &self.done)
            .any(
                IssuesProjectId::new(project.as_id()),
                IssuesVersionId::new(version.as_id()),
            )
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })
    }
}
