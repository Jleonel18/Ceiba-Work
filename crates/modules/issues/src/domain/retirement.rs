//! The decision this module keeps about a status the workflow module is
//! removing (D42).
//!
//! The workflow module marks a status as retiring, with the revision of the
//! workflow as the mark, and then asks this module to retire it for that
//! mark. This module counts the issues of the status and decides in the same
//! atomic operation: «retired» (no issue goes into it any more) or «has
//! issues» (the status goes back to the workflow). The decision of a mark is
//! final, and creating an issue looks at it in the transaction that stores
//! the issue. No instant, lease or barrier is involved: after the mark no
//! read of the workflow offers the status, so only a creation that read it
//! before can reach it, and «retired» refuses all of them.

use super::references::{ProjectId, StatusId};

/// The mark of a removal: the revision of the workflow saved with the
/// status as retiring. Later marks of the same status are greater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RetirementMark(u32);

impl RetirementMark {
    pub fn new(revision: u32) -> Self {
        Self(revision)
    }

    pub fn revision(&self) -> u32 {
        self.0
    }
}

/// What was decided for a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetirementDecision {
    /// The status had no issues: none goes into it any more.
    Retired,
    /// The status had issues: it goes back to the workflow, and issues go
    /// into it as usual.
    HasIssues,
}

/// The answer to a request to retire a status for a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetireAnswer {
    Retired,
    HasIssues,
    /// A later mark of the status was already decided: this request belongs
    /// to a removal that was undone meanwhile. Nothing changes.
    Superseded,
}

impl From<RetirementDecision> for RetireAnswer {
    fn from(decision: RetirementDecision) -> Self {
        match decision {
            RetirementDecision::Retired => Self::Retired,
            RetirementDecision::HasIssues => Self::HasIssues,
        }
    }
}

/// The decision about a status of a project, for the latest mark seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusRetirement {
    project_id: ProjectId,
    status_id: StatusId,
    mark: RetirementMark,
    decision: RetirementDecision,
}

impl StatusRetirement {
    /// The decision for `mark`, once the issues of the status are counted.
    pub fn decide(
        project_id: ProjectId,
        status_id: StatusId,
        mark: RetirementMark,
        issues_in_status: u64,
    ) -> Self {
        let decision = if issues_in_status == 0 {
            RetirementDecision::Retired
        } else {
            RetirementDecision::HasIssues
        };
        Self {
            project_id,
            status_id,
            mark,
            decision,
        }
    }

    /// Rebuilds a stored decision, for the adapters.
    pub fn restore(
        project_id: ProjectId,
        status_id: StatusId,
        mark: RetirementMark,
        decision: RetirementDecision,
    ) -> Self {
        Self {
            project_id,
            status_id,
            mark,
            decision,
        }
    }

    /// What a new request for `mark` answers without counting again, if
    /// this decision settles it: the same mark gets the same answer, an
    /// older one is superseded, and «retired» never changes. `None` means
    /// the request is a later removal after «has issues»: count again and
    /// decide for it, replacing this decision.
    pub fn settles(&self, mark: RetirementMark) -> Option<RetireAnswer> {
        if mark == self.mark {
            return Some(self.decision.into());
        }
        if mark < self.mark {
            return Some(RetireAnswer::Superseded);
        }
        match self.decision {
            RetirementDecision::Retired => Some(RetireAnswer::Retired),
            RetirementDecision::HasIssues => None,
        }
    }

    /// Whether a new issue may go into the status.
    pub fn admits_issues(&self) -> bool {
        self.decision == RetirementDecision::HasIssues
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn status_id(&self) -> StatusId {
        self.status_id
    }

    pub fn mark(&self) -> RetirementMark {
        self.mark
    }

    pub fn decision(&self) -> RetirementDecision {
        self.decision
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_kernel::Id;

    use super::*;

    fn id(n: u8) -> Id {
        format!("0196d1c4-6f00-7000-8000-{n:012x}").parse().unwrap()
    }

    fn decided(mark: u32, issues: u64) -> StatusRetirement {
        StatusRetirement::decide(
            ProjectId::new(id(1)),
            StatusId::new(id(2)),
            RetirementMark::new(mark),
            issues,
        )
    }

    #[test]
    fn a_status_without_issues_is_retired() {
        let retired = decided(2, 0);
        assert_eq!(retired.decision(), RetirementDecision::Retired);
        assert!(!retired.admits_issues());
        let kept = decided(2, 3);
        assert_eq!(kept.decision(), RetirementDecision::HasIssues);
        assert!(kept.admits_issues());
    }

    #[test]
    fn the_same_mark_gets_the_same_answer() {
        assert_eq!(
            decided(2, 0).settles(RetirementMark::new(2)),
            Some(RetireAnswer::Retired)
        );
        assert_eq!(
            decided(2, 1).settles(RetirementMark::new(2)),
            Some(RetireAnswer::HasIssues)
        );
    }

    #[test]
    fn an_older_mark_is_superseded() {
        for issues in [0, 1] {
            assert_eq!(
                decided(5, issues).settles(RetirementMark::new(2)),
                Some(RetireAnswer::Superseded)
            );
        }
    }

    #[test]
    fn a_later_mark_decides_again_only_after_has_issues() {
        assert_eq!(decided(2, 1).settles(RetirementMark::new(5)), None);
        assert_eq!(
            decided(2, 0).settles(RetirementMark::new(5)),
            Some(RetireAnswer::Retired)
        );
    }
}
