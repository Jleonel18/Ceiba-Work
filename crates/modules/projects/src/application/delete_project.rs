//! An admin deletes a project (E2-3).

use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{Refusal, authorize};
use super::ports::{
    DeleteProjectOutcome, EventPublisher, OrganizationAccess, ProjectRepository, StorageError,
};
use crate::domain::{AccountId, OrganizationId, ProjectAction, ProjectId};

/// Why the project was not deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteProjectError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it: the same answer, so nobody learns which projects
    /// exist.
    NotFound,
    /// The project changed in the meantime; nothing was deleted.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for DeleteProjectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for DeleteProjectError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
    }
}

/// Use case: an admin of the project deletes it, for everyone. The other
/// modules ask this one about every action on a project
/// (`CheckProjectPermission`), so from then on its issues, its sprints and
/// its workflow are not found either, without touching their data.
pub struct DeleteProject<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> DeleteProject<'a, P, O, E, C, G>
where
    P: ProjectRepository,
    O: OrganizationAccess,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        projects: &'a P,
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            projects,
            organizations,
            events,
            clock,
            ids,
        }
    }

    /// `actor` deletes `project` of `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<(), DeleteProjectError> {
        let (project, authority) = authorize(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
            ProjectAction::AdministerProject,
        )
        .await??;
        let event = project
            .clone()
            .delete(actor, self.ids.generate(), self.clock.now());
        match self.projects.delete(&project, &event, &authority).await? {
            DeleteProjectOutcome::Deleted => {
                // Best effort: the event is already stored.
                let _ = self.events.publish(event).await;
                Ok(())
            }
            DeleteProjectOutcome::Stale => Err(DeleteProjectError::Changed),
            // Expelled, or readmitted, while the change was in flight.
            DeleteProjectOutcome::AuthorityLost => Err(DeleteProjectError::NotAllowed),
        }
    }
}
