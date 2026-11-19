//! The bridges of the issues module answer what projects and workflow say
//! about a project (D40), over their in-memory adapters.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_integration::{ProjectsIssueAccess, WorkflowInitialStatus};
use ceiba_issues::application::ports::{
    InitialStatus, IssueAction, ProjectAccess, ProjectPermission,
};
use ceiba_issues::domain::{
    AccountId, OrganizationId as IssuesOrganizationId, ProjectId, ProjectKey,
};
use ceiba_kernel::{Id, Language, Timestamp};
use ceiba_projects::application::ports::{
    CreateProjectOutcome, OrganizationAccess, ProjectRepository, StorageError,
};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId, OrganizationStanding, Project, ProjectCode,
    ProjectId as ProjectsProjectId, ProjectKey as ProjectsKey, ProjectName, ProjectTemplate,
};
use ceiba_projects::testing::InMemoryProjectRepository;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId, Workflow, WorkflowTemplate,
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
