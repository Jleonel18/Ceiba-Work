//! What plugins asks of identity (E11-4, D71) and of projects (E11-3, D80),
//! and what the plugins ask of it.

use ceiba_identity::application::CheckOrganizationPermission;
use ceiba_identity::application::ports::{AccountRepository, OrganizationRepository};
use ceiba_identity::domain::{
    AccountId as IdentityAccountId, OrganizationAction, OrganizationId as IdentityOrganizationId,
};
use ceiba_kernel::Id;
use ceiba_plugins::application::IsPluginOn;
use ceiba_plugins::application::ports::{
    PluginAccess, PluginChoiceRepository, ProjectPermission, ProjectPluginAccess, StorageError,
};
use ceiba_plugins::domain::{AccountId, OrganizationId, Plugin, ProjectId};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectId as ProjectsProjectId,
};

use crate::IdentityOrganizationAccess;

impl<A, O> PluginAccess for IdentityOrganizationAccess<A, O>
where
    A: AccountRepository + Sync,
    O: OrganizationRepository + Sync,
{
    async fn may_manage_plugins(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        CheckOrganizationPermission::new(&self.accounts, &self.organizations)
            .execute(
                IdentityAccountId::new(actor.as_id()),
                IdentityOrganizationId::new(organization.as_id()),
                OrganizationAction::ManagePlugins,
            )
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })
    }
}

/// The plugins module's [`ProjectPluginAccess`] over projects'
/// `CheckProjectPermission`.
#[derive(Debug, Clone)]
pub struct ProjectsPluginAccess<P, O> {
    projects: P,
    organizations: O,
}

impl<P, O> ProjectsPluginAccess<P, O> {
    pub fn new(projects: P, organizations: O) -> Self {
        Self {
            projects,
            organizations,
        }
    }
}

impl<P, O> ProjectPluginAccess for ProjectsPluginAccess<P, O>
where
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
{
    async fn may_turn_plugins(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<ProjectPermission, StorageError> {
        let answer = CheckProjectPermission::new(&self.projects, &self.organizations)
            .execute(
                ProjectsAccountId::new(actor.as_id()),
                ProjectsOrganizationId::new(organization.as_id()),
                ProjectsProjectId::new(project.as_id()),
                ProjectAction::ManageIntegrations,
            )
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })?;
        Ok(match answer {
            ProjectsAnswer::Allowed { .. } => ProjectPermission::Allowed,
            ProjectsAnswer::NotAllowed => ProjectPermission::NotAllowed,
            ProjectsAnswer::NotFound => ProjectPermission::NotFound,
        })
    }
}

/// Whether a project uses a plugin (E11-3), for the plugins, which have
/// identifiers of their own.
pub(crate) async fn is_on<L: PluginChoiceRepository>(
    choices: &L,
    plugin: Plugin,
    organization: Id,
    project: Id,
) -> Result<bool, String> {
    IsPluginOn::new(choices)
        .execute(
            OrganizationId::new(organization),
            ProjectId::new(project),
            plugin,
        )
        .await
        .map_err(|error| error.message)
}
