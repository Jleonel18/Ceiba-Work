//! Bridges between modules: implements one module's query ports with
//! another's use cases, and reactions to events. No I/O of its own (D30).
//!
//! The modules never import each other (D25, D29); this crate and the
//! composition root are the only places that import both.
//!
//! - [`IdentityOrganizationAccess`] answers the questions of projects about
//!   an organization with identity's query use cases.
//! - [`OrganizationStandingReaction`] is the subscriber
//!   [`ORGANIZATION_STANDING`]: it translates the events of identity into
//!   use cases of projects.
//! - [`ProjectsWorkflowAccess`] answers the questions of workflow about a
//!   project with projects' `CheckProjectPermission` (D26, D37).
//! - [`ProjectTemplateReaction`] is the subscriber [`WORKFLOW_FROM_TEMPLATE`]:
//!   it prepares the workflow of every new project (D24, D37).
//! - [`ProjectsIssueAccess`] answers the questions of issues about a project
//!   with projects' `CheckProjectPermission`, and [`WorkflowInitialStatus`]
//!   the status a new issue starts in with workflow's `FindInitialStatus`
//!   (D26, D40); [`WorkflowStatuses`] what a status is before an issue
//!   moves to it, with workflow's `FindStatus` (D47).
//! - [`IssuesStatusRetirement`] answers whether workflow may remove a status
//!   with issues' `RetireStatus`, and [`StatusRemovalReaction`] is the
//!   subscriber [`STATUS_REMOVAL`]: it ends a removal of a status left
//!   halfway (D42).
//! - [`ProjectsPlanningAccess`] answers the questions of planning about a
//!   project with projects' `CheckProjectPermission` (D52), and
//!   [`PlanningSprints`] what a sprint is before an issue goes to it, with
//!   planning's `FindSprint` (D55).
//! - [`PlanningSprints`] also tells workflow whether a sprint is active, and
//!   [`WorkflowSprintBoard`] tells planning whether the board takes sprints
//!   (E5-3, D100).
//! - [`PlanningVersions`] and [`VersionReleasedReaction`], the subscriber
//!   [`VERSION_RELEASED`], do the same with the versions (E7-1, D84).
//! - [`SprintClosedReaction`] is the subscriber [`SPRINT_CLOSED`]: it moves
//!   the unfinished issues of a closed sprint, telling them by the done
//!   statuses that [`WorkflowDoneStatuses`] asks workflow (D56).
//! - [`ProjectsPluginAccess`] answers the question of plugins about who turns
//!   them on and off in a project (E11-3, D80).
//! - [`ProjectsInsightsAccess`] answers the question of insights about who
//!   sees a project (E10-2, D96).
//! - [`NotificationsCore`] is all that the notifications plugin asks of the
//!   modules, and [`IssueNotificationsReaction`] the subscriber
//!   [`ISSUE_NOTIFICATIONS`]: it tells the plugin what happens to the
//!   issues (D72).
//! - [`ProjectImportTarget`] is where a CSV import writes (E8-5): issues and
//!   statuses, through the use cases of issues and workflow.
//! - [`McpCore`] is all that the MCP plugin asks of the modules (D73),
//!   [`GitHubCore`] all that the GitHub plugin does (D74), and
//!   [`EmailCore`] all that the email plugin does, which includes what the
//!   notifications plugin has for it (D75). [`AiCore`] is all that the AI
//!   plugin asks (D76), and reads the projects as [`McpCore`] does.

mod ai;
mod email;
mod github;
mod import;
mod insights;
mod issues;
mod mcp;
mod notifications;
mod planning;
mod plugins;
mod rules;
mod search;
mod workflow;

pub use ai::AiCore;
pub use email::EmailCore;
pub use github::GitHubCore;
pub use import::ProjectImportTarget;
pub use insights::ProjectsInsightsAccess;
pub use issues::{
    IssuesStatusRetirement, PROJECT_WRITERS, ProjectWritersReaction, ProjectsIssueAccess,
    WorkflowInitialStatus, WorkflowStatuses,
};
pub use mcp::McpCore;
pub use notifications::{ISSUE_NOTIFICATIONS, IssueNotificationsReaction, NotificationsCore};
pub use planning::{
    PlanningSprints, PlanningVersions, ProjectsPlanningAccess, SPRINT_CLOSED, SprintClosedReaction,
    VERSION_RELEASED, VersionReleasedReaction, WorkflowDoneStatuses, WorkflowSprintBoard,
};
pub use plugins::ProjectsPluginAccess;
pub use rules::{OpenIssuesOfVersions, RulesOfProjects};
pub use search::{ProjectSearchableIssues, ProjectsSearchAccess};
pub use workflow::{
    ProjectTemplateReaction, ProjectsWorkflowAccess, STATUS_REMOVAL, StatusRemovalReaction,
    WORKFLOW_FROM_TEMPLATE,
};

use ceiba_identity::application::ports::{
    AccountRepository, OrganizationRepository, StorageError as IdentityStorageError,
};
use ceiba_identity::application::{
    CheckOrganizationPermission, FindMemberStanding, FindOrganizationOwner,
};
use ceiba_identity::domain::{
    AccountId as IdentityAccountId, IdentityEvent, OrganizationAction,
    OrganizationId as IdentityOrganizationId,
};
use ceiba_kernel::{Clock, EventHandler, HandlerError, IdGenerator, Subscription};
use ceiba_projects::application::ports::{
    EventPublisher, OrganizationAccess, ProjectRepository, StorageError,
};
use ceiba_projects::application::{
    CoverDeactivatedMember, CoverDeactivatedMemberError, RefreshOrganizationStanding,
    RemoveFromOrganizationProjects, RemoveFromOrganizationProjectsError,
};
use ceiba_projects::domain::{AccountId, OrganizationId, OrganizationStanding};

/// The reaction of projects to the events of identity that change who may
/// work in an organization (D25, D29). `OrganizationRoleChanged` and
/// `OwnershipTransferred` are not among them: a change of role does not
/// change who may work (D101, D102).
pub const ORGANIZATION_STANDING: Subscription = Subscription {
    name: "projects.organization-standing",
    kinds: &[
        "OrganizationFounded",
        "MemberJoinedOrganization",
        "MemberExpelled",
        "MemberLeft",
        "MemberReadmitted",
        "AccountDeactivated",
        "AccountReactivated",
    ],
};

/// Projects' [`OrganizationAccess`] over identity's use cases: the only
/// place where the two modules' identifiers are converted.
#[derive(Debug, Clone)]
pub struct IdentityOrganizationAccess<A, O> {
    accounts: A,
    organizations: O,
}

impl<A, O> IdentityOrganizationAccess<A, O> {
    pub fn new(accounts: A, organizations: O) -> Self {
        Self {
            accounts,
            organizations,
        }
    }
}

fn storage_error(error: IdentityStorageError) -> StorageError {
    StorageError {
        message: error.message,
    }
}

fn identity_account(account: AccountId) -> IdentityAccountId {
    IdentityAccountId::new(account.as_id())
}

fn identity_organization(organization: OrganizationId) -> IdentityOrganizationId {
    IdentityOrganizationId::new(organization.as_id())
}

impl<A, O> OrganizationAccess for IdentityOrganizationAccess<A, O>
where
    A: AccountRepository + Sync,
    O: OrganizationRepository + Sync,
{
    async fn may_create_projects(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        CheckOrganizationPermission::new(&self.accounts, &self.organizations)
            .execute(
                identity_account(actor),
                identity_organization(organization),
                OrganizationAction::CreateProjects,
            )
            .await
            .map_err(storage_error)
    }

    async fn may_administer_projects(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        CheckOrganizationPermission::new(&self.accounts, &self.organizations)
            .execute(
                identity_account(actor),
                identity_organization(organization),
                OrganizationAction::AdministerProjects,
            )
            .await
            .map_err(storage_error)
    }

    async fn standing(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<OrganizationStanding, StorageError> {
        let standing = FindMemberStanding::new(&self.accounts, &self.organizations)
            .execute(
                identity_account(account),
                identity_organization(organization),
            )
            .await
            .map_err(storage_error)?;
        Ok(match standing {
            Some(standing) => OrganizationStanding::new(
                organization,
                account,
                standing.may_use_projects,
                standing.revision,
                standing.admission_revision,
            ),
            None => OrganizationStanding::outsider(organization, account),
        })
    }

    async fn owner_of(
        &self,
        organization: OrganizationId,
    ) -> Result<Option<AccountId>, StorageError> {
        let owner = FindOrganizationOwner::new(&self.organizations)
            .execute(identity_organization(organization))
            .await
            .map_err(storage_error)?;
        Ok(owner.map(|owner| AccountId::new(owner.as_id())))
    }
}

/// The subscriber [`ORGANIZATION_STANDING`]: translates the events of
/// identity into use cases of projects. `OrganizationFounded` and
/// `MemberJoinedOrganization` refresh the copy of who may work in the
/// organization; `MemberExpelled`, `MemberReadmitted` and `MemberLeft` remove
/// the account from the projects where its membership no longer counts
/// (D25, D109).
#[derive(Debug)]
pub struct OrganizationStandingReaction<P, O, E, C, G> {
    projects: P,
    organizations: O,
    events: E,
    clock: C,
    ids: G,
}

impl<P, O, E, C, G> OrganizationStandingReaction<P, O, E, C, G> {
    pub fn new(projects: P, organizations: O, events: E, clock: C, ids: G) -> Self {
        Self {
            projects,
            organizations,
            events,
            clock,
            ids,
        }
    }
}

impl<P, O, E, C, G> EventHandler<IdentityEvent> for OrganizationStandingReaction<P, O, E, C, G>
where
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
    E: EventPublisher + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    fn subscription(&self) -> Subscription {
        ORGANIZATION_STANDING
    }

    async fn handle(&self, event: &IdentityEvent) -> Result<(), HandlerError> {
        match event {
            IdentityEvent::OrganizationFounded {
                organization_id,
                account_id,
                ..
            }
            | IdentityEvent::MemberJoinedOrganization {
                organization_id,
                account_id,
                ..
            } => RefreshOrganizationStanding::new(&self.projects, &self.organizations)
                .execute(
                    projects_account(*account_id),
                    projects_organization(*organization_id),
                )
                .await
                .map_err(|error| failure(event, &format!("storage failed: {}", error.message))),
            IdentityEvent::MemberExpelled {
                organization_id,
                account_id,
                expelled_by: actor,
                ..
            }
            | IdentityEvent::MemberReadmitted {
                organization_id,
                account_id,
                readmitted_by: actor,
                ..
            }
            // Who leaves is who removes itself from the projects.
            | IdentityEvent::MemberLeft {
                organization_id,
                account_id: account_id @ actor,
                ..
            } => RemoveFromOrganizationProjects::new(
                &self.projects,
                &self.organizations,
                &self.events,
                &self.clock,
                &self.ids,
            )
            .execute(
                projects_account(*account_id),
                projects_organization(*organization_id),
                projects_account(*actor),
            )
            .await
            .map_err(|error| {
                let reason = match error {
                    RemoveFromOrganizationProjectsError::Changed => {
                        "the members of a project kept changing".to_owned()
                    }
                    RemoveFromOrganizationProjectsError::NoOwner => {
                        "the organization has no owner".to_owned()
                    }
                    RemoveFromOrganizationProjectsError::Storage(error) => {
                        format!("storage failed: {}", error.message)
                    }
                };
                failure(event, &reason)
            }),
            IdentityEvent::AccountDeactivated {
                account_id,
                organization_ids,
                ..
            }
            | IdentityEvent::AccountReactivated {
                account_id,
                organization_ids,
                ..
            } => {
                let cover = CoverDeactivatedMember::new(
                    &self.projects,
                    &self.organizations,
                    &self.events,
                    &self.clock,
                    &self.ids,
                );
                // Every organization is tried, so one that fails does not
                // leave the others with an old answer; if any fails, the
                // event comes again.
                let mut failed = Ok(());
                for organization in organization_ids {
                    let covered = cover
                        .execute(
                            projects_account(*account_id),
                            projects_organization(*organization),
                        )
                        .await;
                    if let Err(error) = covered {
                        let reason = match error {
                            CoverDeactivatedMemberError::Changed => {
                                "the members of a project kept changing".to_owned()
                            }
                            CoverDeactivatedMemberError::NoOwner => {
                                "the organization has no owner".to_owned()
                            }
                            CoverDeactivatedMemberError::Storage(error) => {
                                format!("storage failed: {}", error.message)
                            }
                        };
                        failed = Err(failure(event, &reason));
                    }
                }
                failed
            }
            // Not an event this subscriber asked for.
            _ => Ok(()),
        }
    }
}

fn projects_account(account: IdentityAccountId) -> AccountId {
    AccountId::new(account.as_id())
}

fn projects_organization(organization: IdentityOrganizationId) -> OrganizationId {
    OrganizationId::new(organization.as_id())
}

fn failure(event: &IdentityEvent, reason: &str) -> HandlerError {
    HandlerError {
        message: format!("{} {}: {reason}", event.name(), event.id()),
    }
}
