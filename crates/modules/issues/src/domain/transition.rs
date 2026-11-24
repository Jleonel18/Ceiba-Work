//! Moving an issue from one status of its workflow to another (E4-3, D47).
//!
//! The transitions are free: any status of the workflow to any other. What
//! a move compares is the status it leaves, not the revision: it is stored
//! only if the issue is still in that status, so an edit of its fields made
//! meanwhile does not stop it, and a move made meanwhile does.

use ceiba_kernel::{Id, Timestamp};

use super::events::IssueEvent;
use super::issue::{Creation, Issue, IssueId};
use super::references::{AccountId, OrganizationId, ProjectId, Status, StatusId};

/// A move of an issue, planned from the issue as it was read: the status it
/// leaves, the one it goes to, who moves it and when. The repository applies
/// it to the issue as it is stored, with [`IssueTransition::applied_to`], in
/// the transaction that stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueTransition {
    issue_id: IssueId,
    project_id: ProjectId,
    organization_id: OrganizationId,
    from: Status,
    to: Status,
    event_id: Id,
    actor: AccountId,
    now: Timestamp,
}

impl Issue {
    /// Plans moving the issue from `from` to `to` (D47). `None` when `to` is
    /// the status it leaves: moving an issue to the status it is in changes
    /// nothing, so it raises no revision and emits no event.
    pub fn transition(
        &self,
        from: &Status,
        to: &Status,
        creation: Creation,
    ) -> Option<IssueTransition> {
        (from.id != to.id).then(|| IssueTransition {
            issue_id: self.id(),
            project_id: self.project_id(),
            organization_id: self.organization_id(),
            from: from.clone(),
            to: to.clone(),
            event_id: creation.event_id,
            actor: creation.actor,
            now: creation.now,
        })
    }
}

impl IssueTransition {
    pub fn issue_id(&self) -> IssueId {
        self.issue_id
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    /// The status the issue leaves: the move is stored only if the issue is
    /// still in it.
    pub fn from_status_id(&self) -> StatusId {
        self.from.id
    }

    /// The status the issue goes to, whose retirement decision the
    /// repository looks at when it stores the move (D42).
    pub fn to_status_id(&self) -> StatusId {
        self.to.id
    }

    pub fn occurred_at(&self) -> Timestamp {
        self.now
    }

    /// The `IssueTransitioned` event of the move, with the revision the
    /// issue reached.
    pub fn event(&self, revision: u64) -> IssueEvent {
        IssueEvent::IssueTransitioned {
            event_id: self.event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            issue_id: self.issue_id,
            revision,
            from_status_id: self.from.id,
            from_status_name: self.from.name.clone(),
            to_status_id: self.to.id,
            to_status_name: self.to.name.clone(),
            account_id: self.actor,
            occurred_at: self.now,
        }
    }

    /// The issue as it is stored, moved: in the new status, updated now and
    /// at its next revision, with every other field as it is stored (an edit
    /// made meanwhile is kept). `None` when the stored issue is another one
    /// or is no longer in the status the move leaves: someone moved it
    /// meanwhile, and nothing is stored.
    pub fn applied_to(&self, stored: &Issue) -> Option<(Issue, IssueEvent)> {
        if stored.id() != self.issue_id || stored.status_id() != self.from.id {
            return None;
        }
        let moved = stored.moved(self.to.id, self.now);
        let event = self.event(moved.revision());
        Some((moved, event))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::domain::{IssueNumber, IssueTitle, IssueType, Labels};

    fn id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }

    fn status(name: &str) -> Status {
        Status {
            id: StatusId::new(id()),
            name: name.to_owned(),
        }
    }

    fn issue_in(status: &Status, revision: u64) -> Issue {
        Issue::restore(
            IssueId::new(id()),
            ProjectId::new(id()),
            OrganizationId::new(id()),
            IssueNumber::FIRST,
            IssueType::Task,
            IssueTitle::new("Publicar la aplicación").unwrap(),
            None,
            status.id,
            None,
            None,
            None,
            None,
            Labels::default(),
            None,
            None,
            AccountId::new(id()),
            Timestamp::UNIX_EPOCH,
            Timestamp::UNIX_EPOCH,
            revision,
        )
    }

    /// The issue that was read, as it is stored after someone else changed
    /// it.
    fn stored_as(read: &Issue, status: StatusId, title: &str, revision: u64) -> Issue {
        Issue::restore(
            read.id(),
            read.project_id(),
            read.organization_id(),
            read.number(),
            read.issue_type(),
            IssueTitle::new(title).unwrap(),
            None,
            status,
            None,
            None,
            None,
            None,
            Labels::default(),
            None,
            None,
            read.reporter_id(),
            read.created_at(),
            read.updated_at(),
            revision,
        )
    }

    fn creation(now: Timestamp) -> Creation {
        Creation {
            event_id: id(),
            actor: AccountId::new(id()),
            now,
        }
    }

    #[test]
    fn a_move_changes_the_status_and_raises_the_revision_once() {
        let (to_do, doing) = (status("Por hacer"), status("En curso"));
        let issue = issue_in(&to_do, 1);
        let now = Timestamp::parse_rfc3339("2026-11-24T10:00:00Z").unwrap();
        let transition = issue.transition(&to_do, &doing, creation(now)).unwrap();
        let (moved, event) = transition.applied_to(&issue).unwrap();
        assert_eq!(moved.status_id(), doing.id);
        assert_eq!(moved.revision(), 2);
        assert_eq!(moved.updated_at(), now);
        let IssueEvent::IssueTransitioned {
            revision,
            from_status_name,
            to_status_name,
            ..
        } = event
        else {
            panic!("a move emits IssueTransitioned");
        };
        assert_eq!(revision, 2);
        assert_eq!(from_status_name, "Por hacer");
        assert_eq!(to_status_name, "En curso");
    }

    #[test]
    fn moving_to_the_same_status_is_nothing_to_do() {
        let to_do = status("Por hacer");
        let issue = issue_in(&to_do, 1);
        assert!(
            issue
                .transition(&to_do, &to_do, creation(Timestamp::UNIX_EPOCH))
                .is_none()
        );
    }

    #[test]
    fn a_move_keeps_an_edit_made_meanwhile_and_counts_from_the_stored_revision() {
        let (to_do, doing) = (status("Por hacer"), status("En curso"));
        let read = issue_in(&to_do, 1);
        let transition = read
            .transition(&to_do, &doing, creation(Timestamp::UNIX_EPOCH))
            .unwrap();
        // Edited after it was read: revision 2 and another title.
        let stored = stored_as(&read, to_do.id, "Publicar la versión", 2);
        let (moved, _) = transition.applied_to(&stored).unwrap();
        assert_eq!(moved.title().as_str(), "Publicar la versión");
        assert_eq!(moved.revision(), 3);
    }

    #[test]
    fn a_move_from_a_status_the_issue_left_is_not_applied() {
        let (to_do, doing, done) = (status("Por hacer"), status("En curso"), status("Hecho"));
        let read = issue_in(&to_do, 1);
        let transition = read
            .transition(&to_do, &done, creation(Timestamp::UNIX_EPOCH))
            .unwrap();
        let moved_meanwhile = stored_as(&read, doing.id, "Publicar la aplicación", 2);
        assert!(transition.applied_to(&moved_meanwhile).is_none());
    }
}

#[cfg(test)]
mod last_update {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::domain::{IssueNumber, IssueTitle, IssueType, Labels};

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn issue(status: StatusId, updated_at: Timestamp, revision: u64) -> Issue {
        Issue::restore(
            IssueId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            ProjectId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            OrganizationId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            IssueNumber::FIRST,
            IssueType::Task,
            IssueTitle::new("Publicar la aplicación").unwrap(),
            None,
            status,
            None,
            None,
            None,
            None,
            Labels::default(),
            None,
            None,
            AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            Timestamp::UNIX_EPOCH,
            updated_at,
            revision,
        )
    }

    /// A move planned at 10:00 and stored after an edit saved at 10:01
    /// keeps 10:01 as the last update: it never goes back in time.
    #[test]
    fn a_move_after_a_later_edit_keeps_the_later_update() {
        let to_do = Status {
            id: StatusId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            name: "Por hacer".to_owned(),
        };
        let doing = Status {
            id: StatusId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            name: "En curso".to_owned(),
        };
        let read = issue(to_do.id, Timestamp::UNIX_EPOCH, 1);
        let transition = read
            .transition(
                &to_do,
                &doing,
                Creation {
                    event_id: Id::new_v7(Timestamp::UNIX_EPOCH),
                    actor: AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
                    now: at("2026-11-24T10:00:00Z"),
                },
            )
            .unwrap();
        let edited = Issue::restore(
            read.id(),
            read.project_id(),
            read.organization_id(),
            read.number(),
            read.issue_type(),
            IssueTitle::new("Publicar la versión").unwrap(),
            None,
            to_do.id,
            None,
            None,
            None,
            None,
            Labels::default(),
            None,
            None,
            read.reporter_id(),
            read.created_at(),
            at("2026-11-24T10:01:00Z"),
            2,
        );
        let (moved, _) = transition.applied_to(&edited).unwrap();
        assert_eq!(moved.updated_at(), at("2026-11-24T10:01:00Z"));
        assert_eq!(moved.revision(), 3);
    }
}
