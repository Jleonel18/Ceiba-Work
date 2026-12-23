//! What the AI plugin asks of the modules (E14, D76). What a project holds
//! is what an assistant sees of it through MCP, so [`McpCore`] gives it:
//! the same use cases, with the permissions of whoever asks.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use ceiba_ai::application::ports::{Core, ProjectError, Standing, StorageError};
use ceiba_ai::domain::{AccountId, Comment, Issue, OrganizationId, Project, ProjectId, Sprint};
use ceiba_identity::application::CheckOrganizationPermission;
use ceiba_identity::application::ports::{AccountRepository, OrganizationRepository};
use ceiba_identity::domain::{
    AccountId as IdentityAccountId, OrganizationAction, OrganizationId as IdentityOrganizationId,
};
use ceiba_issues::application::ports::{EventPublisher, IssueRepository};
use ceiba_issues::application::{ListIssueComments, ListIssueCommentsError};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, IssueId, OrganizationId as IssuesOrganizationId,
    ProjectId as IssuesProjectId,
};
use ceiba_kernel::{Clock, Id, IdGenerator};
use ceiba_mcp::application::ports::{Core as _, CoreError};
use ceiba_mcp::domain::{Caller, Project as SeenProject};
use ceiba_planning::application::ports::SprintRepository;
use ceiba_plugins::application::IsPluginChosen;
use ceiba_plugins::application::ports::PluginChoiceRepository;
use ceiba_plugins::domain::{OrganizationId as PluginsOrganizationId, Plugin};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{FindProject, ListMyProjects, ListMyProjectsError};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId,
    ProjectId as ProjectsProjectId,
};
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::application::{ViewWorkflow, ViewWorkflowError};
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId,
};

use crate::McpCore;
use crate::plugins::is_on;

/// The plugin's [`Core`], over the use cases of the modules.
#[derive(Debug, Clone)]
pub struct AiCore<A, O, P, X, W, S, I, L, E, C, G> {
    pub organizations: O,
    pub projects: McpCore<A, P, X, W, S, I, L, E, C, G>,
}

/// What is told of the sprint of an issue when it is neither planned nor
/// active.
const CLOSED_SPRINT: &str = "one already closed";

fn failed(message: String) -> StorageError {
    StorageError { message }
}

/// Whoever may not see something is told that it is not there.
fn seen<T>(answer: Result<T, CoreError>) -> Result<Option<T>, StorageError> {
    match answer {
        Ok(found) => Ok(Some(found)),
        Err(CoreError::Refused(_)) => Ok(None),
        Err(CoreError::Storage(error)) => Err(failed(error.message)),
    }
}

impl<A, O, P, X, W, S, I, L, E, C, G> AiCore<A, O, P, X, W, S, I, L, E, C, G>
where
    A: AccountRepository + Sync,
    O: OrganizationRepository + Sync,
    P: ProjectRepository + Sync,
    X: OrganizationAccess + Sync,
    W: WorkflowRepository + Sync,
    S: SprintRepository + Sync,
    I: IssueRepository + Sync,
    L: PluginChoiceRepository + Sync,
    E: EventPublisher + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    async fn may(
        &self,
        account: AccountId,
        organization: OrganizationId,
        action: OrganizationAction,
    ) -> Result<bool, StorageError> {
        CheckOrganizationPermission::new(&self.projects.accounts, &self.organizations)
            .execute(
                IdentityAccountId::new(account.as_id()),
                IdentityOrganizationId::new(organization.as_id()),
                action,
            )
            .await
            .map_err(|error| failed(error.message))
    }

    /// The key of the project, if the account is a member of it.
    async fn key_of(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Option<String>, StorageError> {
        let mine = ListMyProjects::new(&self.projects.projects, &self.projects.organizations)
            .execute(
                ProjectsAccountId::new(account.as_id()),
                ProjectsOrganizationId::new(organization.as_id()),
            )
            .await;
        let mine = match mine {
            Ok(mine) => mine,
            Err(ListMyProjectsError::NotAllowed) => return Ok(None),
            Err(ListMyProjectsError::Storage(error)) => return Err(failed(error.message)),
        };
        let found = mine.iter().find(|one| one.id.as_id() == project.as_id());
        Ok(found.map(|one| one.key.as_str().to_owned()))
    }

    async fn username(&self, account: Id) -> Result<String, StorageError> {
        let found = self
            .projects
            .accounts
            .find_by_id(IdentityAccountId::new(account))
            .await
            .map_err(|error| failed(error.message))?;
        Ok(found.map_or_else(String::new, |found| found.username().as_str().to_owned()))
    }

    /// The names of the members and of whoever left the project but still
    /// has an issue assigned.
    async fn people(
        &self,
        project: &SeenProject,
        issues: &[ceiba_mcp::domain::Issue],
    ) -> Result<BTreeMap<Id, String>, StorageError> {
        let members = project.members.iter();
        let mut people: BTreeMap<_, _> = members
            .map(|member| (member.id, member.username.clone()))
            .collect();
        for assignee in issues.iter().filter_map(|issue| issue.assignee) {
            if let Entry::Vacant(place) = people.entry(assignee) {
                place.insert(self.username(assignee).await?);
            }
        }
        Ok(people)
    }

    /// Whether the project is still being prepared: its workflow is made
    /// just after it.
    async fn is_not_prepared(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<bool, StorageError> {
        let viewed = ViewWorkflow::new(&self.projects.workflows, &self.projects.workflow_access)
            .execute(
                WorkflowAccountId::new(account.as_id()),
                WorkflowOrganizationId::new(organization.as_id()),
                WorkflowProjectId::new(project.as_id()),
            )
            .await;
        match viewed {
            Err(ViewWorkflowError::NotPrepared) => Ok(true),
            Err(ViewWorkflowError::Storage(error)) => Err(failed(error.message)),
            _ => Ok(false),
        }
    }
}

fn told(
    project: SeenProject,
    issues: Vec<ceiba_mcp::domain::Issue>,
    people: &BTreeMap<Id, String>,
) -> Project {
    let numbers: BTreeMap<Id, u32> = issues.iter().map(|one| (one.id, one.number)).collect();
    let issues = issues
        .into_iter()
        .map(|issue| {
            let status = project.statuses.iter().find(|one| one.id == issue.status);
            let assignee = issue
                .assignee
                .and_then(|assignee| people.get(&assignee).cloned());
            let sprint = issue.sprint.map(|sprint| {
                let sprint = project.sprints.iter().find(|one| one.id == sprint);
                sprint
                    .map_or(CLOSED_SPRINT, |sprint| &sprint.name)
                    .to_owned()
            });
            Issue {
                id: issue.id,
                number: issue.number,
                issue_type: issue.issue_type,
                title: issue.title,
                description: issue.description,
                status: status.map_or_else(String::new, |status| status.name.clone()),
                done: status.is_some_and(|status| status.category == "done"),
                parent: issue
                    .parent
                    .and_then(|parent| numbers.get(&parent).copied()),
                assignee,
                priority: issue.priority,
                points: issue.points,
                labels: issue.labels,
                start_date: issue.start_date,
                due_date: issue.due_date,
                sprint,
                blocked_by: issue
                    .blocked_by
                    .iter()
                    .filter_map(|blocker| numbers.get(blocker).copied())
                    .collect(),
                updated_at: issue.updated_at,
            }
        })
        .collect();
    let sprints = project.sprints.into_iter().map(|sprint| Sprint {
        name: sprint.name,
        state: sprint.state,
        goal: sprint.goal,
        start_date: sprint.start_date,
        end_date: sprint.end_date,
    });
    Project {
        key: project.key,
        name: project.name,
        statuses: project.statuses.into_iter().map(|one| one.name).collect(),
        members: project
            .members
            .into_iter()
            .map(|one| one.username)
            .collect(),
        sprints: sprints.collect(),
        issues,
    }
}

impl<A, O, P, X, W, S, I, L, E, C, G> Core for AiCore<A, O, P, X, W, S, I, L, E, C, G>
where
    A: AccountRepository + Sync,
    O: OrganizationRepository + Sync,
    P: ProjectRepository + Sync,
    X: OrganizationAccess + Sync,
    W: WorkflowRepository + Sync,
    S: SprintRepository + Sync,
    I: IssueRepository + Sync,
    L: PluginChoiceRepository + Sync,
    E: EventPublisher + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    async fn is_chosen(&self, organization: OrganizationId) -> Result<bool, StorageError> {
        IsPluginChosen::new(&self.projects.choices)
            .execute(PluginsOrganizationId::new(organization.as_id()), Plugin::Ai)
            .await
            .map_err(|error| failed(error.message))
    }

    async fn is_on(
        &self,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<bool, StorageError> {
        let (organization, project) = (organization.as_id(), project.as_id());
        is_on(&self.projects.choices, Plugin::Ai, organization, project)
            .await
            .map_err(failed)
    }

    async fn sees(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<bool, StorageError> {
        let key = self.key_of(account, organization, project).await?;
        Ok(key.is_some())
    }

    async fn standing(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<Standing, StorageError> {
        let may = async |action| self.may(account, organization, action).await;
        Ok(if may(OrganizationAction::ConfigureAi).await? {
            Standing::Configures
        } else if may(OrganizationAction::UseProjects).await? {
            Standing::Uses
        } else {
            Standing::None
        })
    }

    async fn project(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Option<Project>, ProjectError> {
        let Some(key) = self.key_of(account, organization, project).await? else {
            return Ok(None);
        };
        let caller = Caller {
            account: account.as_id(),
            organization: organization.as_id(),
            may_change: false,
        };
        let Some(found) = seen(self.projects.project(&caller, &key).await)? else {
            if self.is_not_prepared(account, organization, project).await? {
                return Err(ProjectError::NotPrepared);
            }
            return Ok(None);
        };
        let Some(issues) = seen(self.projects.issues(&caller, &found).await)? else {
            return Ok(None);
        };
        let people = self.people(&found, &issues).await?;
        Ok(Some(told(found, issues, &people)))
    }

    async fn is_key_of(
        &self,
        organization: OrganizationId,
        project: ProjectId,
        key: &str,
    ) -> Result<bool, StorageError> {
        let found = FindProject::new(&self.projects.projects)
            .with_key(ProjectsOrganizationId::new(organization.as_id()), key)
            .await
            .map_err(|error| failed(error.message))?;
        Ok(found == Some(ProjectsProjectId::new(project.as_id())))
    }

    async fn comments(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: Id,
    ) -> Result<Vec<Comment>, StorageError> {
        let found = ListIssueComments::new(&self.projects.issues, &self.projects.issue_access)
            .execute(
                IssuesAccountId::new(account.as_id()),
                IssuesOrganizationId::new(organization.as_id()),
                IssuesProjectId::new(project.as_id()),
                IssueId::new(issue),
            )
            .await;
        let found = match found {
            Ok(found) => found,
            Err(ListIssueCommentsError::Storage(error)) => return Err(failed(error.message)),
            Err(
                ListIssueCommentsError::NotAllowed
                | ListIssueCommentsError::NotFound
                | ListIssueCommentsError::IssueNotFound,
            ) => return Ok(Vec::new()),
        };
        let mut authors = BTreeMap::new();
        let mut comments = Vec::with_capacity(found.len());
        for comment in found {
            let author = comment.author_id().as_id();
            if let Entry::Vacant(place) = authors.entry(author) {
                place.insert(self.username(author).await?);
            }
            comments.push(Comment {
                author: authors.get(&author).cloned().unwrap_or_default(),
                text: comment.body().to_owned(),
                written_at: comment.created_at().to_string(),
            });
        }
        Ok(comments)
    }
}
