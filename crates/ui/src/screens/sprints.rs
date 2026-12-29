//! The list of sprints and its create/edit dialog (E6-1).

use crate::app::Ticket;
use crate::gateway::{Failure, Sprint};

/// A validation error shown beside the sprint fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintFormError {
    NameMissing,
    NameTooLong,
    GoalTooLong,
    DatesReversed,
    DateMalformed,
    DatesRequired,
}

impl SprintFormError {
    pub(crate) fn of(code: Option<&str>) -> Option<Self> {
        match code {
            Some("sprint_name_missing") => Some(Self::NameMissing),
            Some("sprint_name_too_long") => Some(Self::NameTooLong),
            Some("sprint_goal_too_long") => Some(Self::GoalTooLong),
            Some("sprint_dates_reversed") => Some(Self::DatesReversed),
            Some("sprint_date_malformed") => Some(Self::DateMalformed),
            Some("sprint_dates_required") => Some(Self::DatesRequired),
            _ => None,
        }
    }
}

/// A notice after the interface asks to start a sprint (E6-2) or to close
/// one (E6-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintStartNotice {
    DatesRequired,
    AnotherSprintActive,
    /// `board_without_sprints`: the board is continuous (E5-3, D100).
    BoardWithoutSprints,
    AlreadyActive,
    ChangedMeanwhile,
    Unreachable,
    Closed,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
    /// `sprint_not_active`: only the active sprint is closed (E6-3, D56).
    NotActive,
    /// `destination_not_planned`: the sprint chosen for the unfinished
    /// issues is no longer planned (E6-3, D56).
    DestinationNotPlanned,
    /// `sprint_closed` when closing: someone else closed it first.
    AlreadyClosed,
}

/// The confirmation of closing the active sprint (E6-3, D56), with where
/// its unfinished issues go: a planned sprint, or the backlog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintCloseConfirmation {
    pub(crate) sprint: Box<Sprint>,
    pub(crate) move_to: Option<String>,
    pub(crate) pending: Option<Ticket>,
}

impl SprintCloseConfirmation {
    pub(crate) fn new(sprint: &Sprint) -> Self {
        Self {
            sprint: Box::new(sprint.clone()),
            move_to: None,
            pending: None,
        }
    }

    pub fn sprint(&self) -> &Sprint {
        &self.sprint
    }

    /// Where the unfinished issues go: a planned sprint, or none for the
    /// backlog.
    pub fn move_to(&self) -> Option<&str> {
        self.move_to.as_deref()
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}

/// The confirmation of starting one planned sprint (E6-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintStartConfirmation {
    pub(crate) sprint: Box<Sprint>,
    pub(crate) pending: Option<Ticket>,
}

impl SprintStartConfirmation {
    pub(crate) fn new(sprint: &Sprint) -> Self {
        Self {
            sprint: Box::new(sprint.clone()),
            pending: None,
        }
    }

    pub fn sprint(&self) -> &Sprint {
        &self.sprint
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}

/// A notice within the create/edit dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintFormNotice {
    /// `changed_meanwhile`: the list was read again, and the form reconciled.
    ChangedMeanwhile,
    /// No answer: the list was read again, and the write was not repeated.
    Unreachable,
    /// `sprint_closed`: the sprint can no longer be edited; the list was
    /// read again.
    Closed,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// The shared create/edit dialog for a sprint (E6-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintForm {
    pub(crate) sprint_id: Option<String>,
    pub(crate) revision: u64,
    pub(crate) opened: Option<Box<Sprint>>,
    pub(crate) name: String,
    pub(crate) goal: String,
    pub(crate) start_date: String,
    pub(crate) end_date: String,
    pub(crate) error: Option<SprintFormError>,
    pub(crate) notice: Option<SprintFormNotice>,
    pub(crate) pending: Option<Ticket>,
}

impl SprintForm {
    pub(crate) fn create(name: String) -> Self {
        Self {
            sprint_id: None,
            revision: 0,
            opened: None,
            name,
            goal: String::new(),
            start_date: String::new(),
            end_date: String::new(),
            error: None,
            notice: None,
            pending: None,
        }
    }

    pub(crate) fn edit(sprint: &Sprint) -> Self {
        Self {
            sprint_id: Some(sprint.id.clone()),
            revision: sprint.revision,
            opened: Some(Box::new(sprint.clone())),
            name: sprint.name.clone(),
            goal: sprint.goal.clone().unwrap_or_default(),
            start_date: sprint.start_date.clone().unwrap_or_default(),
            end_date: sprint.end_date.clone().unwrap_or_default(),
            error: None,
            notice: None,
            pending: None,
        }
    }

    /// Keeps fields the person changed while adopting the new revision and
    /// any values that were left untouched (E6-1, as in E4-2).
    pub(crate) fn reconcile(&mut self, now: &Sprint) {
        let Some(was) = self.opened.as_deref() else {
            return;
        };
        if self.name == was.name {
            self.name = now.name.clone();
        }
        if self.goal == was.goal.as_deref().unwrap_or_default() {
            self.goal = now.goal.clone().unwrap_or_default();
        }
        if self.start_date == was.start_date.as_deref().unwrap_or_default() {
            self.start_date = now.start_date.clone().unwrap_or_default();
        }
        if self.end_date == was.end_date.as_deref().unwrap_or_default() {
            self.end_date = now.end_date.clone().unwrap_or_default();
        }
        self.revision = now.revision;
        self.opened = Some(Box::new(now.clone()));
    }

    pub fn sprint_id(&self) -> Option<&str> {
        self.sprint_id.as_deref()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn goal(&self) -> &str {
        &self.goal
    }

    pub fn start_date(&self) -> &str {
        &self.start_date
    }

    pub fn end_date(&self) -> &str {
        &self.end_date
    }

    pub fn error(&self) -> Option<SprintFormError> {
        self.error
    }

    pub fn notice(&self) -> Option<SprintFormNotice> {
        self.notice
    }

    pub fn is_editing(&self) -> bool {
        self.sprint_id.is_some()
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}
