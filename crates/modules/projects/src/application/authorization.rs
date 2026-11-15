//! The single authorization path of the use cases that act on a project
//! (D24, D25, D26).

use super::ports::{OrganizationAccess, ProjectRepository, StorageError};
use crate::domain::{
    AccountId, Membership, OrganizationId, OrganizationStanding, Project, ProjectAction, ProjectId,
};

/// Why an actor may not do an action on a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refusal {
    /// The actor may not work in the organization, or its role in the
    /// project does not allow the action.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it (or its membership no longer counts): the same
    /// answer, so nobody learns which projects exist.
    NotFound,
}

/// The project `actor` may do `action` on, with the membership it is
/// authorized with, if it may. In this order: it may work in the
/// organization, as the identity module says now (otherwise
/// [`Refusal::NotAllowed`]); the project exists and belongs to the
/// organization, and the actor's membership of it counts under that same
/// answer ([`Membership::is_valid_under`]; otherwise [`Refusal::NotFound`]);
/// and its role allows the action ([`crate::domain::Role::allows`];
/// otherwise [`Refusal::NotAllowed`]).
///
/// Every use case that acts on a project it is given by identifier
/// authorizes through here. It only reads: it does not refresh this
/// module's copy of the organization.
pub(super) async fn authorize<P, O>(
    projects: &P,
    organizations: &O,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
    action: ProjectAction,
) -> Result<Result<(Project, Membership), Refusal>, StorageError>
where
    P: ProjectRepository,
    O: OrganizationAccess,
{
    let standing = organizations.standing(actor, organization).await?;
    if !standing.may_work() {
        return Ok(Err(Refusal::NotAllowed));
    }
    let Some(found) = projects.find_by_id(project).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    if found.organization_id() != organization {
        return Ok(Err(Refusal::NotFound));
    }
    // A membership granted before the actor's current admission no longer
    // counts, even before it is removed (D25).
    let Some(membership) = projects
        .find_membership(project, actor)
        .await?
        .filter(|membership| membership.is_valid_under(&standing))
    else {
        return Ok(Err(Refusal::NotFound));
    };
    if !membership.role().allows(action) {
        return Ok(Err(Refusal::NotAllowed));
    }
    Ok(Ok((found, membership)))
}

/// Whether `membership` lets its account see its project, given the
/// account's `standing` in the organization: it counts under it, and its
/// role allows [`ProjectAction::ViewProject`]. For the use cases that find
/// projects by key or list them, which treat any other membership as none.
pub(super) fn may_view(membership: &Membership, standing: &OrganizationStanding) -> bool {
    membership.is_valid_under(standing) && membership.role().allows(ProjectAction::ViewProject)
}
