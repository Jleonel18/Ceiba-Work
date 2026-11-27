use super::ports::{PlanningAction, ProjectAccess, ProjectPermission, StorageError};
use crate::domain::{AccountId, OrganizationId, ProjectId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refusal {
    NotAllowed,
    NotFound,
}

pub(super) async fn authorize<A: ProjectAccess + Sync>(
    access: &A,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
    action: PlanningAction,
) -> Result<Result<(), Refusal>, StorageError> {
    Ok(
        match access
            .permission(actor, organization, project, action)
            .await?
        {
            ProjectPermission::Allowed => Ok(()),
            ProjectPermission::NotAllowed => Err(Refusal::NotAllowed),
            ProjectPermission::NotFound => Err(Refusal::NotFound),
        },
    )
}
