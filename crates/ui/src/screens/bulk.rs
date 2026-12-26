//! Changing and deleting many issues of the list at once (E8-4, D88): the
//! selection, the dialog and what the last answer said.

use std::collections::HashSet;

use crate::app::Ticket;
use crate::gateway::{Failure, IssueId, IssuesChange};
use crate::screens::board::{IssueEditError, labels_of};

/// The most issues one change or deletion takes (D88).
pub const MAX_SELECTED: usize = 200;

/// How much of the rows drawn is selected: what the checkbox of the header
/// shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawnSelection {
    None,
    Some,
    All,
}

impl DrawnSelection {
    pub fn of<'a>(
        drawn: impl IntoIterator<Item = &'a IssueId>,
        selected: &HashSet<IssueId>,
    ) -> Self {
        let (mut rows, mut chosen) = (0, 0);
        for id in drawn {
            rows += 1;
            chosen += usize::from(selected.contains(id));
        }
        match chosen {
            0 => Self::None,
            chosen if chosen == rows => Self::All,
            _ => Self::Some,
        }
    }
}

/// Why an issue was not changed or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// One the panel of an issue says about its form.
    Edit(IssueEditError),
    ChangedMeanwhile,
    /// Someone deleted it.
    Gone,
    HasChildren,
    StatusGone,
    Other,
}

impl Refusal {
    pub(crate) fn of(code: &str) -> Self {
        match code {
            "changed_meanwhile" => Self::ChangedMeanwhile,
            "issue_not_found" => Self::Gone,
            "issue_has_children" => Self::HasChildren,
            "status_not_found" | "status_retiring" => Self::StatusGone,
            code => IssueEditError::of(Some(code)).map_or(Self::Other, Self::Edit),
        }
    }
}

/// An issue refused, by the key it had when it was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub id: IssueId,
    pub key: String,
    pub reason: Refusal,
}

/// What the last change or deletion answered, above the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkSaid {
    Changed {
        done: usize,
        refused: Vec<Refused>,
    },
    Deleted {
        done: usize,
        refused: Vec<Refused>,
    },
    /// No answer: it may have been done, and it is not sent again.
    Unreachable,
    Failed(Failure),
}

/// Why the whole request was refused, said in its dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkError {
    /// `too_many_requests` (D51).
    TooFast,
    /// `no_change`.
    NoChange,
    /// `too_many_issues`.
    TooMany,
    /// `no_issues`.
    NoIssues,
    Failed(Failure),
}

/// What «Cambiar» has chosen; every field starts as «No cambiar».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeForm {
    pub(crate) change: IssuesChange,
    pub(crate) added: String,
    pub(crate) removed: String,
}

impl ChangeForm {
    /// The fields chosen, without the labels.
    pub fn chosen(&self) -> &IssuesChange {
        &self.change
    }

    pub fn added(&self) -> &str {
        &self.added
    }

    pub fn removed(&self) -> &str {
        &self.removed
    }

    /// Whether nothing is chosen: nothing to send.
    pub fn is_empty(&self) -> bool {
        self.change == IssuesChange::default()
            && labels_of(&self.added).is_empty()
            && labels_of(&self.removed).is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkDialog {
    Change(ChangeForm),
    Delete,
}

/// A change or deletion on its way: the keys it was sent about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sending {
    pub(crate) ticket: Ticket,
    pub(crate) keys: Vec<(IssueId, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bulk {
    pub(crate) selected: HashSet<IssueId>,
    /// The last selection asked for more than [`MAX_SELECTED`].
    pub(crate) capped: bool,
    pub(crate) dialog: Option<BulkDialog>,
    pub(crate) error: Option<BulkError>,
    pub(crate) sending: Option<Sending>,
    pub(crate) said: Option<BulkSaid>,
}

impl Bulk {
    pub fn selected(&self) -> &HashSet<IssueId> {
        &self.selected
    }

    pub fn is_capped(&self) -> bool {
        self.capped
    }

    pub fn dialog(&self) -> Option<&BulkDialog> {
        self.dialog.as_ref()
    }

    pub fn error(&self) -> Option<BulkError> {
        self.error
    }

    pub fn is_sending(&self) -> bool {
        self.sending.is_some()
    }

    pub fn said(&self) -> Option<&BulkSaid> {
        self.said.as_ref()
    }

    /// Selects in this order until [`MAX_SELECTED`] are, and says so if
    /// some are left out.
    pub(crate) fn select(&mut self, issues: impl IntoIterator<Item = IssueId>) {
        self.capped = false;
        for issue in issues {
            if self.selected.len() >= MAX_SELECTED && !self.selected.contains(&issue) {
                self.capped = true;
                return;
            }
            self.selected.insert(issue);
        }
    }

    pub(crate) fn deselect<'a>(&mut self, issues: impl IntoIterator<Item = &'a IssueId>) {
        for issue in issues {
            self.selected.remove(issue);
        }
        self.settle();
    }

    /// Keeps only what is still there: nothing that is not on screen may be
    /// changed.
    pub(crate) fn keep_only(&mut self, there: &HashSet<&IssueId>) {
        if self.selected.iter().any(|issue| !there.contains(issue)) {
            self.selected.retain(|issue| there.contains(issue));
            self.settle();
        }
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selected.clear();
        self.settle();
    }

    /// The tab is left: what is on its way stays so.
    pub(crate) fn leave(&mut self) {
        self.clear_selection();
        self.dialog = None;
        self.error = None;
        self.said = None;
    }

    /// A query of its own: the last answer was about the one before.
    pub(crate) fn start_over(&mut self) {
        self.clear_selection();
        self.said = None;
    }

    /// A dialog about nothing closes, unless it waits for its answer.
    fn settle(&mut self) {
        if self.selected.len() < MAX_SELECTED {
            self.capped = false;
        }
        if self.selected.is_empty() && self.sending.is_none() {
            self.dialog = None;
            self.error = None;
        }
    }
}
