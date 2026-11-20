//! Retiring a status of the workflow (D41). The workflow module asks for it
//! before removing a status, through its own port, which the composition
//! root implements with these use cases. None of them authorizes: whoever
//! calls them already checked that the actor may configure the workflow,
//! as with `FindInitialStatus`.

use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::ports::{IssueRepository, ReserveOutcome, StorageError};
use crate::domain::{ProjectId, ReservationId, ReservationRefusal, StatusId};

/// The status is reserved until `until`: the workflow module must save its
/// removal before then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReservedRetirement {
    pub reservation: ReservationId,
    pub until: Timestamp,
}

/// Why the status was not reserved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReserveStatusRetirementError {
    /// Some issue of the project is in the status: move it first (E4-3).
    HasIssues,
    /// Another removal of the status is under way, or it already happened:
    /// the workflow changed meanwhile.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for ReserveStatusRetirementError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: retire a status of a project if it has no issues, counting
/// them and marking it in one atomic operation (D41).
pub struct ReserveStatusRetirement<'a, R, C, G> {
    issues: &'a R,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, C, G> ReserveStatusRetirement<'a, R, C, G>
where
    R: IssueRepository,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(issues: &'a R, clock: &'a C, ids: &'a G) -> Self {
        Self { issues, clock, ids }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<ReservedRetirement, ReserveStatusRetirementError> {
        let reservation = ReservationId::new(self.ids.generate());
        let outcome = self
            .issues
            .reserve_retirement(project, status, reservation, self.clock.now())
            .await?;
        match outcome {
            ReserveOutcome::Reserved(reserved) => Ok(ReservedRetirement {
                reservation: reserved.id,
                until: reserved.until,
            }),
            ReserveOutcome::HasIssues => Err(ReserveStatusRetirementError::HasIssues),
            ReserveOutcome::Refused(ReservationRefusal::Busy | ReservationRefusal::Retired) => {
                Err(ReserveStatusRetirementError::Changed)
            }
        }
    }
}

/// Use case: the workflow module did not save the removal (another change
/// won, or the lease was too short to start): release its reservation.
/// Only that reservation, and never a status already removed.
pub struct ReleaseStatusRetirement<'a, R, C> {
    issues: &'a R,
    clock: &'a C,
}

impl<'a, R, C> ReleaseStatusRetirement<'a, R, C>
where
    R: IssueRepository,
    C: Clock,
{
    pub fn new(issues: &'a R, clock: &'a C) -> Self {
        Self { issues, clock }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        status: StatusId,
        reservation: ReservationId,
    ) -> Result<(), StorageError> {
        self.issues
            .release_retirement(project, status, reservation, self.clock.now())
            .await
    }
}

/// Use case: reaction to `StatusRemoved`. The mark of the status becomes
/// permanent; repeating it changes nothing (D29).
pub struct ConfirmStatusRetirement<'a, R> {
    issues: &'a R,
}

impl<'a, R> ConfirmStatusRetirement<'a, R>
where
    R: IssueRepository,
{
    pub fn new(issues: &'a R) -> Self {
        Self { issues }
    }

    pub async fn execute(&self, project: ProjectId, status: StatusId) -> Result<(), StorageError> {
        self.issues.confirm_retirement(project, status).await
    }
}
