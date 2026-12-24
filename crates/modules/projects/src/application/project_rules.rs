//! The rules of a project (E2-6, D86): an admin changes them, and the
//! modules that enforce them ask for them.

use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{Refusal, authorize};
use super::open_project::OpenedProject;
use super::ports::{
    EventPublisher, OrganizationAccess, ProjectRepository, SaveDetailsOutcome, StorageError,
};
use crate::domain::{AccountId, OrganizationId, ProjectAction, ProjectId, ProjectRules};

/// The rules as the admin wants them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeProjectRulesCommand {
    pub rules: ProjectRules,
    /// The revision the admin read: a project that changed since then is
    /// not overwritten.
    pub revision: u32,
}

/// Why the rules were not changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeProjectRulesError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it.
    NotFound,
    /// The project changed since the admin read it; nothing was saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for ChangeProjectRulesError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for ChangeProjectRulesError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
    }
}

/// Use case: an admin of the project decides its rules. Nothing already
/// done is undone: they hold from the next operation on.
pub struct ChangeProjectRules<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> ChangeProjectRules<'a, P, O, E, C, G>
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

    /// `actor` changes the rules of `project` of `organization`, and gets
    /// it as it is now. Sending the ones it has changes nothing and is no
    /// error.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        command: ChangeProjectRulesCommand,
    ) -> Result<OpenedProject, ChangeProjectRulesError> {
        let (mut project, authority) = authorize(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
            ProjectAction::AdministerProject,
        )
        .await??;
        if project.revision() != command.revision {
            return Err(ChangeProjectRulesError::Changed);
        }
        let role = authority.role();
        let Some(event) = project.change_rules(
            command.rules,
            actor,
            || self.ids.generate(),
            self.clock.now(),
        ) else {
            return Ok(OpenedProject { project, role });
        };
        match self
            .projects
            .save_details(&project, std::slice::from_ref(&event), &authority)
            .await?
        {
            SaveDetailsOutcome::Saved => {
                // Best effort: the event is already stored.
                let _ = self.events.publish(event).await;
                Ok(OpenedProject { project, role })
            }
            // The key is the one it had: only a project that changed
            // meanwhile could find it taken.
            SaveDetailsOutcome::Stale | SaveDetailsOutcome::KeyTaken => {
                Err(ChangeProjectRulesError::Changed)
            }
            // Expelled, or readmitted, while the change was in flight.
            SaveDetailsOutcome::AuthorityLost => Err(ChangeProjectRulesError::NotAllowed),
        }
    }
}

/// Query use case for the modules that enforce the rules. It has no actor:
/// they authorize theirs first.
pub struct FindProjectRules<'a, P> {
    projects: &'a P,
}

impl<'a, P: ProjectRepository> FindProjectRules<'a, P> {
    pub fn new(projects: &'a P) -> Self {
        Self { projects }
    }

    /// `None` when the project was deleted.
    pub async fn execute(&self, project: ProjectId) -> Result<Option<ProjectRules>, StorageError> {
        let found = self.projects.find_by_id(project).await?;
        Ok(found.map(|project| project.rules()))
    }
}
