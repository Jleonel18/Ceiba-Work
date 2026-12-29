//! The bridge of the CSV import (E8-5): search's `ImportTarget` over the use
//! cases of issues and workflow, and the names of a project a file may refer
//! to.
//!
//! It never writes through a repository: every issue and status goes through
//! the use case that creates, edits or moves it, so every rule, permission
//! and event of theirs holds.

use std::collections::BTreeSet;

use ceiba_identity::application::ports::AccountRepository;
use ceiba_issues::application::ports::{
    EventPublisher, IssueAction, IssueRepository, ProjectAccess,
    ProjectPermission as IssuesPermission,
};
use ceiba_issues::application::{
    CreateIssue, CreateIssueCommand, CreateIssueError, EditIssue, EditIssueCommand, EditIssueError,
    SprintChoice, TransitionIssue, TransitionIssueCommand, TransitionIssueError, VersionChoice,
};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, Creation, DateViolation, Issue, IssueDate, IssueEdit, IssueId,
    IssueNumber, IssueTitle, IssueType, IssueViolation, LabelViolation, Labels, NewIssue,
    OrganizationId as IssuesOrganizationId, Placement, Priority, ProjectId as IssuesProjectId,
    ProjectKey, Rank, SprintId, Status, StatusId, TitleViolation, VersionId,
};
use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};
use ceiba_planning::application::ports::{SprintRepository, VersionRepository};
use ceiba_planning::domain::{ProjectId as PlanningProjectId, SprintState};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::domain::ProjectId as ProjectsProjectId;
use ceiba_search::application::ports::{
    CreateOutcome, CreateStatusOutcome, ImportTarget, StorageError,
};
use ceiba_search::domain::{
    AccountId, ExistingIssue, ImportContext, IssueId as SearchIssueId, IssueToImport,
    IssueType as SearchedType, Named, OrganizationId, Priority as SearchedPriority, ProjectId,
    RowProblem, SprintId as SearchSprintId, StatusGroup, StatusId as SearchStatusId,
    VersionId as SearchVersionId,
};
use ceiba_workflow::application::ports::{
    EventPublisher as WorkflowEventPublisher, WorkflowRepository,
};
use ceiba_workflow::application::{ConfigureWorkflow, ConfigureWorkflowError, WorkflowChange};
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId, StatusCategory, StatusName, StatusNameViolation,
    WorkflowViolation,
};

use crate::search::{failed, members, usernames};
use crate::{
    IssuesStatusRetirement, PlanningSprints, PlanningVersions, ProjectsIssueAccess,
    ProjectsWorkflowAccess, WorkflowInitialStatus, WorkflowStatuses,
};

/// Search's [`ImportTarget`] over the modules that own what an import
/// writes and names. `issue_events` and `workflow_events` publish what the
/// use cases of issues and of workflow store.
#[derive(Debug, Clone)]
pub struct ProjectImportTarget<A, P, X, W, S, V, I, E, F, C, G> {
    pub accounts: A,
    pub projects: P,
    pub organizations: X,
    pub workflows: W,
    pub workflow_access: ProjectsWorkflowAccess<P, X>,
    pub retirement: IssuesStatusRetirement<I>,
    pub sprints: S,
    pub versions: V,
    pub issues: I,
    pub issue_access: ProjectsIssueAccess<P, X>,
    pub initial_status: WorkflowInitialStatus<W>,
    pub statuses: WorkflowStatuses<W>,
    pub issue_sprints: PlanningSprints<S>,
    pub issue_versions: PlanningVersions<V>,
    pub issue_events: E,
    pub workflow_events: F,
    pub clock: C,
    pub ids: G,
}

fn issue_type(issue_type: SearchedType) -> IssueType {
    match issue_type {
        SearchedType::Epic => IssueType::Epic,
        SearchedType::Story => IssueType::Story,
        SearchedType::Task => IssueType::Task,
        SearchedType::Bug => IssueType::Bug,
        SearchedType::Subtask => IssueType::Subtask,
    }
}

fn searched_type(kind: IssueType) -> SearchedType {
    match kind {
        IssueType::Epic => SearchedType::Epic,
        IssueType::Story => SearchedType::Story,
        IssueType::Task => SearchedType::Task,
        IssueType::Bug => SearchedType::Bug,
        IssueType::Subtask => SearchedType::Subtask,
    }
}

fn priority(priority: SearchedPriority) -> Priority {
    match priority {
        SearchedPriority::Lowest => Priority::Lowest,
        SearchedPriority::Low => Priority::Low,
        SearchedPriority::Medium => Priority::Medium,
        SearchedPriority::High => Priority::High,
        SearchedPriority::Highest => Priority::Highest,
    }
}

fn status_category(group: StatusGroup) -> StatusCategory {
    match group {
        StatusGroup::ToDo => StatusCategory::ToDo,
        StatusGroup::InProgress => StatusCategory::InProgress,
        StatusGroup::Done => StatusCategory::Done,
    }
}

/// The rule of the issues a row breaks. Every violation is named, so a new
/// one does not compile until someone decides what an import says of it.
fn broken(violation: IssueViolation) -> RowProblem {
    match violation {
        IssueViolation::Title(TitleViolation::Empty) => RowProblem::TitleMissing,
        IssueViolation::Title(TitleViolation::TooLong) => RowProblem::TitleTooLong,
        IssueViolation::Title(TitleViolation::InvalidCharacter)
        | IssueViolation::DescriptionInvalidCharacter => RowProblem::InvalidCharacter,
        IssueViolation::SubtaskWithoutParent => RowProblem::ParentMissing,
        IssueViolation::SubtaskParentNotAllowed
        | IssueViolation::EpicWithParent
        | IssueViolation::ParentNotEpic => RowProblem::ParentNotAllowed,
        IssueViolation::ParentNotFound => RowProblem::ParentNotFound,
        IssueViolation::EpicWithPoints => RowProblem::PointsNotAllowed,
        IssueViolation::StartAfterDue => RowProblem::StartAfterDue,
        // It was open when the file was matched with the project.
        IssueViolation::SprintNotFound | IssueViolation::VersionNotFound => {
            RowProblem::ChangedMeanwhile
        }
        IssueViolation::Label(
            LabelViolation::Empty
            | LabelViolation::TooLong
            | LabelViolation::TooMany
            | LabelViolation::Repeated
            | LabelViolation::InvalidCharacter,
        ) => RowProblem::InvalidLabels,
        IssueViolation::Date(DateViolation::Malformed) => RowProblem::InvalidDate,
        // An import leaves out what a type does not have, and sets nothing
        // that blocks.
        IssueViolation::EpicWithSprint
        | IssueViolation::SubtaskWithSprint
        | IssueViolation::SubtaskWithVersion
        | IssueViolation::BlockedByItself
        | IssueViolation::BlockerNotFound
        | IssueViolation::TooManyBlockers
        | IssueViolation::BlockedInCircle => RowProblem::Refused,
    }
}

/// Why nothing was created, or the failure of the storage.
fn not_created(error: CreateIssueError) -> Result<RowProblem, StorageError> {
    Ok(match error {
        CreateIssueError::NotAllowed | CreateIssueError::NotFound => RowProblem::NotAllowed,
        CreateIssueError::NotPrepared => RowProblem::Refused,
        CreateIssueError::Violation(violation) => broken(violation),
        CreateIssueError::WorkflowChanged => RowProblem::ChangedMeanwhile,
        CreateIssueError::Storage(error) => return Err(failed(error.message)),
    })
}

fn not_edited(error: EditIssueError) -> Result<RowProblem, StorageError> {
    Ok(match error {
        EditIssueError::NotAllowed | EditIssueError::NotFound => RowProblem::NotAllowed,
        EditIssueError::AssigneeNotAllowed => RowProblem::AssigneeNotAllowed,
        EditIssueError::Violation(violation) => broken(violation),
        EditIssueError::IssueNotFound
        | EditIssueError::ChangedMeanwhile
        | EditIssueError::SprintClosed
        | EditIssueError::VersionReleased => RowProblem::ChangedMeanwhile,
        EditIssueError::Storage(error) => return Err(failed(error.message)),
    })
}

fn not_moved(error: TransitionIssueError) -> Result<RowProblem, StorageError> {
    Ok(match error {
        TransitionIssueError::NotAllowed | TransitionIssueError::NotFound => RowProblem::NotAllowed,
        TransitionIssueError::StatusNotFound | TransitionIssueError::StatusRetiring => {
            RowProblem::InvalidStatus
        }
        TransitionIssueError::IssueNotFound | TransitionIssueError::ChangedMeanwhile => {
            RowProblem::ChangedMeanwhile
        }
        // The issue keeps its place in the order.
        TransitionIssueError::RankExhausted => RowProblem::Refused,
        TransitionIssueError::Storage(error) => return Err(failed(error.message)),
    })
}

fn invalid_name(violation: StatusNameViolation) -> RowProblem {
    match violation {
        StatusNameViolation::Empty
        | StatusNameViolation::TooLong
        | StatusNameViolation::InvalidCharacter => RowProblem::InvalidStatus,
    }
}

fn not_added(error: ConfigureWorkflowError) -> Result<RowProblem, StorageError> {
    Ok(match error {
        ConfigureWorkflowError::NotAllowed | ConfigureWorkflowError::NotFound => {
            RowProblem::NotAllowed
        }
        ConfigureWorkflowError::Violation(violation) => match violation {
            WorkflowViolation::Name(violation) => invalid_name(violation),
            // Such as the name of a status that is being removed.
            WorkflowViolation::NameTaken => RowProblem::InvalidStatus,
            // Rules of other changes than adding.
            WorkflowViolation::StatusNotFound
            | WorkflowViolation::CategoryLeftEmpty(_)
            | WorkflowViolation::IsDefaultDone
            | WorkflowViolation::NotDone
            | WorkflowViolation::AlreadyDefaultDone
            | WorkflowViolation::SameName
            | WorkflowViolation::SameCategory
            | WorkflowViolation::IncompleteOrder
            | WorkflowViolation::SameOrder
            | WorkflowViolation::SplitColumn
            | WorkflowViolation::ColumnName(_)
            | WorkflowViolation::EmptyColumn
            | WorkflowViolation::ColumnLimitOutOfRange
            | WorkflowViolation::SameColumns
            | WorkflowViolation::StatusRetiring
            | WorkflowViolation::NotRetiring
            | WorkflowViolation::SameBoardMode => RowProblem::Refused,
        },
        ConfigureWorkflowError::Changed => RowProblem::ChangedMeanwhile,
        ConfigureWorkflowError::NotPrepared
        | ConfigureWorkflowError::StatusHasIssues
        | ConfigureWorkflowError::SprintActive => RowProblem::Refused,
        ConfigureWorkflowError::Storage(error) => return Err(failed(error.message)),
    })
}

/// An issue of that type that exists nowhere, for the rules of the domain
/// to look at as a parent.
fn any_issue(kind: IssueType) -> Option<Issue> {
    Some(Issue::restore(
        IssueId::new(Id::NIL),
        IssuesProjectId::new(Id::NIL),
        IssuesOrganizationId::new(Id::NIL),
        IssueNumber::FIRST,
        kind,
        IssueTitle::new("-").ok()?,
        None,
        StatusId::new(Id::NIL),
        None,
        None,
        None,
        None,
        Labels::default(),
        None::<IssueDate>,
        None,
        None,
        IssuesAccountId::new(Id::NIL),
        Timestamp::UNIX_EPOCH,
        Timestamp::UNIX_EPOCH,
        1,
        Rank::between(None, None).ok()?,
    ))
}

/// What creating the issue and then setting its fields would refuse, asked
/// to the domain of issues itself over an issue that is stored nowhere.
fn refusal(issue: &IssueToImport, parent: Option<SearchedType>) -> Option<RowProblem> {
    let parent = match parent {
        Some(kind) => match any_issue(issue_type(kind)) {
            Some(parent) => Some(parent),
            None => return Some(RowProblem::Refused),
        },
        None => None,
    };
    let actor = IssuesAccountId::new(Id::NIL);
    let status = Status {
        id: StatusId::new(Id::NIL),
        name: String::new(),
    };
    let draft = Issue::create(
        NewIssue {
            id: IssueId::new(Id::NIL),
            project_id: IssuesProjectId::new(Id::NIL),
            organization_id: IssuesOrganizationId::new(Id::NIL),
            project_key: &ProjectKey::new(""),
            issue_type: issue_type(issue.issue_type),
            title: &issue.title,
            description: issue.description.as_deref(),
            parent: parent.as_ref(),
            status: &status,
        },
        Creation {
            event_id: Id::NIL,
            actor,
            now: Timestamp::UNIX_EPOCH,
        },
    );
    let draft = match draft {
        Ok(draft) => draft,
        Err(violation) => return Some(broken(violation)),
    };
    let Ok(rank) = Rank::between(None, None) else {
        return Some(RowProblem::Refused);
    };
    let (created, _) = draft.numbered(IssueNumber::FIRST, rank);
    let start = issue.start.map(|date| date.to_string());
    let due = issue.due.map(|date| date.to_string());
    created
        .edit(
            IssueEdit {
                title: &issue.title,
                description: issue.description.as_deref(),
                assignee: None,
                priority: issue.priority.map(priority),
                points: issue.points,
                parent: parent.as_ref(),
                labels: &issue.labels,
                start_date: start.as_deref(),
                due_date: due.as_deref(),
                sprint: issue.sprint.map(|sprint| SprintId::new(sprint.as_id())),
                version: issue.version.map(|version| VersionId::new(version.as_id())),
                blockers: None,
            },
            Timestamp::UNIX_EPOCH,
        )
        .err()
        .map(broken)
}

/// Whether the issue asks for a field that creating it does not set.
fn has_other_fields(issue: &IssueToImport) -> bool {
    issue.assignee.is_some()
        || issue.priority.is_some()
        || issue.points.is_some()
        || !issue.labels.is_empty()
        || issue.sprint.is_some()
        || issue.version.is_some()
        || issue.start.is_some()
        || issue.due.is_some()
}

impl<A, P, X, W, S, V, I, E, F, C, G> ImportTarget
    for ProjectImportTarget<A, P, X, W, S, V, I, E, F, C, G>
where
    A: AccountRepository + Sync,
    P: ProjectRepository + Sync,
    X: OrganizationAccess + Sync,
    W: WorkflowRepository + Sync,
    S: SprintRepository + Sync,
    V: VersionRepository + Sync,
    I: IssueRepository + Sync,
    E: EventPublisher + Sync,
    F: WorkflowEventPublisher + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    /// One question for each thing named, and one for each member: none for
    /// each row.
    async fn context(
        &self,
        _actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<ImportContext, StorageError> {
        let found = self
            .projects
            .find_by_id(ProjectsProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        // Deleted since the permission was asked.
        let Some(found) = found else {
            return Ok(ImportContext::default());
        };

        let workflow = self
            .workflows
            .find(WorkflowProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        let mut statuses = Vec::new();
        if let Some(workflow) = workflow {
            let initial = workflow.initial_status().id();
            let mut offered: Vec<_> = workflow
                .statuses()
                .iter()
                .filter(|status| !status.is_retiring())
                .collect();
            // New issues start in the first one, wherever it was moved to.
            offered.sort_by_key(|status| status.id() != initial);
            statuses = offered
                .into_iter()
                .map(|status| Named {
                    id: SearchStatusId::new(status.id().as_id()),
                    name: status.name().as_str().to_owned(),
                })
                .collect();
        }

        // Whoever an edit of an issue would accept as assignee.
        let mut assignable = Vec::new();
        for member in members(&self.projects, &self.organizations, &found).await? {
            let answer = self
                .issue_access
                .permission(
                    IssuesAccountId::new(member),
                    IssuesOrganizationId::new(organization.as_id()),
                    IssuesProjectId::new(project.as_id()),
                    IssueAction::Write,
                )
                .await
                .map_err(|error| failed(error.message))?;
            if matches!(answer, IssuesPermission::Allowed { .. }) {
                assignable.push(member);
            }
        }
        let names = usernames(&self.accounts, BTreeSet::from_iter(assignable.clone())).await?;
        let people = assignable
            .into_iter()
            .filter_map(|account| {
                Some(Named {
                    id: AccountId::new(account),
                    name: names.get(&account)?.clone(),
                })
            })
            .collect();

        let mut sprints = self
            .sprints
            .list(PlanningProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        sprints.retain(|sprint| sprint.state() != SprintState::Closed);
        sprints.sort_by_key(|sprint| sprint.state() != SprintState::Active);
        let versions = self
            .versions
            .list(PlanningProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;

        let key = ProjectKey::new(found.key().as_str());
        let issues = self
            .issues
            .list(IssuesProjectId::new(project.as_id()))
            .await
            .map_err(|error| failed(error.message))?;

        Ok(ImportContext {
            statuses,
            people,
            sprints: sprints
                .iter()
                .map(|sprint| Named {
                    id: SearchSprintId::new(sprint.id().as_id()),
                    name: sprint.name().as_str().to_owned(),
                })
                .collect(),
            versions: versions
                .iter()
                .filter(|version| !version.is_released())
                .map(|version| Named {
                    id: SearchVersionId::new(version.id().as_id()),
                    name: version.name().as_str().to_owned(),
                })
                .collect(),
            issues: issues
                .iter()
                .map(|issue| ExistingIssue {
                    id: SearchIssueId::new(issue.id().as_id()),
                    key: issue.key(&key).to_string(),
                    issue_type: searched_type(issue.issue_type()),
                })
                .collect(),
        })
    }

    fn check(&self, issue: &IssueToImport, parent: Option<SearchedType>) -> Option<RowProblem> {
        refusal(issue, parent)
    }

    fn check_status(&self, name: &str) -> Option<RowProblem> {
        StatusName::new(name).err().map(invalid_name)
    }

    async fn create(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: &IssueToImport,
        parent: Option<SearchIssueId>,
    ) -> Result<CreateOutcome, StorageError> {
        let actor = IssuesAccountId::new(actor.as_id());
        let organization = IssuesOrganizationId::new(organization.as_id());
        let project = IssuesProjectId::new(project.as_id());
        let parent = parent.map(|parent| IssueId::new(parent.as_id()));

        let created = CreateIssue::new(
            &self.issues,
            &self.issue_access,
            &self.initial_status,
            &self.issue_events,
            &self.clock,
            &self.ids,
        )
        .execute(
            actor,
            organization,
            project,
            CreateIssueCommand {
                issue_type: issue_type(issue.issue_type),
                title: issue.title.clone(),
                description: issue.description.clone(),
                parent,
            },
        )
        .await;
        let mut current = match created {
            Ok(created) => created.issue,
            Err(error) => return Ok(CreateOutcome::Refused(not_created(error)?)),
        };
        let id = current.id();
        // The first step refused after creating it.
        let mut problem = None;

        if has_other_fields(issue) {
            let edited = EditIssue::new(
                &self.issues,
                &self.issue_access,
                &self.issue_sprints,
                &self.issue_versions,
                &self.issue_events,
                &self.clock,
                &self.ids,
            )
            .execute(
                actor,
                organization,
                project,
                EditIssueCommand {
                    issue: id,
                    expected_revision: current.revision(),
                    title: issue.title.clone(),
                    description: issue.description.clone(),
                    parent,
                    assignee: issue
                        .assignee
                        .map(|account| IssuesAccountId::new(account.as_id())),
                    priority: issue.priority.map(priority),
                    points: issue.points,
                    labels: issue.labels.clone(),
                    start_date: issue.start.map(|date| date.to_string()),
                    due_date: issue.due.map(|date| date.to_string()),
                    sprint: issue.sprint.map_or(SprintChoice::Keep, |sprint| {
                        SprintChoice::In(SprintId::new(sprint.as_id()))
                    }),
                    version: issue.version.map_or(VersionChoice::Keep, |version| {
                        VersionChoice::In(VersionId::new(version.as_id()))
                    }),
                    blocked_by: None,
                },
            )
            .await;
            match edited {
                Ok(edited) => current = edited.issue,
                Err(error) => problem = Some(not_edited(error)?),
            }
        }

        let wanted = issue.status.map(|status| StatusId::new(status.as_id()));
        if let Some(to) = wanted.filter(|to| *to != current.status_id()) {
            let moved = TransitionIssue::new(
                &self.issues,
                &self.issue_access,
                &self.statuses,
                &self.issue_events,
                &self.clock,
                &self.ids,
            )
            .execute(
                actor,
                organization,
                project,
                TransitionIssueCommand {
                    issue: id,
                    from: current.status_id(),
                    to,
                    placement: Placement::Keep,
                    neighbour_status: None,
                },
            )
            .await;
            if let Err(error) = moved {
                let refused = not_moved(error)?;
                problem = problem.or(Some(refused));
            }
        }

        Ok(CreateOutcome::Created {
            id: SearchIssueId::new(id.as_id()),
            problem,
        })
    }

    async fn create_status(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        name: &str,
        group: StatusGroup,
    ) -> Result<CreateStatusOutcome, StorageError> {
        // The use case reads the workflow and saves it only if nobody else
        // did meanwhile.
        let added = ConfigureWorkflow::new(
            &self.workflows,
            &self.workflow_access,
            &self.retirement,
            &self.issue_sprints,
            &self.workflow_events,
            &self.clock,
            &self.ids,
        )
        .execute(
            WorkflowAccountId::new(actor.as_id()),
            WorkflowOrganizationId::new(organization.as_id()),
            WorkflowProjectId::new(project.as_id()),
            WorkflowChange::AddStatus {
                name: name.to_owned(),
                category: status_category(group),
            },
        )
        .await;
        let workflow = match added {
            Ok(workflow) => workflow,
            Err(error) => return Ok(CreateStatusOutcome::Refused(not_added(error)?)),
        };
        // A new status goes after every other one, so after those of its
        // group.
        Ok(workflow.statuses().last().map_or(
            CreateStatusOutcome::Refused(RowProblem::Refused),
            |status| CreateStatusOutcome::Created(SearchStatusId::new(status.id().as_id())),
        ))
    }
}
