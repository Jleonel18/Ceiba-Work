use super::ports::{
    ProjectAccess, ProjectPermission, StorageError, WorkflowAction, WorkflowRepository,
};
use crate::domain::{AccountId, OrganizationId, ProjectId, Workflow};

/// Why an actor may not act on a workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub(super) enum Refusal {
    NotAllowed,
    NotFound,
    NotPrepared,
}

/// The one path of authorization of this module (D26): asks the projects
/// module whether `actor` may do `action` in `project`, and then reads the
/// workflow. A workflow of another organization is not found, whatever the
/// answer.
pub(super) async fn authorize<W, A>(
    workflows: &W,
    access: &A,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
    action: WorkflowAction,
) -> Result<Result<Workflow, Refusal>, StorageError>
where
    W: WorkflowRepository,
    A: ProjectAccess,
{
    match access
        .permission(actor, organization, project, action)
        .await?
    {
        ProjectPermission::Allowed => {}
        ProjectPermission::NotAllowed => return Ok(Err(Refusal::NotAllowed)),
        ProjectPermission::NotFound => return Ok(Err(Refusal::NotFound)),
    }
    Ok(match workflows.find(project).await? {
        Some(workflow) if workflow.organization_id() == organization => Ok(workflow),
        Some(_) => Err(Refusal::NotFound),
        None => Err(Refusal::NotPrepared),
    })
}
