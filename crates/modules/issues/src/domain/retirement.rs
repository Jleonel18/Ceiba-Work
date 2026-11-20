//! The mark this module keeps of a status that is being removed from the
//! workflow, or already was (D41).
//!
//! The workflow module asks this module to retire a status before removing
//! it. This module counts the issues of the status and, if there are none,
//! leaves this mark in the same atomic operation; creating an issue looks at
//! the mark in the transaction that stores the issue. The mark is never
//! deleted: a released or replaced reservation leaves a barrier, so a
//! creation that read the workflow before it is still refused.

use std::time::Duration;

use ceiba_kernel::{Id, Timestamp};

use super::references::{ProjectId, StatusId};

/// How long a reservation holds: the workflow module saves the removal well
/// within it (D41).
pub const RESERVATION_LEASE: Duration = Duration::from_secs(60);

/// Identifier of one reservation, so that releasing it never releases
/// another one that replaced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReservationId(Id);

impl ReservationId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// A reservation of the status, while the workflow module saves its removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reservation {
    pub id: ReservationId,
    /// Until when it holds.
    pub until: Timestamp,
}

/// Why a status was not reserved, besides having issues (which only the
/// repository can tell, in the same operation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationRefusal {
    /// Another reservation of the status still holds: another admin is
    /// removing it at the same time.
    Busy,
    /// The status was already removed from the workflow.
    Retired,
}

/// The mark of a status of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusRetirement {
    project_id: ProjectId,
    status_id: StatusId,
    reservation: Option<Reservation>,
    /// Reads of the workflow before this instant are no longer valid.
    stale_before: Option<Timestamp>,
    /// The status was removed (`StatusRemoved`): no issue goes into it.
    retired: bool,
}

impl StatusRetirement {
    /// The first reservation of a status that has no mark yet.
    pub fn reserved(
        project_id: ProjectId,
        status_id: StatusId,
        reservation: ReservationId,
        now: Timestamp,
    ) -> (Self, Reservation) {
        let reservation = Reservation {
            id: reservation,
            until: now.saturating_add(RESERVATION_LEASE),
        };
        let mark = Self {
            project_id,
            status_id,
            reservation: Some(reservation),
            stale_before: None,
            retired: false,
        };
        (mark, reservation)
    }

    /// The mark of a status removed without a mark before (removed before
    /// D41, or after its reservation expired).
    pub fn retired(project_id: ProjectId, status_id: StatusId) -> Self {
        Self {
            project_id,
            status_id,
            reservation: None,
            stale_before: None,
            retired: true,
        }
    }

    /// Rebuilds a stored mark, for the adapters.
    pub fn restore(
        project_id: ProjectId,
        status_id: StatusId,
        reservation: Option<Reservation>,
        stale_before: Option<Timestamp>,
        retired: bool,
    ) -> Self {
        Self {
            project_id,
            status_id,
            reservation,
            stale_before,
            retired,
        }
    }

    /// Reserves the status again. A reservation that still holds refuses it;
    /// an expired one is replaced, and its lease becomes part of the
    /// barrier, so the reads of its time stay refused.
    pub fn reserve(
        &mut self,
        reservation: ReservationId,
        now: Timestamp,
    ) -> Result<Reservation, ReservationRefusal> {
        if self.retired {
            return Err(ReservationRefusal::Retired);
        }
        if let Some(current) = self.reservation {
            if current.until > now {
                return Err(ReservationRefusal::Busy);
            }
            self.raise_barrier(current.until);
        }
        let reservation = Reservation {
            id: reservation,
            until: now.saturating_add(RESERVATION_LEASE),
        };
        self.reservation = Some(reservation);
        Ok(reservation)
    }

    /// Releases the reservation, only if it is this one and the status was
    /// not removed. The barrier rises to the release, or to the end of the
    /// lease if it had already passed: later reads create as usual, earlier
    /// ones stay refused.
    pub fn release(&mut self, reservation: ReservationId, now: Timestamp) {
        if self.retired {
            return;
        }
        let Some(current) = self.reservation else {
            return;
        };
        if current.id != reservation {
            return;
        }
        self.raise_barrier(now.min(current.until));
        self.reservation = None;
    }

    /// The status was removed from the workflow: the mark becomes
    /// permanent. Repeating it changes nothing.
    pub fn confirm(&mut self) {
        self.retired = true;
        self.reservation = None;
    }

    /// Whether an issue may not go into the status, for a creation that
    /// read the workflow at `read_at`: the status was removed, or the
    /// creation read the workflow before the barrier, which is the latest of
    /// the stored barrier and the end of the current reservation.
    pub fn refuses(&self, read_at: Timestamp) -> bool {
        if self.retired {
            return true;
        }
        let lease = self.reservation.map(|reservation| reservation.until);
        match self.stale_before.max(lease) {
            Some(barrier) => read_at < barrier,
            None => false,
        }
    }

    fn raise_barrier(&mut self, instant: Timestamp) {
        self.stale_before = Some(
            self.stale_before
                .map_or(instant, |stale| stale.max(instant)),
        );
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn status_id(&self) -> StatusId {
        self.status_id
    }

    pub fn reservation(&self) -> Option<Reservation> {
        self.reservation
    }

    pub fn stale_before(&self) -> Option<Timestamp> {
        self.stale_before
    }

    pub fn is_retired(&self) -> bool {
        self.retired
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn id(n: u8) -> ReservationId {
        let text = format!("0196d1c4-6f00-7000-8000-{n:012x}");
        ReservationId::new(text.parse().unwrap())
    }

    fn mark() -> StatusRetirement {
        let project = ProjectId::new(id(100).as_id());
        let status = StatusId::new(id(101).as_id());
        StatusRetirement::reserved(project, status, id(1), at("2026-11-20T10:00:00Z")).0
    }

    #[test]
    fn a_reservation_holds_for_its_lease() {
        let mark = mark();
        assert_eq!(
            mark.reservation().unwrap().until,
            at("2026-11-20T10:01:00Z")
        );
        assert!(mark.refuses(at("2026-11-20T10:00:59Z")));
        assert!(!mark.refuses(at("2026-11-20T10:01:00Z")));
    }

    #[test]
    fn a_second_reservation_waits_for_the_first_to_expire() {
        let mut mark = mark();
        assert_eq!(
            mark.reserve(id(2), at("2026-11-20T10:00:30Z")),
            Err(ReservationRefusal::Busy)
        );
        let second = mark.reserve(id(2), at("2026-11-20T10:02:00Z")).unwrap();
        assert_eq!(second.until, at("2026-11-20T10:03:00Z"));
        assert_eq!(mark.stale_before(), Some(at("2026-11-20T10:01:00Z")));
    }

    #[test]
    fn releasing_a_replacement_keeps_the_reads_of_the_first_refused() {
        let mut mark = mark();
        mark.reserve(id(2), at("2026-11-20T10:02:00Z")).unwrap();
        mark.release(id(2), at("2026-11-20T10:02:01Z"));
        assert!(mark.reservation().is_none());
        assert!(mark.refuses(at("2026-11-20T10:00:30Z")));
        assert!(!mark.refuses(at("2026-11-20T10:02:05Z")));
    }

    #[test]
    fn releasing_another_reservation_does_nothing() {
        let mut mark = mark();
        mark.reserve(id(2), at("2026-11-20T10:02:00Z")).unwrap();
        mark.release(id(1), at("2026-11-20T10:02:01Z"));
        assert_eq!(mark.reservation().unwrap().id, id(2));
    }

    #[test]
    fn a_late_release_raises_the_barrier_only_to_the_end_of_the_lease() {
        let mut mark = mark();
        mark.release(id(1), at("2026-11-20T10:05:00Z"));
        assert_eq!(mark.stale_before(), Some(at("2026-11-20T10:01:00Z")));
    }

    #[test]
    fn a_retired_status_refuses_everything_and_cannot_be_released() {
        let mut mark = mark();
        mark.confirm();
        mark.release(id(1), at("2026-11-20T10:00:10Z"));
        assert!(mark.is_retired());
        assert!(mark.refuses(at("2026-11-20T11:00:00Z")));
        assert_eq!(
            mark.reserve(id(2), at("2026-11-20T11:00:00Z")),
            Err(ReservationRefusal::Retired)
        );
    }
}
