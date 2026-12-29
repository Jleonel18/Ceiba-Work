//! Moving and ordering an issue (E4-3, E5-4, D47, D54).
//!
//! The transitions are free: any status of the workflow to any other. What
//! a move compares is the status it leaves, not the revision: it is stored
//! only if the issue is still in that status, so an edit of its fields made
//! meanwhile does not stop it, and a move made meanwhile does.

use ceiba_kernel::{Id, Timestamp};

use super::events::IssueEvent;
use super::issue::{Creation, Issue, IssueId, IssueType};
use super::rank::{Rank, RankViolation};
use super::references::{AccountId, OrganizationId, ProjectId, SprintId, Status, StatusId};

/// How an issue is placed relative to a neighbour; `Keep` preserves its rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Keep,
    After(IssueId),
    Before(IssueId),
}

/// An epic or a subtask is not ordered in the backlog view (D57): an epic
/// has no sprint, and a subtask is where its parent is (D55).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotInPlan;

/// Where the neighbour of a placement has to be (D54, D57).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeighbourScope {
    /// On the board: in the status the mover sees it in, the one the issue
    /// goes to unless said otherwise (D54, D98).
    Column,
    /// In the backlog view: in the same sprint as the issue, or, like it,
    /// in none (E6-4, D57), unless the mover says in which one they see it
    /// (D100). Its status does not matter.
    Plan,
}

/// What the repository reads of a requested neighbour, for
/// [`IssueTransition::admits_neighbour`] (D54, D57).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeighbourFacts {
    pub id: IssueId,
    pub issue_type: IssueType,
    pub status: StatusId,
    pub sprint: Option<SprintId>,
}

/// A move or reordering of an issue, planned from the issue as it was read:
/// the status it leaves, the one it goes to, its placement, who moves it and
/// when. The repository applies it to the issue as stored, with
/// [`IssueTransition::applied_to`], in the transaction that stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueTransition {
    issue_id: IssueId,
    project_id: ProjectId,
    organization_id: OrganizationId,
    from: Status,
    to: Status,
    placement: Placement,
    scope: NeighbourScope,
    /// Where the neighbour has to be on the board.
    neighbour_status: StatusId,
    /// Where the neighbour has to be in the backlog view, when the mover
    /// says it (D100): `None` is where the issue is.
    neighbour_sprint: Option<Option<SprintId>>,
    event_id: Id,
    /// The two event rows have a primary key on `event_id`; an order change
    /// alongside a status change therefore needs its own identifier.
    rank_event_id: Id,
    actor: AccountId,
    now: Timestamp,
}

impl Issue {
    /// Plans a status change or placement change (D47, D54). `None` only when
    /// `from` and `to` are the same status and placement is [`Placement::Keep`].
    ///
    /// `rank_event_id` identifies the `IssueRanked` event, and
    /// `creation.event_id` the `IssueTransitioned` one: a move that changes
    /// both stores two events, each with its own identifier.
    pub fn transition(
        &self,
        from: &Status,
        to: &Status,
        placement: Placement,
        creation: Creation,
        rank_event_id: Id,
    ) -> Option<IssueTransition> {
        (from.id != to.id || placement != Placement::Keep).then(|| IssueTransition {
            issue_id: self.id(),
            project_id: self.project_id(),
            organization_id: self.organization_id(),
            from: from.clone(),
            to: to.clone(),
            placement,
            scope: NeighbourScope::Column,
            neighbour_status: to.id,
            neighbour_sprint: None,
            event_id: creation.event_id,
            rank_event_id,
            actor: creation.actor,
            now: creation.now,
        })
    }

    /// Plans a reordering in the backlog view (E6-4, D57): the issue keeps
    /// `status`, the one it is in, and goes next to an issue of its own
    /// sprint, or of the backlog if it has none. `Ok(None)` when
    /// `placement` is [`Placement::Keep`], which places nothing; an epic or
    /// a subtask is not in the backlog view, [`NotInPlan`].
    pub fn reorder_in_plan(
        &self,
        status: &Status,
        placement: Placement,
        creation: Creation,
        rank_event_id: Id,
    ) -> Result<Option<IssueTransition>, NotInPlan> {
        if !self.issue_type().is_planned() {
            return Err(NotInPlan);
        }
        Ok((placement != Placement::Keep).then(|| IssueTransition {
            issue_id: self.id(),
            project_id: self.project_id(),
            organization_id: self.organization_id(),
            from: status.clone(),
            to: status.clone(),
            placement,
            scope: NeighbourScope::Plan,
            neighbour_status: status.id,
            neighbour_sprint: None,
            event_id: creation.event_id,
            rank_event_id,
            actor: creation.actor,
            now: creation.now,
        }))
    }
}

impl IssueTransition {
    pub fn issue_id(&self) -> IssueId {
        self.issue_id
    }

    pub fn changes_status(&self) -> bool {
        self.from.id != self.to.id
    }

    pub fn placement(&self) -> &Placement {
        &self.placement
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn scope(&self) -> NeighbourScope {
        self.scope
    }

    /// The same move, next to a neighbour that whoever moves sees in
    /// `status` (D98). The backlog view does not look at it.
    pub fn with_neighbour_in(mut self, status: StatusId) -> Self {
        self.neighbour_status = status;
        self
    }

    /// The same reordering, next to a neighbour that whoever moves sees in
    /// `sprint`, or in none (E5-3, D100): in the continuous board the
    /// backlog is one list. The board does not look at it.
    pub fn with_neighbour_in_sprint(mut self, sprint: Option<SprintId>) -> Self {
        self.neighbour_sprint = Some(sprint);
        self
    }

    /// Whether an issue of the project that is seen may be the neighbour of
    /// this placement, given the issue as stored (D54, D57): never the issue
    /// itself; on the board, one in the status it is seen in; in the backlog
    /// view, a story, task or bug (the rows of that view) in the sprint it
    /// is seen in, or else in the one of the stored issue (in none like it),
    /// whatever its status.
    pub fn admits_neighbour(&self, stored: &Issue, neighbour: &NeighbourFacts) -> bool {
        neighbour.id != self.issue_id
            && match self.scope {
                NeighbourScope::Column => neighbour.status == self.neighbour_status,
                NeighbourScope::Plan => {
                    neighbour.issue_type.is_planned()
                        && neighbour.sprint == self.neighbour_sprint.unwrap_or(stored.sprint_id())
                }
            }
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

    /// The issue as stored, with the requested status and optional rank.
    /// Status changes raise the revision and update its timestamp; a rank-only
    /// change does neither. `None` when the stored issue is another one or no
    /// longer in the status the transition leaves.
    pub fn applied_to(
        &self,
        stored: &Issue,
        rank: Option<Rank>,
    ) -> Option<(Issue, Vec<IssueEvent>)> {
        if stored.id() != self.issue_id || stored.status_id() != self.from.id {
            return None;
        }
        let mut applied = stored.clone();
        let mut events = Vec::new();
        if self.changes_status() {
            applied = applied.moved(self.to.id, self.now);
            events.push(self.event(applied.revision()));
        }
        if let Some(rank) = rank.filter(|rank| rank != stored.rank()) {
            applied = applied.ranked(rank.clone());
            events.push(IssueEvent::IssueRanked {
                event_id: self.rank_event_id,
                organization_id: self.organization_id,
                project_id: self.project_id,
                issue_id: self.issue_id,
                rank,
                account_id: self.actor,
                occurred_at: self.now,
            });
        }
        Some((applied, events))
    }
}

/// Calculates the rank to insert adjacent to `neighbour` in the requested
/// direction. `Keep` does not describe an insertion and is refused.
pub fn rank_for(
    placement: &Placement,
    neighbour: &Rank,
    adjacent: Option<&Rank>,
) -> Result<Rank, RankViolation> {
    match placement {
        Placement::Keep => Err(RankViolation::NotOrdered),
        Placement::After(_) => Rank::between(Some(neighbour), adjacent),
        Placement::Before(_) => Rank::between(adjacent, Some(neighbour)),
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
            None,
            AccountId::new(id()),
            Timestamp::UNIX_EPOCH,
            Timestamp::UNIX_EPOCH,
            revision,
            Rank::between(None, None).unwrap(),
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
            None,
            read.reporter_id(),
            read.created_at(),
            read.updated_at(),
            revision,
            read.rank().clone(),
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
        let transition = issue
            .transition(&to_do, &doing, Placement::Keep, creation(now), id())
            .unwrap();
        let (moved, events) = transition.applied_to(&issue, None).unwrap();
        assert_eq!(moved.status_id(), doing.id);
        assert_eq!(moved.revision(), 2);
        assert_eq!(moved.updated_at(), now);
        assert_eq!(events.len(), 1);
        let IssueEvent::IssueTransitioned {
            revision,
            from_status_name,
            to_status_name,
            ..
        } = &events[0]
        else {
            panic!("a move emits IssueTransitioned");
        };
        assert_eq!(*revision, 2);
        assert_eq!(from_status_name, "Por hacer");
        assert_eq!(to_status_name, "En curso");
    }

    #[test]
    fn moving_to_the_same_status_is_nothing_to_do() {
        let to_do = status("Por hacer");
        let issue = issue_in(&to_do, 1);
        assert!(
            issue
                .transition(
                    &to_do,
                    &to_do,
                    Placement::Keep,
                    creation(Timestamp::UNIX_EPOCH),
                    id(),
                )
                .is_none()
        );
    }

    #[test]
    fn a_move_keeps_an_edit_made_meanwhile_and_counts_from_the_stored_revision() {
        let (to_do, doing) = (status("Por hacer"), status("En curso"));
        let read = issue_in(&to_do, 1);
        let transition = read
            .transition(
                &to_do,
                &doing,
                Placement::Keep,
                creation(Timestamp::UNIX_EPOCH),
                id(),
            )
            .unwrap();
        // Edited after it was read: revision 2 and another title.
        let stored = stored_as(&read, to_do.id, "Publicar la versión", 2);
        let (moved, _) = transition.applied_to(&stored, None).unwrap();
        assert_eq!(moved.title().as_str(), "Publicar la versión");
        assert_eq!(moved.revision(), 3);
    }

    #[test]
    fn a_move_from_a_status_the_issue_left_is_not_applied() {
        let (to_do, doing, done) = (status("Por hacer"), status("En curso"), status("Hecho"));
        let read = issue_in(&to_do, 1);
        let transition = read
            .transition(
                &to_do,
                &done,
                Placement::Keep,
                creation(Timestamp::UNIX_EPOCH),
                id(),
            )
            .unwrap();
        let moved_meanwhile = stored_as(&read, doing.id, "Publicar la aplicación", 2);
        assert!(transition.applied_to(&moved_meanwhile, None).is_none());
    }

    #[test]
    fn ranking_alone_does_not_raise_revision_or_update_time() {
        let to_do = status("Por hacer");
        let issue = issue_in(&to_do, 3);
        let rank_event_id = Id::new_v7(Timestamp::from_unix_millis(1).unwrap());
        let transition = issue
            .transition(
                &to_do,
                &to_do,
                Placement::After(IssueId::new(id())),
                creation(Timestamp::UNIX_EPOCH),
                rank_event_id,
            )
            .unwrap();
        let rank = Rank::between(Some(issue.rank()), None).unwrap();
        let (ranked, events) = transition.applied_to(&issue, Some(rank.clone())).unwrap();
        assert_eq!(ranked.rank(), &rank);
        assert_eq!(ranked.revision(), issue.revision());
        assert_eq!(ranked.updated_at(), issue.updated_at());
        assert_eq!(events.len(), 1);
        let IssueEvent::IssueRanked {
            event_id,
            rank: event_rank,
            ..
        } = &events[0]
        else {
            panic!("a rank change emits IssueRanked");
        };
        assert_eq!(*event_id, rank_event_id);
        assert_eq!(event_rank, &rank);
    }

    #[test]
    fn ranking_and_changing_status_emit_events_with_distinct_ids() {
        let (to_do, doing) = (status("Por hacer"), status("En curso"));
        let issue = issue_in(&to_do, 1);
        let rank_event_id = Id::new_v7(Timestamp::from_unix_millis(1).unwrap());
        let transition = issue
            .transition(
                &to_do,
                &doing,
                Placement::After(IssueId::new(id())),
                creation(Timestamp::UNIX_EPOCH),
                rank_event_id,
            )
            .unwrap();
        let rank = Rank::between(Some(issue.rank()), None).unwrap();
        let (moved, events) = transition.applied_to(&issue, Some(rank)).unwrap();
        assert_eq!(moved.revision(), issue.revision() + 1);
        assert_eq!(events.len(), 2);
        assert_ne!(events[0].id(), events[1].id());
        assert_eq!(events[1].id(), rank_event_id);
    }

    #[test]
    fn placement_calculates_a_rank_before_or_after_its_neighbour() {
        let neighbour = Rank::parse("i").unwrap();
        let after = rank_for(&Placement::After(IssueId::new(id())), &neighbour, None).unwrap();
        let before = rank_for(&Placement::Before(IssueId::new(id())), &neighbour, None).unwrap();
        assert!(after > neighbour);
        assert!(before < neighbour);
    }

    fn facts(
        id: IssueId,
        issue_type: IssueType,
        status: StatusId,
        sprint: Option<SprintId>,
    ) -> NeighbourFacts {
        NeighbourFacts {
            id,
            issue_type,
            status,
            sprint,
        }
    }

    fn of_type(issue: &Issue, issue_type: IssueType) -> Issue {
        Issue::restore(
            issue.id(),
            issue.project_id(),
            issue.organization_id(),
            issue.number(),
            issue_type,
            issue.title().clone(),
            None,
            issue.status_id(),
            None,
            None,
            None,
            None,
            Labels::default(),
            None,
            None,
            None,
            issue.reporter_id(),
            issue.created_at(),
            issue.updated_at(),
            issue.revision(),
            issue.rank().clone(),
        )
    }

    #[test]
    fn on_the_board_the_neighbour_is_in_the_status_the_issue_goes_to() {
        let (to_do, doing) = (status("Por hacer"), status("En curso"));
        let issue = issue_in(&to_do, 1);
        let neighbour = IssueId::new(id());
        let transition = issue
            .transition(
                &to_do,
                &doing,
                Placement::After(neighbour),
                creation(Timestamp::UNIX_EPOCH),
                id(),
            )
            .unwrap();
        assert_eq!(transition.scope(), NeighbourScope::Column);
        let task = IssueType::Task;
        assert!(transition.admits_neighbour(&issue, &facts(neighbour, task, doing.id, None)));
        assert!(!transition.admits_neighbour(&issue, &facts(neighbour, task, to_do.id, None)));
        assert!(!transition.admits_neighbour(&issue, &facts(issue.id(), task, doing.id, None)));
        // On the board an epic or a subtask is a card like any other.
        let subtask = IssueType::Subtask;
        assert!(transition.admits_neighbour(&issue, &facts(neighbour, subtask, doing.id, None)));
    }

    #[test]
    fn on_the_board_the_neighbour_may_be_seen_in_another_status() {
        let (to_do, doing) = (status("Por hacer"), status("En curso"));
        let issue = issue_in(&to_do, 1);
        let neighbour = IssueId::new(id());
        let transition = issue
            .transition(
                &to_do,
                &to_do,
                Placement::After(neighbour),
                creation(Timestamp::UNIX_EPOCH),
                id(),
            )
            .unwrap()
            .with_neighbour_in(doing.id);
        let task = IssueType::Task;
        assert!(transition.admits_neighbour(&issue, &facts(neighbour, task, doing.id, None)));
        // Not where it is seen any more, even in the destination.
        assert!(!transition.admits_neighbour(&issue, &facts(neighbour, task, to_do.id, None)));
    }

    #[test]
    fn in_the_backlog_view_the_neighbour_is_in_the_same_sprint_whatever_its_status() {
        let (to_do, doing) = (status("Por hacer"), status("En curso"));
        let issue = issue_in(&to_do, 1);
        let neighbour = IssueId::new(id());
        let sprint = SprintId::new(id());
        let transition = issue
            .reorder_in_plan(
                &to_do,
                Placement::Before(neighbour),
                creation(Timestamp::UNIX_EPOCH),
                id(),
            )
            .unwrap()
            .unwrap();
        assert_eq!(transition.scope(), NeighbourScope::Plan);
        assert!(!transition.changes_status());
        let bug = IssueType::Bug;
        // Both in the backlog, in any status.
        assert!(transition.admits_neighbour(&issue, &facts(neighbour, bug, doing.id, None)));
        // The neighbour is in a sprint, the issue in none.
        assert!(
            !transition.admits_neighbour(&issue, &facts(neighbour, bug, to_do.id, Some(sprint)))
        );
        assert!(!transition.admits_neighbour(&issue, &facts(issue.id(), bug, to_do.id, None)));
    }

    #[test]
    fn in_the_backlog_view_an_epic_or_a_subtask_is_no_neighbour() {
        let to_do = status("Por hacer");
        let issue = issue_in(&to_do, 1);
        let neighbour = IssueId::new(id());
        let transition = issue
            .reorder_in_plan(
                &to_do,
                Placement::After(neighbour),
                creation(Timestamp::UNIX_EPOCH),
                id(),
            )
            .unwrap()
            .unwrap();
        // Their sprint is always empty, but they are not in the backlog.
        for issue_type in [IssueType::Epic, IssueType::Subtask] {
            assert!(
                !transition.admits_neighbour(&issue, &facts(neighbour, issue_type, to_do.id, None))
            );
        }
        assert!(
            transition
                .admits_neighbour(&issue, &facts(neighbour, IssueType::Story, to_do.id, None))
        );
    }

    #[test]
    fn an_epic_or_a_subtask_is_not_ordered_in_the_backlog_view() {
        let to_do = status("Por hacer");
        let task = issue_in(&to_do, 1);
        for issue_type in [IssueType::Epic, IssueType::Subtask] {
            let issue = of_type(&task, issue_type);
            assert_eq!(
                issue.reorder_in_plan(
                    &to_do,
                    Placement::After(IssueId::new(id())),
                    creation(Timestamp::UNIX_EPOCH),
                    id(),
                ),
                Err(NotInPlan)
            );
        }
        for issue_type in [IssueType::Story, IssueType::Task, IssueType::Bug] {
            assert!(issue_type.is_planned());
        }
    }

    #[test]
    fn a_reordering_in_the_backlog_view_needs_a_neighbour() {
        let to_do = status("Por hacer");
        let issue = issue_in(&to_do, 1);
        assert_eq!(
            issue.reorder_in_plan(
                &to_do,
                Placement::Keep,
                creation(Timestamp::UNIX_EPOCH),
                id()
            ),
            Ok(None)
        );
    }

    #[test]
    fn a_reordering_in_the_backlog_view_keeps_the_revision() {
        let to_do = status("Por hacer");
        let issue = issue_in(&to_do, 3);
        let neighbour = IssueId::new(id());
        let transition = issue
            .reorder_in_plan(
                &to_do,
                Placement::After(neighbour),
                creation(Timestamp::UNIX_EPOCH),
                id(),
            )
            .unwrap()
            .unwrap();
        let rank = Rank::between(Some(issue.rank()), None).unwrap();
        let (ranked, events) = transition.applied_to(&issue, Some(rank.clone())).unwrap();
        assert_eq!(ranked.revision(), 3);
        assert_eq!(ranked.rank(), &rank);
        assert!(matches!(
            events.as_slice(),
            [IssueEvent::IssueRanked { .. }]
        ));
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
            None,
            AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            Timestamp::UNIX_EPOCH,
            updated_at,
            revision,
            Rank::between(None, None).unwrap(),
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
                Placement::Keep,
                Creation {
                    event_id: Id::new_v7(Timestamp::UNIX_EPOCH),
                    actor: AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
                    now: at("2026-11-24T10:00:00Z"),
                },
                Id::new_v7(Timestamp::UNIX_EPOCH),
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
            None,
            read.reporter_id(),
            read.created_at(),
            at("2026-11-24T10:01:00Z"),
            2,
            read.rank().clone(),
        );
        let (moved, _) = transition.applied_to(&edited, None).unwrap();
        assert_eq!(moved.updated_at(), at("2026-11-24T10:01:00Z"));
        assert_eq!(moved.revision(), 3);
    }
}
