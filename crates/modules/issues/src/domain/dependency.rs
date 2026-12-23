use std::collections::{HashMap, HashSet};

use super::issue::{IssueId, IssueViolation};

/// How many issues may block another (E4-9).
pub const MAX_BLOCKERS: usize = 20;

/// The issues that must be done before another one (E4-9, D78): each once,
/// in the order they were created, so that the same ones always compare
/// equal.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Blockers(Vec<IssueId>);

impl Blockers {
    pub fn new(blockers: Vec<IssueId>) -> Result<Self, IssueViolation> {
        let blockers = Self::restore(blockers);
        if blockers.0.len() > MAX_BLOCKERS {
            return Err(IssueViolation::TooManyBlockers);
        }
        Ok(blockers)
    }

    /// Blockers already checked, as an adapter reads them.
    pub fn restore(mut blockers: Vec<IssueId>) -> Self {
        // The identifiers are UUID v7: their order is that of creation.
        blockers.sort_unstable();
        blockers.dedup();
        Self(blockers)
    }

    pub fn as_slice(&self) -> &[IssueId] {
        &self.0
    }

    /// The identifiers as one text, for the history of a change.
    pub(super) fn joined(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| {
            self.0
                .iter()
                .map(|blocker| blocker.as_id().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        })
    }
}

/// One issue that waits for another (E4-9, D78).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dependency {
    pub blocker: IssueId,
    pub blocked: IssueId,
}

/// Whether `issue`, blocked by `blockers`, would end up waiting for itself
/// through the dependencies `stored` of its project (E4-9, D78). The
/// repository asks it in the transaction that stores them: two edits at the
/// same time must not close a circle between both.
pub fn waits_in_circle(issue: IssueId, blockers: &[IssueId], stored: &[Dependency]) -> bool {
    let mut waits_for: HashMap<IssueId, Vec<IssueId>> = HashMap::new();
    for dependency in stored {
        waits_for
            .entry(dependency.blocked)
            .or_default()
            .push(dependency.blocker);
    }
    let mut seen = HashSet::new();
    let mut pending = blockers.to_vec();
    while let Some(next) = pending.pop() {
        if next == issue {
            return true;
        }
        if seen.insert(next)
            && let Some(further) = waits_for.get(&next)
        {
            pending.extend(further);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_kernel::{Id, Timestamp};

    use super::*;

    fn ids<const N: usize>() -> [IssueId; N] {
        std::array::from_fn(|_| IssueId::new(Id::new_v7(Timestamp::UNIX_EPOCH)))
    }

    fn waits(blocked: IssueId, blocker: IssueId) -> Dependency {
        Dependency { blocker, blocked }
    }

    #[test]
    fn the_same_blockers_are_equal_in_any_order_and_repeated() {
        let [a, b] = ids();
        assert_eq!(Blockers::new(vec![b, a, b]), Blockers::new(vec![a, b]));
        assert_eq!(Blockers::new(vec![a, a]).unwrap().as_slice(), [a]);
    }

    #[test]
    fn an_issue_has_up_to_twenty_blockers() {
        let many: [IssueId; MAX_BLOCKERS + 1] = ids();
        assert!(Blockers::new(many[..MAX_BLOCKERS].to_vec()).is_ok());
        assert_eq!(
            Blockers::new(many.to_vec()),
            Err(IssueViolation::TooManyBlockers)
        );
    }

    #[test]
    fn an_issue_never_waits_for_itself() {
        let [a, b, c, d] = ids();
        let stored = [waits(b, a), waits(c, b), waits(d, b)];
        assert!(waits_in_circle(a, &[a], &[]));
        assert!(waits_in_circle(a, &[b], &stored));
        assert!(waits_in_circle(a, &[d, c], &stored));
        // Two ways to the same issue are not a circle.
        assert!(!waits_in_circle(a, &[], &stored));
        assert!(!waits_in_circle(d, &[b, c], &stored));
    }

    #[test]
    fn a_circle_already_stored_does_not_loop_for_ever() {
        let [a, b, c] = ids();
        assert!(!waits_in_circle(a, &[b], &[waits(b, c), waits(c, b)]));
    }
}
