//! Changing and deleting many issues of the list at once (E8-4, D88): the
//! selection, the dialog and what the last answer said.

use std::collections::HashSet;

use crate::app::Ticket;
use crate::gateway::{Failure, IssueId, IssuesChange};
use crate::screens::board::IssueEditError;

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
        true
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
}
