//! The bridges of the issues module answer what projects and workflow say
//! about a project (D40), and keep the copy of the writers from the
//! membership events of projects (D46), over their in-memory adapters.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_integration::{
    PROJECT_WRITERS, ProjectWritersReaction, ProjectsIssueAccess, WorkflowInitialStatus,
    WorkflowStatuses,
};
use ceiba_issues::application::ports::{
    InitialStatus, IssueAction, ProjectAccess, ProjectPermission, ProjectWriters, StatusInWorkflow,
    WorkflowStatus,
};
use ceiba_issues::domain::{
    AccountId, OrganizationId as IssuesOrganizationId, ProjectId, ProjectKey, Status,
};
use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_kernel::EventHandler;
use ceiba_kernel::{Id, Language, Timestamp};
use ceiba_projects::application::ports::{
    CreateProjectOutcome, OrganizationAccess, ProjectRepository, StorageError,
};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId, OrganizationStanding, Project, ProjectCode,
    ProjectEvent, ProjectId as ProjectsProjectId, ProjectKey as ProjectsKey, ProjectName,
    ProjectTemplate,
};
use ceiba_projects::testing::InMemoryProjectRepository;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, Change, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId, StatusCategory, StatusId as WorkflowStatusId, Workflow,
    WorkflowTemplate,
};
use ceiba_workflow::testing::InMemoryWorkflowRepository;
use futures::executor::block_on;

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

/// Every account may work in every organization.
struct EveryoneWorks;

impl OrganizationAccess for EveryoneWorks {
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
        Ok(OrganizationStanding::new(organization, account, true, 1, 1))
    }

    async fn owner_of(
        &self,
        _organization: OrganizationId,
    ) -> Result<Option<ProjectsAccountId>, StorageError> {
        Ok(None)
    }
}

/// A project with the key `PC`, and its admin.
async fn project(projects: &InMemoryProjectRepository) -> (Project, ProjectsAccountId) {
    let organization = OrganizationId::new(new_id());
    let admin = ProjectsAccountId::new(new_id());
    projects.put_standing(OrganizationStanding::new(organization, admin, true, 1, 1));
    let (project, membership, event) = Project::create(
        ProjectsProjectId::new(new_id()),
        new_id(),
        organization,
        ProjectsKey::new("PC").unwrap(),
        ProjectName::new("Portal de clientes").unwrap(),
        ProjectTemplate::Scrum,
        Language::Spanish,
        ProjectCode::from_entropy([7; ProjectCode::LENGTH]),
        admin,
        1,
        now(),
    );
    let outcome = projects
        .save_new(&project, &membership, &[event])
        .await
        .unwrap();
    assert_eq!(outcome, CreateProjectOutcome::Saved);
    (project, admin)
}

#[test]
fn the_admin_may_write_issues_and_gets_the_key_of_the_project() {
    block_on(async {
        let projects = InMemoryProjectRepository::default();
        let (project, admin) = project(&projects).await;
        let access = ProjectsIssueAccess::new(projects, EveryoneWorks);
        let organization = IssuesOrganizationId::new(project.organization_id().as_id());
        let project_id = ProjectId::new(project.id().as_id());
        let answer = access
            .permission(
                AccountId::new(admin.as_id()),
                organization,
                project_id,
                IssueAction::Write,
            )
            .await
            .unwrap();
        assert_eq!(
            answer,
            ProjectPermission::Allowed {
                key: ProjectKey::new("PC")
            }
        );
        // Whoever is not a member does not find it.
        let stranger = access
            .permission(
                AccountId::new(new_id()),
                organization,
                project_id,
                IssueAction::Write,
            )
            .await
            .unwrap();
        assert_eq!(stranger, ProjectPermission::NotFound);
    });
}

#[test]
fn a_new_issue_starts_in_the_first_to_do_status_of_the_workflow() {
    block_on(async {
        let workflows = InMemoryWorkflowRepository::new();
        let project = WorkflowProjectId::new(new_id());
        let statuses = WorkflowInitialStatus::new(workflows.clone());
        let issues_project = ProjectId::new(project.as_id());
        // Not prepared yet.
        assert_eq!(statuses.of(issues_project).await.unwrap(), None);
        let (workflow, event) = Workflow::from_template(
            project,
            WorkflowOrganizationId::new(new_id()),
            WorkflowTemplate::Scrum,
            Language::English,
            new_id,
            new_id(),
            WorkflowAccountId::new(new_id()),
            now(),
        );
        workflows.save_new(&workflow, &[event]).await.unwrap();
        let status = statuses.of(issues_project).await.unwrap().unwrap();
        assert_eq!(status.name, "To do");
        assert_eq!(status.id.as_id(), workflow.initial_status().id().as_id());
    });
}

#[test]
fn a_status_is_offered_retiring_or_missing_as_the_workflow_says() {
    block_on(async {
        let workflows = InMemoryWorkflowRepository::new();
        let project = WorkflowProjectId::new(new_id());
        let statuses = WorkflowStatuses::new(workflows.clone());
        let issues_project = ProjectId::new(project.as_id());
        let unknown = ceiba_issues::domain::StatusId::new(new_id());
        // Not prepared yet.
        assert_eq!(
            statuses.find(issues_project, unknown).await.unwrap(),
            StatusInWorkflow::Missing
        );
        let (mut workflow, event) = Workflow::from_template(
            project,
            WorkflowOrganizationId::new(new_id()),
            WorkflowTemplate::Scrum,
            Language::English,
            new_id,
            new_id(),
            WorkflowAccountId::new(new_id()),
            now(),
        );
        let change = || Change {
            event_id: new_id(),
            actor: WorkflowAccountId::new(new_id()),
            now: now(),
        };
        // A second to-do status, so that one can be removed (D37).
        let review = WorkflowStatusId::new(new_id());
        let added = workflow
            .add_status(review, "Review", StatusCategory::ToDo, change())
            .unwrap();
        let retiring = workflow.begin_removal(review, change()).unwrap();
        workflows
            .save_new(&workflow, &[event, added, retiring])
            .await
            .unwrap();
        let initial = workflow.initial_status();
        let as_issues = |id: WorkflowStatusId| ceiba_issues::domain::StatusId::new(id.as_id());
        assert_eq!(
            statuses
                .find(issues_project, as_issues(initial.id()))
                .await
                .unwrap(),
            StatusInWorkflow::Offered(Status {
                id: as_issues(initial.id()),
                name: "To do".to_owned(),
            })
        );
        assert_eq!(
            statuses
                .find(issues_project, as_issues(review))
                .await
                .unwrap(),
            StatusInWorkflow::Retiring(Status {
                id: as_issues(review),
                name: "Review".to_owned(),
            })
        );
        assert_eq!(
            statuses.find(issues_project, unknown).await.unwrap(),
            StatusInWorkflow::Missing
        );
    });
}

#[test]
fn the_writers_are_who_may_write_issues_in_the_project() {
    block_on(async {
        let projects = InMemoryProjectRepository::default();
        let (project, admin) = project(&projects).await;
        let access = ProjectsIssueAccess::new(projects, EveryoneWorks);
        let project_id = ProjectId::new(project.id().as_id());
        assert!(
            access
                .may_write(project_id, AccountId::new(admin.as_id()))
                .await
                .unwrap()
        );
        // Whoever is not a member, and anyone in a project that does not
        // exist, may not.
        assert!(
            !access
                .may_write(project_id, AccountId::new(new_id()))
                .await
                .unwrap()
        );
        assert!(
            !access
                .may_write(ProjectId::new(new_id()), AccountId::new(admin.as_id()))
                .await
                .unwrap()
        );
    });
}

#[test]
fn the_reaction_records_what_projects_answers_now() {
    block_on(async {
        let projects = InMemoryProjectRepository::default();
        let (project, admin) = project(&projects).await;
        let issues = InMemoryIssueRepository::new();
        let reaction = ProjectWritersReaction::new(
            issues.clone(),
            ProjectsIssueAccess::new(projects, EveryoneWorks),
        );
        assert_eq!(reaction.subscription(), PROJECT_WRITERS);
        let project_id = ProjectId::new(project.id().as_id());
        let stranger = ProjectsAccountId::new(new_id());
        // A removal of someone who is not a member any more: the copy learns
        // they may not write, whatever the event says.
        let removed = ProjectEvent::MemberRemoved {
            event_id: new_id(),
            project_id: project.id(),
            account_id: stranger,
            removed_by: admin,
            occurred_at: now(),
        };
        reaction.handle(&removed).await.unwrap();
        assert_eq!(
            issues.writer(project_id, AccountId::new(stranger.as_id())),
            Some(false)
        );
        // An event about the admin, even an old one about a removal: the
        // copy follows what projects answers now. Twice changes nothing.
        let about_admin = ProjectEvent::MemberRemoved {
            event_id: new_id(),
            project_id: project.id(),
            account_id: admin,
            removed_by: admin,
            occurred_at: now(),
        };
        reaction.handle(&about_admin).await.unwrap();
        reaction.handle(&about_admin).await.unwrap();
        assert_eq!(
            issues.writer(project_id, AccountId::new(admin.as_id())),
            Some(true)
        );
        // Regenerating the code says nothing about who writes.
        let regenerated = ProjectEvent::ProjectCodeRegenerated {
            event_id: new_id(),
            project_id: project.id(),
            regenerated_by: stranger,
            occurred_at: now(),
        };
        reaction.handle(&regenerated).await.unwrap();
        assert_eq!(
            issues.writer(project_id, AccountId::new(stranger.as_id())),
            Some(false)
        );
    });
}
