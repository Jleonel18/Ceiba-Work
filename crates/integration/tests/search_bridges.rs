//! The bridges of the search module (E8-1, E8-2): what each role may do, and
//! the issues of a project with the names a query compares with, over the
//! in-memory adapters of the modules that own them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_identity::domain::{Account, AccountId as IdentityAccountId, Username};
use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_integration::{ProjectSearchableIssues, ProjectsSearchAccess};
use ceiba_issues::application::ports::{CreateOutcome, IssueRepository, SavedEdit};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, Creation, Issue, IssueEdit, IssueId, IssueType, NewIssue,
    OrganizationId as IssuesOrganizationId, Priority, ProjectId as IssuesProjectId, ProjectKey,
    SprintId as IssuesSprintId, Status, StatusId, VersionId as IssuesVersionId,
};
use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_kernel::{Id, Language, Timestamp};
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
use ceiba_search::application::ports::{
    ProjectAccess, ProjectPermission, SearchAction, SearchableIssues,
};
use ceiba_search::domain::{
    AccountId, OrganizationId as SearchOrganizationId, ProjectId as SearchProjectId, Query,
    SearchedSprint, StatusGroup,
};
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId, Workflow, WorkflowTemplate,
};
use ceiba_workflow::testing::InMemoryWorkflowRepository;
use futures::executor::block_on;

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-12-24T10:00:00Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

/// Every account may work in every organization.
#[derive(Clone)]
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

/// A project with the key `PC`, with an admin, a member and a reader.
struct Team {
    projects: InMemoryProjectRepository,
    project: Project,
    admin: ProjectsAccountId,
    member: ProjectsAccountId,
    reader: ProjectsAccountId,
}

async fn team() -> Team {
    let projects = InMemoryProjectRepository::default();
    let organization = OrganizationId::new(new_id());
    let admin = ProjectsAccountId::new(new_id());
    let member = ProjectsAccountId::new(new_id());
    let reader = ProjectsAccountId::new(new_id());
    let standing = |account| OrganizationStanding::new(organization, account, true, 1, 1);
    projects.put_standing(standing(admin));
    let (mut project, membership, event) = Project::create(
        ProjectId::new(new_id()),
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
    projects
        .save_new(&project, &membership, &[event])
        .await
        .unwrap();
    for (account, role) in [(member, Role::Member), (reader, Role::ReadOnly)] {
        projects.put_standing(standing(account));
        let members = projects.find_memberships(project.id()).await.unwrap();
        let update = project
            .add_member(&members, &standing(account), role, admin, new_id, now())
            .unwrap();
        projects
            .save_members(&project, &update.changes, &update.events, None)
            .await
            .unwrap();
    }
    Team {
        projects,
        project,
        admin,
        member,
        reader,
    }
}

#[test]
fn each_role_may_do_what_projects_says() {
    block_on(async {
        let team = team().await;
        let access = ProjectsSearchAccess::new(team.projects.clone(), EveryoneWorks);
        let organization = SearchOrganizationId::new(team.project.organization_id().as_id());
        let project = SearchProjectId::new(team.project.id().as_id());
        let actions = [
            SearchAction::View,
            SearchAction::Share,
            SearchAction::ManageShared,
            SearchAction::Export,
            SearchAction::Import,
            SearchAction::CreateStatuses,
        ];
        let allowed = [
            (team.admin, [true, true, true, true, true, true]),
            (team.member, [true, true, false, true, true, false]),
            (team.reader, [true, false, false, true, false, false]),
        ];
        for (account, expected) in allowed {
            for (action, expected) in actions.into_iter().zip(expected) {
                let answer = access
                    .permission(
                        AccountId::new(account.as_id()),
                        organization,
                        project,
                        action,
                    )
                    .await
                    .unwrap();
                let expected = if expected {
                    ProjectPermission::Allowed
                } else {
                    ProjectPermission::NotAllowed
                };
                assert_eq!(answer, expected, "{action:?}");
            }
        }
        let stranger = access
            .permission(
                AccountId::new(new_id()),
                organization,
                project,
                SearchAction::View,
            )
            .await
            .unwrap();
        assert_eq!(stranger, ProjectPermission::NotFound);
    });
}

fn account(accounts: &InMemoryAccountRepository, id: Id, username: &str) {
    accounts.insert_account_directly(&Account::restore(
        IdentityAccountId::new(id),
        Username::new(username).unwrap(),
        None,
        None,
        1,
        true,
        now(),
        now(),
    ));
}

/// Stores a sprint that was started, and closed if asked.
async fn sprint(
    sprints: &InMemorySprintRepository,
    project: Id,
    name: &str,
    closed: bool,
) -> SprintId {
    let actor = PlanningAccountId::new(new_id());
    let (planned, event) = Sprint::create(
        SprintId::new(new_id()),
        PlanningOrganizationId::new(new_id()),
        PlanningProjectId::new(project),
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
    let (mut sprint, _) = planned.start(new_id(), actor, now()).unwrap();
    if closed {
        sprint = sprint.close(new_id(), actor, now(), None).unwrap().0;
    }
    let id = sprint.id();
    sprints.create(sprint, event).await.unwrap();
    id
}

async fn stored_issue(
    issues: &InMemoryIssueRepository,
    project: &Project,
    issue_type: IssueType,
    title: &str,
    status: &Status,
    reporter: ProjectsAccountId,
    parent: Option<&Issue>,
) -> Issue {
    let draft = Issue::create(
        NewIssue {
            id: IssueId::new(new_id()),
            project_id: IssuesProjectId::new(project.id().as_id()),
            organization_id: IssuesOrganizationId::new(project.organization_id().as_id()),
            project_key: &ProjectKey::new("PC"),
            issue_type,
            title,
            description: Some("Con ñandú"),
            parent,
            status,
        },
        Creation {
            event_id: new_id(),
            actor: IssuesAccountId::new(reporter.as_id()),
            now: now(),
        },
    )
    .unwrap();
    let CreateOutcome::Created(created) = issues.create(draft, &[]).await.unwrap() else {
        panic!("the issue is created");
    };
    created.0
}

#[test]
fn the_issues_are_read_with_every_name_a_query_compares_with() {
    block_on(async {
        let team = team().await;
        let project_id = team.project.id().as_id();
        let accounts = InMemoryAccountRepository::default();
        let gone = ProjectsAccountId::new(new_id());
        for (id, name) in [
            (team.admin, "ana"),
            (team.member, "luis"),
            (team.reader, "sara"),
            (gone, "nora"),
        ] {
            account(&accounts, id.as_id(), name);
        }

        let workflows = InMemoryWorkflowRepository::new();
        let (workflow, event) = Workflow::from_template(
            WorkflowProjectId::new(project_id),
            WorkflowOrganizationId::new(team.project.organization_id().as_id()),
            WorkflowTemplate::Scrum,
            Language::Spanish,
            new_id,
            new_id(),
            WorkflowAccountId::new(team.admin.as_id()),
            now(),
        );
        workflows.save_new(&workflow, &[event]).await.unwrap();
        let first = workflow.initial_status();
        let status = Status {
            id: StatusId::new(first.id().as_id()),
            name: first.name().as_str().to_owned(),
        };

        let sprints = InMemorySprintRepository::new();
        sprint(&sprints, project_id, "Cerrado", true).await;
        let active = sprint(&sprints, project_id, "Actual", false).await;

        let versions = InMemoryVersionRepository::new();
        let (version, event) = Version::create(
            VersionId::new(new_id()),
            PlanningOrganizationId::new(team.project.organization_id().as_id()),
            PlanningProjectId::new(project_id),
            VersionAttributes {
                name: "1.0",
                description: None,
                release_date: None,
            },
            VersionChange {
                event_id: new_id(),
                actor: PlanningAccountId::new(team.admin.as_id()),
                now: now(),
            },
        )
        .unwrap();
        versions.create(version.clone(), event).await.unwrap();

        let issues = InMemoryIssueRepository::new();
        let epic = stored_issue(
            &issues,
            &team.project,
            IssueType::Epic,
            "Acceso",
            &status,
            team.admin,
            None,
        )
        .await;
        let story = stored_issue(
            &issues,
            &team.project,
            IssueType::Story,
            "Entrar",
            &status,
            gone,
            Some(&epic),
        )
        .await;
        let edited = story
            .edit(
                IssueEdit {
                    title: "Entrar",
                    description: Some("Con ñandú"),
                    assignee: Some(IssuesAccountId::new(team.member.as_id())),
                    priority: Some(Priority::High),
                    points: Some(5),
                    parent: Some(&epic),
                    labels: &["ux".to_owned()],
                    start_date: Some("2026-12-01"),
                    due_date: Some("2026-12-20"),
                    sprint: Some(IssuesSprintId::new(active.as_id())),
                    version: Some(IssuesVersionId::new(version.id().as_id())),
                    blockers: None,
                },
                now(),
            )
            .unwrap()
            .issue;
        assert!(matches!(
            issues.edit(edited, 1, &[], &[]).await.unwrap(),
            SavedEdit::Saved(_)
        ));

        let searchable = ProjectSearchableIssues {
            accounts,
            projects: team.projects.clone(),
            organizations: EveryoneWorks,
            workflows,
            sprints,
            versions,
            issues,
        }
        .read(SearchProjectId::new(project_id))
        .await
        .unwrap();

        let statuses: Vec<_> = searchable
            .statuses
            .iter()
            .map(|status| (status.name.as_str(), status.group))
            .collect();
        assert_eq!(statuses[0], (status.name.as_str(), StatusGroup::ToDo));
        assert_eq!(statuses.len(), workflow.statuses().len());
        // Created at the same instant: their order is that of `planning`.
        let mut found_sprints = searchable.sprints.clone();
        found_sprints.sort_by(|one, other| one.name.cmp(&other.name));
        assert_eq!(
            found_sprints,
            [
                SearchedSprint {
                    name: "Actual".to_owned(),
                    active: true
                },
                SearchedSprint {
                    name: "Cerrado".to_owned(),
                    active: false
                },
            ]
        );
        assert_eq!(searchable.versions, ["1.0"]);
        let mut people = searchable.people.clone();
        people.sort();
        assert_eq!(people, ["ana", "luis", "sara"]);
        let story = &searchable.issues[1];
        assert_eq!((story.key.as_str(), story.number), ("PC-2", 2));
        assert_eq!(story.status, status.name);
        assert_eq!(story.parent.as_deref(), Some("PC-1"));
        assert_eq!(
            story.assignee.as_ref().unwrap().name.as_deref(),
            Some("luis")
        );
        // Who left keeps their name.
        assert_eq!(story.reporter.name.as_deref(), Some("nora"));
        assert_eq!(story.version.as_deref(), Some("1.0"));
        assert_eq!(story.sprint.as_ref().unwrap().name, "Actual");
        let due = story.due.unwrap();
        assert_eq!(due.to_string(), "2026-12-20");
        // The query is evaluated over what was read.
        let found = Query::parse("sprint = sprintActivo() y creador = nora y padre = PC-1")
            .unwrap()
            .run(&searchable, due, AccountId::new(new_id()))
            .unwrap();
        assert_eq!(found, [story.id]);
    });
}
