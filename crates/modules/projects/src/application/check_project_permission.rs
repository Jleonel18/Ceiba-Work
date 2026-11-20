use super::authorization::{Refusal, authorize};
use super::ports::{OrganizationAccess, ProjectRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, ProjectAction, ProjectId, ProjectKey, Role};

/// What [`CheckProjectPermission`] answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectPermission {
    /// The account may do the action; this is its role in the project and
    /// the current key of the project, which the issues module shows in the
    /// keys of its issues (D40).
    Allowed { role: Role, key: ProjectKey },
    /// The account may not work in the organization, or its role in the
    /// project does not allow the action.
    NotAllowed,
    /// No project of the organization has that identifier, or the account
    /// is not a member of it (or its membership no longer counts): the
    /// same answer, so nobody learns which projects exist (E2-2).
    NotFound,
}

/// Query use case for the other modules (D26): whether an account may do
/// an action in a project. A module never imports the domain of another,
/// so the modules that work inside a project (issues, workflow, planning)
/// and the HTTP adapter ask this through a port of their own, which the
/// composition root implements with this use case; just as this module
/// asks the identity module through `OrganizationAccess`, implemented with
/// identity's `CheckOrganizationPermission`.
///
/// The answer is the same authorization every use case of this module
/// does on a project: the account may work in the organization, as the
/// identity module says now; it has a membership of the project that
/// counts (D25); and its role there allows the action (`Role::allows`). It
/// only reads: it does not refresh this module's copy of the organization.
///
/// Its limit: the answer is true when it is asked. A module that then
/// saves a change does not check it again in its own transaction, so an
/// expulsion or a role change in between is not seen by that save. That
/// is the open item «Autorización en la misma transacción» of
/// `docs/decisiones.md`, to be decided before the API is exposed.
pub struct CheckProjectPermission<'a, P, O> {
    projects: &'a P,
    organizations: &'a O,
}

impl<'a, P, O> CheckProjectPermission<'a, P, O>
where
    P: ProjectRepository,
    O: OrganizationAccess,
{
    pub fn new(projects: &'a P, organizations: &'a O) -> Self {
        Self {
            projects,
            organizations,
        }
    }

    /// Whether `actor` may do `action` in `project` of `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: ProjectAction,
    ) -> Result<ProjectPermission, StorageError> {
        let authorized = authorize(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
            action,
        )
        .await?;
        Ok(match authorized {
            Ok((project, membership)) => ProjectPermission::Allowed {
                role: membership.role(),
                key: project.key().clone(),
            },
            Err(Refusal::NotAllowed) => ProjectPermission::NotAllowed,
            Err(Refusal::NotFound) => ProjectPermission::NotFound,
        })
    }
}
