//! The bridge of the CSV import (E8-5): the names a file may refer to, and
//! the issues and statuses it creates, over the in-memory adapters of the
//! modules that own them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_identity::domain::{Account, AccountId as IdentityAccountId, Username};
use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_integration::{
    IssuesStatusRetirement, PlanningSprints, PlanningVersions, ProjectImportTarget,
    ProjectsIssueAccess, ProjectsWorkflowAccess, WorkflowInitialStatus, WorkflowStatuses,
};
use ceiba_issues::application::ports::{
    EventPublisher, IssueRepository, StorageError as IssuesStorageError,
};
use ceiba_issues::domain::{
    Issue, IssueDate, IssueEvent, IssueId as IssuesIssueId, ProjectId as IssuesProjectId,
};
use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_kernel::{Clock, Id, IdGenerator, Language, Timestamp};
use ceiba_planning::application::ports::{SprintRepository, VersionRepository};
use ceiba_planning::domain::{
    AccountId as PlanningAccountId, OrganizationId as PlanningOrganizationId,
    ProjectId as PlanningProjectId, Sprint, SprintAttributes, SprintCreation, SprintId, Version,
    VersionAttributes, VersionChange, VersionId,
};
use ceiba_planning::testing::{InMemorySprintRepository, InMemoryVersionRepository};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository, StorageError};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId, OrganizationStanding, Project, ProjectCode,
    ProjectId, ProjectKey as ProjectsKey, ProjectName, ProjectTemplate, Role,
};
use ceiba_projects::testing::InMemoryProjectRepository;
use ceiba_search::application::ports::{CreateOutcome, CreateStatusOutcome, ImportTarget};
use ceiba_search::domain::{
    AccountId, IssueId, IssueToImport, IssueType as SearchedType,
    OrganizationId as SearchOrganizationId, Priority, ProjectId as SearchProjectId, RowProblem,
    SprintId as SearchSprintId, StatusGroup, StatusId as SearchStatusId,
    VersionId as SearchVersionId,
};
use ceiba_workflow::application::ports::{
    EventPublisher as WorkflowEventPublisher, StorageError as WorkflowStorageError,
    WorkflowRepository,
};
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, Change, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId, StatusCategory, Workflow, WorkflowEvent, WorkflowTemplate,
};
use ceiba_workflow::testing::InMemoryWorkflowRepository;
use futures::executor::block_on;

/// That day of December 2026, as an import reads it.
macro_rules! day {
    ($day:literal) => {
        IssueDate::parse(concat!("2026-12-", $day)).unwrap().date()
    };
}

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-12-24T10:00:00Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

struct Stopped;

impl Clock for Stopped {
    fn now(&self) -> Timestamp {
        now()
    }
}

struct NewIds;

impl IdGenerator for NewIds {
    fn generate(&self) -> Id {
        new_id()
    }
}

struct Silent;

impl EventPublisher for Silent {
    async fn publish(&self, _event: IssueEvent) -> Result<(), IssuesStorageError> {
        Ok(())
    }
}

impl WorkflowEventPublisher for Silent {
    async fn publish(&self, _event: WorkflowEvent) -> Result<(), WorkflowStorageError> {
        Ok(())
    }
}

/// Every account but those listed may work in every organization.
#[derive(Clone, Default)]
struct Works {
    but: Vec<ProjectsAccountId>,
}

impl OrganizationAccess for Works {
    async fn may_create_projects(
        &self,
        _actor: ProjectsAccountId,
        _organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        Ok(true)
    }

    async fn may_administer_projects(
        &self,
        _actor: ProjectsAccountId,
        _organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        Ok(false)
    }

    async fn standing(
        &self,
        account: ProjectsAccountId,
        organization: OrganizationId,
    ) -> Result<OrganizationStanding, StorageError> {
        let works = !self.but.contains(&account);
        Ok(OrganizationStanding::new(
            organization,
            account,
            works,
            1,
            1,
        ))
    }

    async fn owner_of(
        &self,
        _organization: OrganizationId,
    ) -> Result<Option<ProjectsAccountId>, StorageError> {
        Ok(None)
    }
}

type Target = ProjectImportTarget<
    InMemoryAccountRepository,
    InMemoryProjectRepository,
    Works,
    InMemoryWorkflowRepository,
    InMemorySprintRepository,
    InMemoryVersionRepository,
    InMemoryIssueRepository,
    Silent,
    Silent,
    Stopped,
    NewIds,
>;

/// A project with the key `PC` and the Scrum workflow in Spanish: `ana` its
/// admin, `luis` a member, `sara` who only reads and `nora`, a member who
/// may no longer work in the organization.
struct Team {
    accounts: InMemoryAccountRepository,
    projects: InMemoryProjectRepository,
    organizations: Works,
    workflows: InMemoryWorkflowRepository,
    sprints: InMemorySprintRepository,
    versions: InMemoryVersionRepository,
    issues: InMemoryIssueRepository,
    project: Project,
    ana: ProjectsAccountId,
    luis: ProjectsAccountId,
    sara: ProjectsAccountId,
}

async fn team() -> Team {
    let projects = InMemoryProjectRepository::default();
    let accounts = InMemoryAccountRepository::default();
    let organization = OrganizationId::new(new_id());
    let [ana, luis, sara, nora] = [(); 4].map(|()| ProjectsAccountId::new(new_id()));
    for (id, name) in [(ana, "ana"), (luis, "luis"), (sara, "sara"), (nora, "nora")] {
        accounts.insert_account_directly(&Account::restore(
            IdentityAccountId::new(id.as_id()),
            Username::new(name).unwrap(),
            None,
            None,
            1,
            true,
            now(),
            now(),
        ));
    }
    let standing = |account| OrganizationStanding::new(organization, account, true, 1, 1);
    projects.put_standing(standing(ana));
    let (mut project, membership, event) = Project::create(
        ProjectId::new(new_id()),
        new_id(),
        organization,
        ProjectsKey::new("PC").unwrap(),
        ProjectName::new("Portal de clientes").unwrap(),
        ProjectTemplate::Scrum,
        Language::Spanish,
        ProjectCode::from_entropy([7; ProjectCode::LENGTH]),
        ana,
        1,
        now(),
    );
    projects
        .save_new(&project, &membership, &[event])
        .await
        .unwrap();
    for (account, role) in [
        (luis, Role::Member),
        (sara, Role::ReadOnly),
        (nora, Role::Member),
    ] {
        projects.put_standing(standing(account));
        let members = projects.find_memberships(project.id()).await.unwrap();
        let update = project
            .add_member(&members, &standing(account), role, ana, new_id, now())
            .unwrap();
        projects
            .save_members(&project, &update.changes, &update.events, None)
            .await
            .unwrap();
    }
    let workflows = InMemoryWorkflowRepository::new();
    let (workflow, event) = Workflow::from_template(
        WorkflowProjectId::new(project.id().as_id()),
        WorkflowOrganizationId::new(organization.as_id()),
        WorkflowTemplate::Scrum,
        Language::Spanish,
        new_id,
        new_id(),
        WorkflowAccountId::new(ana.as_id()),
        now(),
    );
    workflows.save_new(&workflow, &[event]).await.unwrap();
    Team {
        accounts,
        projects,
        organizations: Works { but: vec![nora] },
        workflows,
        sprints: InMemorySprintRepository::new(),
        versions: InMemoryVersionRepository::new(),
        issues: InMemoryIssueRepository::new(),
        project,
        ana,
        luis,
        sara,
    }
}

impl Team {
    fn target(&self) -> Target {
        let access = || ProjectsIssueAccess::new(self.projects.clone(), self.organizations.clone());
        ProjectImportTarget {
            accounts: self.accounts.clone(),
            projects: self.projects.clone(),
            organizations: self.organizations.clone(),
            workflows: self.workflows.clone(),
            workflow_access: ProjectsWorkflowAccess::new(
                self.projects.clone(),
                self.organizations.clone(),
            ),
            retirement: IssuesStatusRetirement::new(self.issues.clone()),
            sprints: self.sprints.clone(),
            versions: self.versions.clone(),
            issues: self.issues.clone(),
            issue_access: access(),
            initial_status: WorkflowInitialStatus::new(self.workflows.clone()),
            statuses: WorkflowStatuses::new(self.workflows.clone()),
            issue_sprints: PlanningSprints::new(self.sprints.clone()),
            issue_versions: PlanningVersions::new(self.versions.clone()),
            issue_events: Silent,
            workflow_events: Silent,
            clock: Stopped,
            ids: NewIds,
        }
    }

    fn organization(&self) -> SearchOrganizationId {
        SearchOrganizationId::new(self.project.organization_id().as_id())
    }

    fn project(&self) -> SearchProjectId {
        SearchProjectId::new(self.project.id().as_id())
    }

    async fn workflow(&self) -> Workflow {
        self.workflows
            .find(WorkflowProjectId::new(self.project.id().as_id()))
            .await
            .unwrap()
            .unwrap()
    }

    /// The status of the workflow with that name.
    async fn status(&self, name: &str) -> SearchStatusId {
        let workflow = self.workflow().await;
        let found = workflow
            .statuses()
            .iter()
            .find(|status| status.name().as_str() == name);
        SearchStatusId::new(found.unwrap().id().as_id())
    }

    /// Stores a sprint in that state.
    async fn sprint(&self, name: &str, started: bool, closed: bool) -> SearchSprintId {
        let actor = PlanningAccountId::new(self.ana.as_id());
        let (mut sprint, event) = Sprint::create(
            SprintId::new(new_id()),
            PlanningOrganizationId::new(self.project.organization_id().as_id()),
            PlanningProjectId::new(self.project.id().as_id()),
            SprintAttributes {
                name,
                goal: None,
                start_date: Some("2026-12-01"),
                end_date: Some("2026-12-15"),
            },
            SprintCreation {
                event_id: new_id(),
                actor,
                now: now(),
            },
        )
        .unwrap();
        if started {
            sprint = sprint.start(new_id(), actor, now()).unwrap().0;
        }
        if closed {
            sprint = sprint.close(new_id(), actor, now(), None).unwrap().0;
        }
        let id = SearchSprintId::new(sprint.id().as_id());
        self.sprints.create(sprint, event).await.unwrap();
        id
    }

    async fn version(&self, name: &str, released: bool) -> SearchVersionId {
        let change = || VersionChange {
            event_id: new_id(),
            actor: PlanningAccountId::new(self.ana.as_id()),
            now: now(),
        };
        let (mut version, event) = Version::create(
            VersionId::new(new_id()),
            PlanningOrganizationId::new(self.project.organization_id().as_id()),
            PlanningProjectId::new(self.project.id().as_id()),
            VersionAttributes {
                name,
                description: None,
                release_date: None,
            },
            change(),
        )
        .unwrap();
        if released {
            version = version.release(None, change()).unwrap().0;
        }
        let id = SearchVersionId::new(version.id().as_id());
        self.versions.create(version, event).await.unwrap();
        id
    }

    async fn create(
        &self,
        actor: ProjectsAccountId,
        issue: &IssueToImport,
        parent: Option<IssueId>,
    ) -> CreateOutcome {
        self.target()
            .create(
                AccountId::new(actor.as_id()),
                self.organization(),
                self.project(),
                issue,
                parent,
            )
            .await
            .unwrap()
    }

    /// Creates it and checks that nothing was refused.
    async fn created(&self, issue: &IssueToImport, parent: Option<IssueId>) -> IssueId {
        match self.create(self.luis, issue, parent).await {
            CreateOutcome::Created { id, problem: None } => id,
            other => panic!("{:?}: {other:?}", issue.title),
        }
    }

    async fn stored(&self, id: IssueId) -> Issue {
        self.issues
            .find(IssuesIssueId::new(id.as_id()))
            .await
            .unwrap()
            .unwrap()
    }

    async fn add_status(
        &self,
        actor: ProjectsAccountId,
        name: &str,
        group: StatusGroup,
    ) -> CreateStatusOutcome {
        self.target()
            .create_status(
                AccountId::new(actor.as_id()),
                self.organization(),
                self.project(),
                name,
                group,
            )
            .await
            .unwrap()
    }
}

fn row(issue_type: SearchedType, title: &str) -> IssueToImport {
    IssueToImport {
        row: 2,
        issue_type,
        title: title.to_owned(),
        description: None,
        status: None,
        assignee: None,
        priority: None,
        points: None,
        labels: Vec::new(),
        sprint: None,
        version: None,
        start: None,
        due: None,
    }
}

#[test]
fn a_file_may_only_name_what_an_issue_can_be_given() {
    block_on(async {
        let team = team().await;
        team.sprint("Cerrado", true, true).await;
        let planned = team.sprint("Planeado", false, false).await;
        let active = team.sprint("Activo", true, false).await;
        team.version("0.9", true).await;
        let open = team.version("1.0", false).await;
        // A status being removed, and the done one moved to the front.
        let mut workflow = team.workflow().await;
        let change = || Change {
            event_id: new_id(),
            actor: WorkflowAccountId::new(team.ana.as_id()),
            now: now(),
        };
        let mut order: Vec<_> = workflow
            .statuses()
            .iter()
            .map(|status| status.id())
            .collect();
        order.rotate_right(1);
        let reordered = workflow.reorder(&order, change()).unwrap();
        team.workflows.save(&workflow, &[reordered]).await.unwrap();
        let doing = workflow
            .statuses()
            .iter()
            .find(|status| status.name().as_str() == "En curso")
            .unwrap()
            .id();
        let added = workflow
            .add_status(
                ceiba_workflow::domain::StatusId::new(new_id()),
                "Revisión",
                StatusCategory::InProgress,
                change(),
            )
            .unwrap();
        team.workflows.save(&workflow, &[added]).await.unwrap();
        let removing = workflow.begin_removal(doing, change()).unwrap();
        team.workflows.save(&workflow, &[removing]).await.unwrap();
        let story = team
            .created(&row(SearchedType::Story, "Entrar"), None)
            .await;

        let context = team
            .target()
            .context(
                AccountId::new(team.luis.as_id()),
                team.organization(),
                team.project(),
            )
            .await
            .unwrap();

        let statuses: Vec<_> = context.statuses.iter().map(|named| &named.name).collect();
        assert_eq!(statuses, ["Por hacer", "Hecho", "Revisión"]);
        let mut people: Vec<_> = context.people.iter().map(|named| &named.name).collect();
        people.sort();
        assert_eq!(people, ["ana", "luis"]);
        let sprints: Vec<_> = context.sprints.iter().map(|named| named.id).collect();
        assert_eq!(sprints, [active, planned]);
        let versions: Vec<_> = context.versions.iter().map(|named| named.id).collect();
        assert_eq!(versions, [open]);
        assert_eq!(context.issues.len(), 1);
        assert_eq!(context.issues[0].id, story);
        assert_eq!(context.issues[0].key, "PC-1");
        assert_eq!(context.issues[0].issue_type, SearchedType::Story);
    });
}

#[test]
fn an_issue_is_created_with_every_field_and_in_its_status() {
    block_on(async {
        let team = team().await;
        let sprint = team.sprint("Activo", true, false).await;
        let version = team.version("1.0", false).await;
        let epic = team.created(&row(SearchedType::Epic, "Acceso"), None).await;
        let done = team.status("Hecho").await;
        let issue = IssueToImport {
            description: Some("Con ñandú".to_owned()),
            status: Some(done),
            assignee: Some(AccountId::new(team.ana.as_id())),
            priority: Some(Priority::Highest),
            points: Some(3),
            labels: vec!["ux".to_owned(), "api".to_owned()],
            sprint: Some(sprint),
            version: Some(version),
            start: Some(day!("01")),
            due: Some(day!("24")),
            ..row(SearchedType::Story, "Entrar")
        };

        let stored = team.stored(team.created(&issue, Some(epic)).await).await;

        assert_eq!(stored.title().as_str(), "Entrar");
        assert_eq!(stored.description(), Some("Con ñandú"));
        assert_eq!(stored.status_id().as_id(), done.as_id());
        assert_eq!(stored.parent_id().unwrap().as_id(), epic.as_id());
        assert_eq!(stored.assignee_id().unwrap().as_id(), team.ana.as_id());
        assert_eq!(stored.reporter_id().as_id(), team.luis.as_id());
        assert_eq!(stored.priority().unwrap().as_str(), "highest");
        assert_eq!(stored.points().unwrap().get(), 3);
        let labels: Vec<_> = stored.labels().iter().map(|label| label.as_str()).collect();
        assert_eq!(labels, ["api", "ux"]);
        assert_eq!(stored.sprint_id().unwrap().as_id(), sprint.as_id());
        assert_eq!(stored.version_id().unwrap().as_id(), version.as_id());
        assert_eq!(stored.start_date().unwrap().to_string(), "2026-12-01");
        assert_eq!(stored.due_date().unwrap().to_string(), "2026-12-24");
        // Created, edited once and moved.
        assert_eq!(stored.revision(), 3);
    });
}

#[test]
fn an_issue_without_other_fields_is_only_created() {
    block_on(async {
        let team = team().await;
        let first = team.status("Por hacer").await;
        let issue = IssueToImport {
            status: Some(first),
            ..row(SearchedType::Task, "Publicar")
        };
        let id = team.created(&issue, None).await;
        assert_eq!(team.stored(id).await.revision(), 1);
    });
}

#[test]
fn a_refused_field_leaves_the_issue_created_and_still_moves_it() {
    block_on(async {
        let team = team().await;
        let done = team.status("Hecho").await;
        let issue = IssueToImport {
            status: Some(done),
            // Who only reads may not be given issues.
            assignee: Some(AccountId::new(team.sara.as_id())),
            ..row(SearchedType::Task, "Publicar")
        };
        let outcome = team.create(team.luis, &issue, None).await;
        let CreateOutcome::Created {
            id,
            problem: Some(problem),
        } = outcome
        else {
            panic!("{outcome:?}");
        };
        assert_eq!(problem, RowProblem::AssigneeNotAllowed);
        let stored = team.stored(id).await;
        assert_eq!(stored.assignee_id(), None);
        assert_eq!(stored.status_id().as_id(), done.as_id());
    });
}

#[test]
fn a_refused_move_leaves_the_issue_where_it_started() {
    block_on(async {
        let team = team().await;
        let issue = IssueToImport {
            status: Some(SearchStatusId::new(new_id())),
            ..row(SearchedType::Task, "Publicar")
        };
        let outcome = team.create(team.luis, &issue, None).await;
        assert!(
            matches!(
                outcome,
                CreateOutcome::Created {
                    problem: Some(RowProblem::InvalidStatus),
                    ..
                }
            ),
            "{outcome:?}"
        );
    });
}

#[test]
fn a_refused_creation_creates_nothing() {
    block_on(async {
        let team = team().await;
        let task = row(SearchedType::Task, "Publicar");
        let subtask = row(SearchedType::Subtask, "Parte");
        let refusals = [
            (team.luis, &subtask, None, RowProblem::ParentMissing),
            (
                team.luis,
                &task,
                Some(IssueId::new(new_id())),
                RowProblem::ParentNotFound,
            ),
            (team.sara, &task, None, RowProblem::NotAllowed),
        ];
        for (actor, issue, parent, problem) in refusals {
            let outcome = team.create(actor, issue, parent).await;
            assert_eq!(outcome, CreateOutcome::Refused(problem));
        }
        let project = IssuesProjectId::new(team.project.id().as_id());
        assert!(team.issues.issues_of(project).is_empty());
    });
}

#[test]
fn a_row_is_checked_by_the_rules_of_the_issues() {
    block_on(async {
        let team = team().await;
        let target = team.target();
        let task = || row(SearchedType::Task, "Publicar");
        let labels = |count: usize| (0..count).map(|label| format!("l{label}")).collect();
        let cases = [
            (
                row(SearchedType::Task, "  "),
                None,
                RowProblem::TitleMissing,
            ),
            (
                row(SearchedType::Task, &"a".repeat(256)),
                None,
                RowProblem::TitleTooLong,
            ),
            (
                row(SearchedType::Task, "a\0"),
                None,
                RowProblem::InvalidCharacter,
            ),
            (
                IssueToImport {
                    description: Some("a\0".to_owned()),
                    ..task()
                },
                None,
                RowProblem::InvalidCharacter,
            ),
            (
                row(SearchedType::Subtask, "Parte"),
                None,
                RowProblem::ParentMissing,
            ),
            (
                row(SearchedType::Subtask, "Parte"),
                Some(SearchedType::Epic),
                RowProblem::ParentNotAllowed,
            ),
            (
                row(SearchedType::Subtask, "Parte"),
                Some(SearchedType::Subtask),
                RowProblem::ParentNotAllowed,
            ),
            (
                row(SearchedType::Epic, "Épica"),
                Some(SearchedType::Epic),
                RowProblem::ParentNotAllowed,
            ),
            (
                task(),
                Some(SearchedType::Story),
                RowProblem::ParentNotAllowed,
            ),
            (
                IssueToImport {
                    points: Some(1),
                    ..row(SearchedType::Epic, "Épica")
                },
                None,
                RowProblem::PointsNotAllowed,
            ),
            (
                IssueToImport {
                    start: Some(day!("02")),
                    due: Some(day!("01")),
                    ..task()
                },
                None,
                RowProblem::StartAfterDue,
            ),
            (
                IssueToImport {
                    labels: labels(11),
                    ..task()
                },
                None,
                RowProblem::InvalidLabels,
            ),
            (
                IssueToImport {
                    labels: vec!["a".repeat(33)],
                    ..task()
                },
                None,
                RowProblem::InvalidLabels,
            ),
        ];
        for (issue, parent, problem) in cases {
            assert_eq!(target.check(&issue, parent), Some(problem), "{issue:?}");
        }
        let fine = IssueToImport {
            labels: labels(10),
            ..task()
        };
        assert_eq!(target.check(&fine, Some(SearchedType::Epic)), None);
        assert_eq!(target.check_status("Revisión"), None);
        for name in ["", "a\0", &"a".repeat(41)] {
            assert_eq!(
                target.check_status(name),
                Some(RowProblem::InvalidStatus),
                "{name:?}"
            );
        }
    });
}

/// One row of each type with all it can have: what `check` lets through,
/// `create` does not refuse.
#[test]
fn what_is_checked_is_created() {
    block_on(async {
        let team = team().await;
        let sprint = team.sprint("Activo", true, false).await;
        let version = team.version("1.0", false).await;
        let done = team.status("Hecho").await;
        let full = |issue_type: SearchedType| {
            let planned = !matches!(issue_type, SearchedType::Epic | SearchedType::Subtask);
            IssueToImport {
                description: Some("Texto".to_owned()),
                status: Some(done),
                assignee: Some(AccountId::new(team.luis.as_id())),
                priority: Some(Priority::Low),
                points: (issue_type != SearchedType::Epic).then_some(0),
                labels: vec!["a".repeat(32)],
                sprint: planned.then_some(sprint),
                version: (issue_type != SearchedType::Subtask).then_some(version),
                start: Some(day!("01")),
                due: Some(day!("01")),
                ..row(issue_type, &"é".repeat(255))
            }
        };
        let epic = full(SearchedType::Epic);
        assert_eq!(team.target().check(&epic, None), None);
        let epic = team.created(&epic, None).await;
        for issue_type in [SearchedType::Story, SearchedType::Task, SearchedType::Bug] {
            let issue = full(issue_type);
            assert_eq!(
                team.target().check(&issue, Some(SearchedType::Epic)),
                None,
                "{issue_type:?}"
            );
            let parent = team.created(&issue, Some(epic)).await;
            let subtask = full(SearchedType::Subtask);
            assert_eq!(team.target().check(&subtask, Some(issue_type)), None);
            team.created(&subtask, Some(parent)).await;
        }
    });
}

#[test]
fn a_status_is_added_after_those_of_its_group() {
    block_on(async {
        let team = team().await;
        let outcome = team
            .add_status(team.ana, "Revisión", StatusGroup::InProgress)
            .await;
        let CreateStatusOutcome::Created(id) = outcome else {
            panic!("{outcome:?}");
        };
        let workflow = team.workflow().await;
        let of_group: Vec<_> = workflow
            .statuses()
            .iter()
            .filter(|status| status.category() == StatusCategory::InProgress)
            .collect();
        assert_eq!(of_group.last().unwrap().id().as_id(), id.as_id());
        assert_eq!(of_group.last().unwrap().name().as_str(), "Revisión");
    });
}

#[test]
fn a_status_the_workflow_does_not_take_says_why() {
    block_on(async {
        let team = team().await;
        let long = "a".repeat(41);
        for (actor, name, problem) in [
            (team.luis, "Revisión", RowProblem::NotAllowed),
            (team.ana, "en curso", RowProblem::InvalidStatus),
            (team.ana, long.as_str(), RowProblem::InvalidStatus),
        ] {
            let outcome = team.add_status(actor, name, StatusGroup::Done).await;
            assert_eq!(outcome, CreateStatusOutcome::Refused(problem), "{name}");
        }
        let project = WorkflowProjectId::new(team.project.id().as_id());
        team.workflows.change_before_next_save(project);
        let outcome = team.add_status(team.ana, "Otra", StatusGroup::Done).await;
        assert_eq!(
            outcome,
            CreateStatusOutcome::Refused(RowProblem::ChangedMeanwhile)
        );
    });
}

#[test]
fn a_failure_of_the_storage_is_not_a_problem_of_a_row() {
    block_on(async {
        let team = team().await;
        team.workflows.fail_next_save("down");
        let added = team
            .target()
            .create_status(
                AccountId::new(team.ana.as_id()),
                team.organization(),
                team.project(),
                "Otra",
                StatusGroup::Done,
            )
            .await;
        assert_eq!(added.unwrap_err().message, "down");
    });
}
