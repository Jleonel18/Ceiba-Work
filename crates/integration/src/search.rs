//! The bridges of the search module (E8-1, E8-2): its project-access port
//! over projects' permission check, and the issues of a project with the
//! names a query compares with, read from the modules that own them.

use std::collections::{BTreeSet, HashMap};

use ceiba_identity::application::ports::AccountRepository;
use ceiba_identity::domain::AccountId as IdentityAccountId;
use ceiba_issues::application::ports::IssueRepository;
use ceiba_issues::domain::{
    Issue, IssueDate, IssueType, Priority, ProjectId as IssuesProjectId, ProjectKey,
};
use ceiba_planning::application::ports::{SprintRepository, VersionRepository};
use ceiba_planning::domain::{ProjectId as PlanningProjectId, SprintState};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, Project,
    ProjectAction, ProjectId as ProjectsProjectId,
};
use ceiba_search::application::ports::{
    ProjectAccess, ProjectPermission, SearchAction, SearchableIssues, StorageError,
};
use ceiba_search::domain::{
    AccountId, IssueId, IssueType as SearchedType, OrganizationId, Priority as SearchedPriority,
    ProjectId, Searchable, SearchedIssue, SearchedPerson, SearchedSprint, SearchedStatus,
    StatusGroup,
};
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::{ProjectId as WorkflowProjectId, StatusCategory};

/// Search's [`ProjectAccess`] over projects' `CheckProjectPermission`.
#[derive(Debug, Clone)]
pub struct ProjectsSearchAccess<P, O> {
    projects: P,
    organizations: O,
}

impl<P, O> ProjectsSearchAccess<P, O> {
    pub fn new(projects: P, organizations: O) -> Self {
        Self {
            projects,
            organizations,
        }
    }
}

impl<P, O> ProjectAccess for ProjectsSearchAccess<P, O>
where
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
{
    async fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: SearchAction,
    ) -> Result<ProjectPermission, StorageError> {
        let action = match action {
            SearchAction::View => ProjectAction::ViewProject,
            SearchAction::Share => ProjectAction::WriteIssues,
            SearchAction::ManageShared | SearchAction::CreateStatuses => {
                ProjectAction::ConfigureProject
            }
            SearchAction::Export => ProjectAction::ExportData,
            SearchAction::Import => ProjectAction::ImportData,
        };
        let answer = CheckProjectPermission::new(&self.projects, &self.organizations)
            .execute(
                ProjectsAccountId::new(actor.as_id()),
                ProjectsOrganizationId::new(organization.as_id()),
                ProjectsProjectId::new(project.as_id()),
                action,
            )
            .await
            .map_err(|error| failed(error.message))?;
        Ok(match answer {
            ProjectsAnswer::Allowed { .. } => ProjectPermission::Allowed,
            ProjectsAnswer::NotAllowed => ProjectPermission::NotAllowed,
            ProjectsAnswer::NotFound => ProjectPermission::NotFound,
        })
    }
}

fn failed(message: String) -> StorageError {
    StorageError { message }
}

fn searched_type(issue_type: IssueType) -> SearchedType {
    match issue_type {
        IssueType::Epic => SearchedType::Epic,
        IssueType::Story => SearchedType::Story,
        IssueType::Task => SearchedType::Task,
        IssueType::Bug => SearchedType::Bug,
        IssueType::Subtask => SearchedType::Subtask,
    }
}

fn searched_priority(priority: Priority) -> SearchedPriority {
    match priority {
        Priority::Lowest => SearchedPriority::Lowest,
        Priority::Low => SearchedPriority::Low,
        Priority::Medium => SearchedPriority::Medium,
        Priority::High => SearchedPriority::High,
        Priority::Highest => SearchedPriority::Highest,
    }
}

fn group(category: StatusCategory) -> StatusGroup {
    match category {
        StatusCategory::ToDo => StatusGroup::ToDo,
        StatusCategory::InProgress => StatusGroup::InProgress,
        StatusCategory::Done => StatusGroup::Done,
    }
}

/// Search's [`SearchableIssues`] over the repositories of the modules that
/// own the issues and what a query names. It authorizes nothing: whoever
/// searches asked first.
#[derive(Debug, Clone)]
pub struct ProjectSearchableIssues<A, P, O, W, S, V, I> {
    pub accounts: A,
    pub projects: P,
    pub organizations: O,
    pub workflows: W,
    pub sprints: S,
    pub versions: V,
    pub issues: I,
}

impl<A, P, O, W, S, V, I> ProjectSearchableIssues<A, P, O, W, S, V, I>
where
    A: AccountRepository + Sync,
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
{
    /// The accounts of the members whose membership counts (D25).
    async fn members(&self, project: &Project) -> Result<Vec<ceiba_kernel::Id>, StorageError> {
        let memberships = self
            .projects
            .find_memberships(project.id())
            .await
            .map_err(|error| failed(error.message))?;
        let mut members = Vec::with_capacity(memberships.len());
        for membership in memberships {
            let standing = self
                .organizations
                .standing(membership.account_id(), project.organization_id())
                .await
                .map_err(|error| failed(error.message))?;
            if membership.is_valid_under(&standing) {
                members.push(membership.account_id().as_id());
            }
        }
        Ok(members)
    }

    /// The username of each account that exists, asked in one question.
    async fn usernames(
        &self,
        accounts: BTreeSet<ceiba_kernel::Id>,
    ) -> Result<HashMap<ceiba_kernel::Id, String>, StorageError> {
        let ids: Vec<_> = accounts.into_iter().map(IdentityAccountId::new).collect();
        let found = self
            .accounts
            .find_by_ids(&ids)
            .await
            .map_err(|error| failed(error.message))?;
        Ok(found
            .into_iter()
            .map(|account| (account.id().as_id(), account.username().as_str().to_owned()))
            .collect())
    }
}

impl<A, P, O, W, S, V, I> SearchableIssues for ProjectSearchableIssues<A, P, O, W, S, V, I>
where
    A: AccountRepository + Sync,
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
    W: WorkflowRepository + Sync,
    S: SprintRepository + Sync,
    V: VersionRepository + Sync,
    I: IssueRepository + Sync,
{
    async fn read(&self, project: ProjectId) -> Result<Searchable, StorageError> {
        let found = self
            .projects
            .find_by_id(ProjectsProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        // Deleted since the permission was asked.
        let Some(found) = found else {
            return Ok(Searchable::default());
        };
        let key = ProjectKey::new(found.key().as_str());
        let issues = self
            .issues
            .list(IssuesProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        // Retiring statuses too: they still have issues.
        let statuses = self
            .workflows
            .find(WorkflowProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?
            .map(|workflow| workflow.statuses().to_vec())
            .unwrap_or_default();
        let sprints = self
            .sprints
            .list(PlanningProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        let versions = self
            .versions
            .list(PlanningProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        let members = self.members(&found).await?;
        let accounts = issues
            .iter()
            .flat_map(|issue| [issue.assignee_id(), Some(issue.reporter_id())])
            .flatten()
            .map(|account| account.as_id())
            .chain(members.iter().copied())
            .collect();
        let names = self.usernames(accounts).await?;
        let person = |account: ceiba_kernel::Id| SearchedPerson {
            account: AccountId::new(account),
            name: names.get(&account).cloned(),
        };

        let status_names: HashMap<_, _> = statuses
            .iter()
            .map(|status| (status.id().as_id(), status.name().as_str().to_owned()))
            .collect();
        let searched_sprints: HashMap<_, _> = sprints
            .iter()
            .map(|sprint| {
                let searched = SearchedSprint {
                    name: sprint.name().as_str().to_owned(),
                    active: sprint.state() == SprintState::Active,
                };
                (sprint.id().as_id(), searched)
            })
            .collect();
        let version_names: HashMap<_, _> = versions
            .iter()
            .map(|version| (version.id().as_id(), version.name().as_str().to_owned()))
            .collect();
        let keys: HashMap<_, _> = issues
            .iter()
            .map(|issue| (issue.id(), issue.key(&key).to_string()))
            .collect();

        let searched = |issue: &Issue| SearchedIssue {
            id: IssueId::new(issue.id().as_id()),
            number: issue.number().get(),
            key: issue.key(&key).to_string(),
            issue_type: searched_type(issue.issue_type()),
            status: status_names
                .get(&issue.status_id().as_id())
                .cloned()
                .unwrap_or_default(),
            assignee: issue.assignee_id().map(|account| person(account.as_id())),
            reporter: person(issue.reporter_id().as_id()),
            priority: issue.priority().map(searched_priority),
            points: issue.points().map(|points| points.get()),
            labels: issue
                .labels()
                .iter()
                .map(|label| label.as_str().to_owned())
                .collect(),
            sprint: issue
                .sprint_id()
                .and_then(|sprint| searched_sprints.get(&sprint.as_id()).cloned()),
            version: issue
                .version_id()
                .and_then(|version| version_names.get(&version.as_id()).cloned()),
            parent: issue
                .parent_id()
                .and_then(|parent| keys.get(&parent).cloned()),
            title: issue.title().as_str().to_owned(),
            description: issue.description().map(str::to_owned),
            start: issue.start_date().map(IssueDate::date),
            due: issue.due_date().map(IssueDate::date),
            created: issue.created_at(),
            updated: issue.updated_at(),
            rank: issue.rank().as_str().to_owned(),
        };

        Ok(Searchable {
            project_key: key.to_string(),
            issues: issues.iter().map(searched).collect(),
            statuses: statuses
                .iter()
                .map(|status| SearchedStatus {
                    name: status.name().as_str().to_owned(),
                    group: group(status.category()),
                })
                .collect(),
            sprints: sprints
                .iter()
                .filter_map(|sprint| searched_sprints.get(&sprint.id().as_id()).cloned())
                .collect(),
            versions: versions
                .iter()
                .map(|version| version.name().as_str().to_owned())
                .collect(),
            people: members
                .iter()
                .filter_map(|member| names.get(member).cloned())
                .collect(),
        })
    }
}
