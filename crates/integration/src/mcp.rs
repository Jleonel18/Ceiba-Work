//! What the MCP plugin asks of the modules (E14-7, D73): each question and
//! each change is a use case, which checks what the person may do.

use ceiba_identity::application::ports::AccountRepository;
use ceiba_identity::domain::AccountId as IdentityAccountId;
use ceiba_issues::application::ports::{
    EventPublisher, IssueRepository, PlanningVersion, StorageError as IssuesStorageError,
    VersionInPlanning,
};
use ceiba_issues::application::{
    AddComment, AddCommentCommand, AddCommentError, CreateIssue, CreateIssueCommand,
    CreateIssueError, EditIssue, EditIssueCommand, EditIssueError, KeyedIssue, ListIssueComments,
    ListIssueCommentsError, ListIssues, ListIssuesError, SprintChoice, TransitionIssue,
    TransitionIssueCommand, TransitionIssueError, VersionChoice,
};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, CommentViolation, DateViolation, IssueId, IssueType,
    IssueViolation, LabelViolation, OrganizationId as IssuesOrganizationId, Placement, Priority,
    ProjectId as IssuesProjectId, SprintId, StatusId, TitleViolation, VersionId,
};
use ceiba_kernel::{Clock, Id, IdGenerator};
use ceiba_mcp::application::ports::{Core, CoreError, StorageError};
use ceiba_mcp::domain::{
    Caller, Comment, Issue, Member, NewIssue, Project, ProjectSummary, Sprint, Status,
};
use ceiba_planning::application::ports::SprintRepository;
use ceiba_planning::application::{ListSprints, ListSprintsError};
use ceiba_planning::domain::{
    AccountId as PlanningAccountId, OrganizationId as PlanningOrganizationId,
    ProjectId as PlanningProjectId,
};
use ceiba_plugins::application::IsPluginChosen;
use ceiba_plugins::application::ports::PluginChoiceRepository;
use ceiba_plugins::domain::{OrganizationId as PluginsOrganizationId, Plugin};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{
    ListMyProjects, ListMyProjectsError, ListProjectMembers, ListProjectMembersError, OpenProject,
    OpenProjectError,
};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, Role,
};
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::application::{ViewWorkflow, ViewWorkflowError};
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId, StatusCategory,
};

use crate::plugins::is_on;
use crate::{
    PlanningSprints, ProjectsIssueAccess, ProjectsPlanningAccess, ProjectsWorkflowAccess,
    WorkflowInitialStatus, WorkflowStatuses,
};

/// The versions, as an edit of the tools asks them: never, because it keeps
/// the version the issue has (D84).
struct KeptVersion;

impl PlanningVersion for KeptVersion {
    async fn find(
        &self,
        _project: IssuesProjectId,
        _version: VersionId,
    ) -> Result<VersionInPlanning, IssuesStorageError> {
        Ok(VersionInPlanning::Missing)
    }
}

/// The plugin's [`Core`], over the use cases of identity, projects,
/// workflow, planning, issues and plugins.
#[derive(Debug, Clone)]
pub struct McpCore<A, P, X, W, S, I, L, E, C, G> {
    pub accounts: A,
    pub projects: P,
    pub organizations: X,
    pub workflows: W,
    pub workflow_access: ProjectsWorkflowAccess<P, X>,
    pub sprints: S,
    pub planning_access: ProjectsPlanningAccess<P, X>,
    pub issues: I,
    pub issue_access: ProjectsIssueAccess<P, X>,
    pub initial_status: WorkflowInitialStatus<W>,
    pub statuses: WorkflowStatuses<W>,
    pub issue_sprints: PlanningSprints<S>,
    pub choices: L,
    pub events: E,
    pub clock: C,
    pub ids: G,
}

fn failed(message: String) -> CoreError {
    CoreError::Storage(StorageError { message })
}

fn refused(reason: &str) -> CoreError {
    CoreError::Refused(reason.to_owned())
}

const NOT_ALLOWED: &str = "The person who gave you this token may not do that here.";
const PROJECT_GONE: &str = "There is no such project, or the person is not a member of it.";
const ISSUE_GONE: &str = "There is no such issue any more.";
const CHANGED: &str = "Someone else changed it at the same time. Look at it again and retry.";
const NOT_READY: &str = "The project was just created and is not ready yet. Retry in a moment.";

fn title_of(role: Role) -> &'static str {
    match role {
        Role::Admin => "admin",
        Role::Member => "member",
        Role::ReadOnly => "read_only",
    }
}

fn category(category: StatusCategory) -> &'static str {
    match category {
        StatusCategory::ToDo => "to_do",
        StatusCategory::InProgress => "in_progress",
        StatusCategory::Done => "done",
    }
}

fn type_name(issue_type: IssueType) -> &'static str {
    match issue_type {
        IssueType::Epic => "epic",
        IssueType::Story => "story",
        IssueType::Task => "task",
        IssueType::Bug => "bug",
        IssueType::Subtask => "subtask",
    }
}

fn shown(keyed: &KeyedIssue) -> Issue {
    let issue = &keyed.issue;
    Issue {
        id: issue.id().as_id(),
        number: issue.number().get(),
        issue_type: type_name(issue.issue_type()),
        title: issue.title().as_str().to_owned(),
        description: issue.description().map(str::to_owned),
        status: issue.status_id().as_id(),
        parent: issue.parent_id().map(|parent| parent.as_id()),
        assignee: issue.assignee_id().map(|account| account.as_id()),
        reporter: issue.reporter_id().as_id(),
        priority: issue
            .priority()
            .map(|priority| priority.as_str().to_owned()),
        points: issue.points().map(|points| points.get()),
        labels: issue
            .labels()
            .iter()
            .map(|label| label.as_str().to_owned())
            .collect(),
        start_date: issue.start_date().map(|date| date.to_string()),
        due_date: issue.due_date().map(|date| date.to_string()),
        sprint: issue.sprint_id().map(|sprint| sprint.as_id()),
        blocked_by: issue
            .blockers()
            .iter()
            .map(|blocker| blocker.as_id())
            .collect(),
        revision: issue.revision(),
        created_at: issue.created_at().to_string(),
        updated_at: issue.updated_at().to_string(),
    }
}

/// Which rule of an issue was broken, for whoever has to mend it.
fn broken(violation: &IssueViolation) -> CoreError {
    refused(match violation {
        IssueViolation::Title(TitleViolation::Empty) => "The title is empty.",
        IssueViolation::Title(TitleViolation::TooLong) => "The title is too long.",
        IssueViolation::Title(TitleViolation::InvalidCharacter) => {
            "The title has a character that is not allowed: it must be one line."
        }
        IssueViolation::DescriptionInvalidCharacter => {
            "The description has a character that is not allowed."
        }
        IssueViolation::SubtaskWithoutParent => "A subtask needs a parent.",
        IssueViolation::SubtaskParentNotAllowed => {
            "The parent of a subtask must be a story, a task or a bug."
        }
        IssueViolation::EpicWithParent => "An epic has no parent.",
        IssueViolation::ParentNotEpic => "The parent of a story, a task or a bug must be an epic.",
        IssueViolation::ParentNotFound => "The parent is not an issue of this project.",
        IssueViolation::EpicWithPoints => "An epic has no points.",
        IssueViolation::StartAfterDue => "The start date is after the due date.",
        IssueViolation::EpicWithSprint => "An epic does not go in a sprint.",
        IssueViolation::SubtaskWithSprint => {
            "A subtask does not go in a sprint: it goes with its parent."
        }
        IssueViolation::SprintNotFound => "The sprint is not of this project.",
        IssueViolation::SubtaskWithVersion => {
            "A subtask does not go in a version: it goes with its parent."
        }
        IssueViolation::VersionNotFound => "The version is not of this project.",
        IssueViolation::BlockedByItself => "An issue does not block itself.",
        IssueViolation::BlockerNotFound => "An issue in blocked_by is not of this project.",
        IssueViolation::TooManyBlockers => "Too many issues block it.",
        IssueViolation::BlockedInCircle => {
            "Those issues already wait for this one, directly or through others."
        }
        IssueViolation::Label(LabelViolation::Empty) => "A label is empty.",
        IssueViolation::Label(LabelViolation::TooLong) => "A label is too long.",
        IssueViolation::Label(LabelViolation::TooMany) => "There are too many labels.",
        IssueViolation::Label(LabelViolation::Repeated) => "A label is repeated.",
        IssueViolation::Label(LabelViolation::InvalidCharacter) => {
            "A label has a character that is not allowed."
        }
        IssueViolation::Date(DateViolation::Malformed) => {
            "A date is not valid: write it as YYYY-MM-DD."
        }
    })
}

fn issues_place(
    caller: &Caller,
    project: &Project,
) -> (IssuesAccountId, IssuesOrganizationId, IssuesProjectId) {
    (
        IssuesAccountId::new(caller.account),
        IssuesOrganizationId::new(caller.organization),
        IssuesProjectId::new(project.id),
    )
}

impl<A, P, X, W, S, I, L, E, C, G> Core for McpCore<A, P, X, W, S, I, L, E, C, G>
where
    A: AccountRepository + Sync,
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
    async fn is_chosen(&self, organization: Id) -> Result<bool, StorageError> {
        IsPluginChosen::new(&self.choices)
            .execute(PluginsOrganizationId::new(organization), Plugin::Mcp)
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })
    }

    async fn is_on(&self, organization: Id, project: Id) -> Result<bool, StorageError> {
        is_on(&self.choices, Plugin::Mcp, organization, project)
            .await
            .map_err(|message| StorageError { message })
    }

    async fn projects(&self, caller: &Caller) -> Result<Vec<ProjectSummary>, CoreError> {
        let projects = ListMyProjects::new(&self.projects, &self.organizations)
            .execute(
                ProjectsAccountId::new(caller.account),
                ProjectsOrganizationId::new(caller.organization),
            )
            .await
            .map_err(|error| match error {
                ListMyProjectsError::NotAllowed => refused(NOT_ALLOWED),
                ListMyProjectsError::Storage(error) => failed(error.message),
            })?;
        Ok(projects
            .into_iter()
            .map(|project| ProjectSummary {
                id: project.id.as_id(),
                key: project.key.as_str().to_owned(),
                name: project.name.as_str().to_owned(),
                role: title_of(project.role),
            })
            .collect())
    }

    async fn project(&self, caller: &Caller, key: &str) -> Result<Project, CoreError> {
        let actor = ProjectsAccountId::new(caller.account);
        let organization = ProjectsOrganizationId::new(caller.organization);
        let opened = OpenProject::new(&self.projects, &self.organizations)
            .execute(actor, organization, key)
            .await
            .map_err(|error| match error {
                OpenProjectError::NotAllowed => refused(NOT_ALLOWED),
                OpenProjectError::NotFound => CoreError::Refused(format!(
                    "There is no project {key}, or the person is not a member of it. \
                     list_projects says which ones there are."
                )),
                OpenProjectError::Storage(error) => failed(error.message),
            })?;
        let project = opened.project;
        let id = project.id().as_id();
        let workflow = ViewWorkflow::new(&self.workflows, &self.workflow_access)
            .execute(
                WorkflowAccountId::new(caller.account),
                WorkflowOrganizationId::new(caller.organization),
                WorkflowProjectId::new(id),
            )
            .await
            .map_err(|error| match error {
                ViewWorkflowError::NotAllowed => refused(NOT_ALLOWED),
                ViewWorkflowError::NotFound => refused(PROJECT_GONE),
                ViewWorkflowError::NotPrepared => refused(NOT_READY),
                ViewWorkflowError::Storage(error) => failed(error.message),
            })?;
        let found = ListProjectMembers::new(&self.projects, &self.organizations)
            .execute(actor, organization, project.id())
            .await
            .map_err(|error| match error {
                ListProjectMembersError::NotAllowed => refused(NOT_ALLOWED),
                ListProjectMembersError::NotFound => refused(PROJECT_GONE),
                ListProjectMembersError::Storage(error) => failed(error.message),
            })?;
        let mut members = Vec::with_capacity(found.len());
        for member in found {
            let id = member.account_id.as_id();
            if let Some(username) = self.username(id).await? {
                members.push(Member {
                    id,
                    username,
                    role: title_of(member.role),
                });
            }
        }
        let sprints = ListSprints::new(&self.sprints, &self.planning_access)
            .execute(
                PlanningAccountId::new(caller.account),
                PlanningOrganizationId::new(caller.organization),
                PlanningProjectId::new(id),
            )
            .await
            .map_err(|error| match error {
                ListSprintsError::NotAllowed => refused(NOT_ALLOWED),
                ListSprintsError::NotFound => refused(PROJECT_GONE),
                ListSprintsError::Storage(error) => failed(error.message),
            })?;
        Ok(Project {
            id,
            key: project.key().as_str().to_owned(),
            name: project.name().as_str().to_owned(),
            role: title_of(opened.role),
            statuses: workflow
                .statuses()
                .iter()
                .filter(|status| !status.is_retiring())
                .map(|status| Status {
                    id: status.id().as_id(),
                    name: status.name().as_str().to_owned(),
                    category: category(status.category()),
                })
                .collect(),
            members,
            sprints: sprints
                .iter()
                .map(|sprint| Sprint {
                    id: sprint.id().as_id(),
                    name: sprint.name().as_str().to_owned(),
                    state: sprint.state().as_str(),
                    goal: sprint.goal().map(|goal| goal.as_str().to_owned()),
                    start_date: sprint.start_date().map(|date| date.to_string()),
                    end_date: sprint.end_date().map(|date| date.to_string()),
                })
                .collect(),
        })
    }

    async fn issues(&self, caller: &Caller, project: &Project) -> Result<Vec<Issue>, CoreError> {
        let (actor, organization, project) = issues_place(caller, project);
        let issues = ListIssues::new(&self.issues, &self.issue_access)
            .execute(actor, organization, project)
            .await
            .map_err(|error| match error {
                ListIssuesError::NotAllowed => refused(NOT_ALLOWED),
                ListIssuesError::NotFound => refused(PROJECT_GONE),
                ListIssuesError::Storage(error) => failed(error.message),
            })?;
        Ok(issues.iter().map(shown).collect())
    }

    async fn comments(
        &self,
        caller: &Caller,
        project: &Project,
        issue: &Issue,
    ) -> Result<Vec<Comment>, CoreError> {
        let (actor, organization, project_id) = issues_place(caller, project);
        let found = ListIssueComments::new(&self.issues, &self.issue_access)
            .execute(actor, organization, project_id, IssueId::new(issue.id))
            .await
            .map_err(|error| match error {
                ListIssueCommentsError::NotAllowed => refused(NOT_ALLOWED),
                ListIssueCommentsError::NotFound => refused(PROJECT_GONE),
                ListIssueCommentsError::IssueNotFound => refused(ISSUE_GONE),
                ListIssueCommentsError::Storage(error) => failed(error.message),
            })?;
        let mut comments = Vec::with_capacity(found.len());
        for comment in found {
            let author = comment.author_id().as_id();
            let member = project.members.iter().find(|member| member.id == author);
            let author = match member {
                Some(member) => member.username.clone(),
                // Whoever left the project keeps their comments.
                None => self.username(author).await?.unwrap_or_default(),
            };
            comments.push(Comment {
                author,
                text: comment.body().to_owned(),
                written_at: comment.created_at().to_string(),
            });
        }
        Ok(comments)
    }

    async fn username(&self, account: Id) -> Result<Option<String>, CoreError> {
        let found = self
            .accounts
            .find_by_id(IdentityAccountId::new(account))
            .await
            .map_err(|error| failed(error.message))?;
        Ok(found.map(|account| account.username().as_str().to_owned()))
    }

    async fn create(
        &self,
        caller: &Caller,
        project: &Project,
        new: NewIssue,
    ) -> Result<Issue, CoreError> {
        let issue_type = IssueType::ALL
            .into_iter()
            .find(|known| type_name(*known) == new.issue_type)
            .ok_or_else(|| refused("The type must be epic, story, task, bug or subtask."))?;
        let (actor, organization, project) = issues_place(caller, project);
        let created = CreateIssue::new(
            &self.issues,
            &self.issue_access,
            &self.initial_status,
            &self.events,
            &self.clock,
            &self.ids,
        )
        .execute(
            actor,
            organization,
            project,
            CreateIssueCommand {
                issue_type,
                title: new.title,
                description: new.description,
                parent: new.parent.map(IssueId::new),
            },
        )
        .await
        .map_err(|error| match error {
            CreateIssueError::NotAllowed => refused(NOT_ALLOWED),
            CreateIssueError::NotFound => refused(PROJECT_GONE),
            CreateIssueError::NotPrepared => refused(NOT_READY),
            CreateIssueError::Violation(violation) => broken(&violation),
            CreateIssueError::WorkflowChanged => refused(CHANGED),
            CreateIssueError::Storage(error) => failed(error.message),
        })?;
        Ok(shown(&created))
    }

    async fn edit(
        &self,
        caller: &Caller,
        project: &Project,
        issue: Issue,
    ) -> Result<Issue, CoreError> {
        let priority = match issue.priority.as_deref() {
            None => None,
            Some(text) => Some(Priority::parse(text).ok_or_else(|| {
                refused("The priority must be lowest, low, medium, high or highest.")
            })?),
        };
        let (actor, organization, project) = issues_place(caller, project);
        let assignee = issue.assignee;
        let edited = EditIssue::new(
            &self.issues,
            &self.issue_access,
            &self.issue_sprints,
            &KeptVersion,
            &self.events,
            &self.clock,
            &self.ids,
        )
        .execute(
            actor,
            organization,
            project,
            EditIssueCommand {
                issue: IssueId::new(issue.id),
                expected_revision: issue.revision,
                title: issue.title,
                description: issue.description,
                parent: issue.parent.map(IssueId::new),
                assignee: issue.assignee.map(IssuesAccountId::new),
                priority,
                points: issue.points,
                labels: issue.labels,
                start_date: issue.start_date,
                due_date: issue.due_date,
                sprint: SprintChoice::of(issue.sprint.map(SprintId::new)),
                // The tools do not know the versions yet (D84).
                version: VersionChoice::Keep,
                blocked_by: Some(issue.blocked_by.into_iter().map(IssueId::new).collect()),
            },
        )
        .await;
        let error = match edited {
            Ok(edited) => return Ok(shown(&edited)),
            Err(error) => error,
        };
        Err(match error {
            EditIssueError::NotAllowed => refused(NOT_ALLOWED),
            EditIssueError::NotFound => refused(PROJECT_GONE),
            EditIssueError::IssueNotFound => refused(ISSUE_GONE),
            EditIssueError::AssigneeNotAllowed => {
                // It may be who already had the issue and left the project.
                let name = match assignee {
                    Some(assignee) => self.username(assignee).await?,
                    None => None,
                };
                refused(&format!(
                    "Its assignee {} may not work on the issues of this project: give another \
                     assignee, or null for nobody.",
                    name.unwrap_or_default()
                ))
            }
            EditIssueError::Violation(violation) => broken(&violation),
            EditIssueError::ChangedMeanwhile => refused(CHANGED),
            EditIssueError::SprintClosed => refused("That sprint is closed."),
            EditIssueError::VersionReleased => refused("That version is released."),
            EditIssueError::Storage(error) => failed(error.message),
        })
    }

    async fn move_to(
        &self,
        caller: &Caller,
        project: &Project,
        issue: &Issue,
        status: &Status,
    ) -> Result<Issue, CoreError> {
        let (actor, organization, project) = issues_place(caller, project);
        let moved = TransitionIssue::new(
            &self.issues,
            &self.issue_access,
            &self.statuses,
            &self.events,
            &self.clock,
            &self.ids,
        )
        .execute(
            actor,
            organization,
            project,
            TransitionIssueCommand {
                issue: IssueId::new(issue.id),
                from: StatusId::new(issue.status),
                to: StatusId::new(status.id),
                placement: Placement::Keep,
            },
        )
        .await
        .map_err(|error| match error {
            TransitionIssueError::NotAllowed => refused(NOT_ALLOWED),
            TransitionIssueError::NotFound => refused(PROJECT_GONE),
            TransitionIssueError::IssueNotFound => refused(ISSUE_GONE),
            TransitionIssueError::StatusNotFound | TransitionIssueError::StatusRetiring => {
                refused("That status is being removed or is gone: choose another.")
            }
            TransitionIssueError::ChangedMeanwhile | TransitionIssueError::RankExhausted => {
                refused(CHANGED)
            }
            TransitionIssueError::Storage(error) => failed(error.message),
        })?;
        Ok(shown(&moved))
    }

    async fn comment(
        &self,
        caller: &Caller,
        project: &Project,
        issue: &Issue,
        text: String,
    ) -> Result<(), CoreError> {
        let (actor, organization, project) = issues_place(caller, project);
        AddComment::new(
            &self.issues,
            &self.issue_access,
            &self.events,
            &self.clock,
            &self.ids,
        )
        .execute(
            actor,
            organization,
            project,
            AddCommentCommand {
                issue: IssueId::new(issue.id),
                body: text,
            },
        )
        .await
        .map_err(|error| match error {
            AddCommentError::NotAllowed => refused(NOT_ALLOWED),
            AddCommentError::NotFound => refused(PROJECT_GONE),
            AddCommentError::IssueNotFound => refused(ISSUE_GONE),
            AddCommentError::Violation(CommentViolation::Empty) => refused("The comment is empty."),
            AddCommentError::Violation(CommentViolation::TooLong) => {
                refused("The comment is too long.")
            }
            AddCommentError::Violation(CommentViolation::InvalidCharacter) => {
                refused("The comment has a character that is not allowed.")
            }
            AddCommentError::Storage(error) => failed(error.message),
        })?;
        Ok(())
    }
}
