//! The board of a project, where its admin configures the workflow (E5-1):
//! each status is a column, as approved in `docs/mockups/proyecto-flujo.html`
//! (D39). The issues on the board come with E4 and E5-4.

use crate::app::Ticket;
use crate::gateway::{BoardStatus, StatusGroup, StatusId, Workflow, WorkflowChange};
use crate::screens::account::Loadable;

/// How many times the board is asked for again, a moment apart, while the
/// server is still preparing it (`workflow_not_prepared`, D39).
pub const PREPARING_ATTEMPTS: u8 = 5;

/// How long to wait before asking again, in milliseconds (D39).
pub const PREPARING_WAIT_MS: u32 = 2_000;

/// How many times the board is asked for again, [`PREPARING_WAIT_MS`]
/// apart, while one of its columns is being removed: the server ends a
/// removal left halfway on its own in a moment (D42).
pub const RETIRING_READS: u8 = 5;

/// What is wrong with the name of a status, shown under its field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusNameError {
    Missing,
    /// `status_name_taken`.
    Taken,
    /// `status_name_too_long`.
    TooLong,
}

impl StatusNameError {
    /// The error of the name for an error code of the API, if it is one.
    pub(crate) fn of(code: Option<&str>) -> Option<Self> {
        match code {
            Some("status_name_missing") => Some(Self::Missing),
            Some("status_name_taken") => Some(Self::Taken),
            Some("status_name_too_long") => Some(Self::TooLong),
            _ => None,
        }
    }
}

/// A notice above the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardNotice {
    /// `workflow_not_prepared`: asked again by itself; once it gives up,
    /// «Volver a intentar».
    Preparing {
        gave_up: bool,
    },
    /// `status_group_left_empty`: the group that would be left empty.
    GroupLeftEmpty(StatusGroup),
    /// The status is now the default done one.
    NewDefaultDone,
    /// `changed_meanwhile` (or a status that is gone): the board was
    /// loaded again.
    ChangedMeanwhile,
    /// `not_allowed`: the role changed; the project is asked for again.
    NotAllowed,
    /// `status_has_issues`: the column came back to the board (D42).
    HasIssues,
    /// `status_retiring`: someone is removing that column (D42).
    Retiring,
    /// No answer.
    Unreachable,
    Unexpected,
}

/// The form of the last column, to add a status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewStatus {
    pub(crate) name: String,
    pub(crate) group: StatusGroup,
    pub(crate) error: Option<StatusNameError>,
    pub(crate) pending: Option<Ticket>,
}

impl NewStatus {
    pub(crate) fn new() -> Self {
        Self {
            name: String::new(),
            group: StatusGroup::InProgress,
            error: None,
            pending: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn group(&self) -> StatusGroup {
        self.group
    }

    pub fn error(&self) -> Option<StatusNameError> {
        self.error
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}

/// A column whose name is being edited in its header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renaming {
    pub(crate) status: StatusId,
    pub(crate) name: String,
    pub(crate) error: Option<StatusNameError>,
    pub(crate) pending: Option<Ticket>,
}

impl Renaming {
    pub fn status(&self) -> &StatusId {
        &self.status
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn error(&self) -> Option<StatusNameError> {
        self.error
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}

/// The modal that confirms removing a column, or the end of a removal
/// under way, which needs no confirmation (D42).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removing {
    pub(crate) status: StatusId,
    pub(crate) name: String,
    pub(crate) pending: Option<Ticket>,
    /// Ending a removal under way: no modal.
    pub(crate) finishing: bool,
}

impl Removing {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}

/// A change shown before the server answers (order, group, default done):
/// the workflow as it was, to go back to if it is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) ticket: Ticket,
    pub(crate) before: Workflow,
    /// The group a regrouped status left, for `status_group_left_empty`.
    pub(crate) left: Option<StatusGroup>,
    pub(crate) default_done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    pub(crate) workflow: Loadable<Workflow>,
    pub(crate) loading: Option<Ticket>,
    /// The wait before asking again for a board being prepared, and how
    /// many times it was asked.
    pub(crate) waiting: Option<Ticket>,
    pub(crate) attempts: u8,
    /// How many times it was asked again while a column is being removed.
    pub(crate) retiring_reads: u8,
    pub(crate) menu: Option<StatusId>,
    pub(crate) adding: Option<NewStatus>,
    pub(crate) renaming: Option<Renaming>,
    pub(crate) removing: Option<Removing>,
    pub(crate) shown: Option<Shown>,
    pub(crate) notice: Option<BoardNotice>,
    /// A change was refused or left unsure and what the board shows may not
    /// be what the server has, until it is read again.
    pub(crate) out_of_date: bool,
    /// The change that got no answer, until the board is read again.
    pub(crate) unanswered: Option<WorkflowChange>,
}

impl Board {
    pub(crate) fn new() -> Self {
        Self {
            workflow: Loadable::Loading,
            loading: None,
            waiting: None,
            attempts: 0,
            retiring_reads: 0,
            menu: None,
            adding: None,
            renaming: None,
            removing: None,
            shown: None,
            notice: None,
            out_of_date: false,
            unanswered: None,
        }
    }

    pub fn workflow(&self) -> &Loadable<Workflow> {
        &self.workflow
    }

    /// The columns, in order; none until the board is loaded.
    pub fn columns(&self) -> &[BoardStatus] {
        match &self.workflow {
            Loadable::Loaded(workflow) => &workflow.statuses,
            _ => &[],
        }
    }

    pub fn column(&self, status: &StatusId) -> Option<&BoardStatus> {
        self.columns().iter().find(|column| column.id == *status)
    }

    pub fn is_default_done(&self, status: &StatusId) -> bool {
        matches!(&self.workflow, Loadable::Loaded(workflow) if workflow.default_done == *status)
    }

    /// The column is being removed (D42): it only offers to end that.
    pub fn is_retiring(&self, status: &StatusId) -> bool {
        self.column(status).is_some_and(|column| column.retiring)
    }

    /// A column there that is not being removed.
    fn settled(&self, status: &StatusId) -> bool {
        self.column(status).is_some_and(|column| !column.retiring)
    }

    /// Whether any column is being removed.
    pub(crate) fn has_retiring(&self) -> bool {
        self.columns().iter().any(|column| column.retiring)
    }

    /// After a new workflow arrives: the editor of a name and the menu of a
    /// column that is gone or is being removed close, so a refused name is
    /// never sent again and the column offers to finish its removal (D42).
    pub(crate) fn drop_stale_editors(&mut self) {
        if self
            .renaming
            .as_ref()
            .is_some_and(|renaming| !self.settled(&renaming.status))
        {
            self.renaming = None;
        }
        if self
            .menu
            .as_ref()
            .is_some_and(|status| self.column(status).is_none())
        {
            self.menu = None;
        }
    }

    /// While a column is being removed, the board is asked for again a few
    /// times, [`PREPARING_WAIT_MS`] apart: the server ends a removal left
    /// halfway in a moment (D42). Once none is, the count starts again.
    pub(crate) fn poll_retiring(&mut self, wait: Ticket) -> Option<(Ticket, u32)> {
        if !self.has_retiring() {
            self.retiring_reads = 0;
            return None;
        }
        if self.retiring_reads >= RETIRING_READS {
            return None;
        }
        self.retiring_reads += 1;
        self.waiting = Some(wait);
        Some((wait, PREPARING_WAIT_MS))
    }

    pub fn can_rename(&self, status: &StatusId) -> bool {
        self.settled(status)
    }

    pub fn can_regroup(&self, status: &StatusId) -> bool {
        self.settled(status)
    }

    /// A column being removed keeps its place: it has no handle (D42).
    pub fn can_drag(&self, status: &StatusId) -> bool {
        self.settled(status)
    }

    /// «Terminar de quitar» on a column being removed (D42).
    pub fn can_finish_removal(&self, status: &StatusId) -> bool {
        self.is_retiring(status)
    }

    fn position(&self, status: &StatusId) -> Option<usize> {
        self.columns()
            .iter()
            .position(|column| column.id == *status)
    }

    pub fn can_move_left(&self, status: &StatusId) -> bool {
        self.settled(status) && self.position(status).is_some_and(|index| index > 0)
    }

    pub fn can_move_right(&self, status: &StatusId) -> bool {
        self.settled(status)
            && self
                .position(status)
                .is_some_and(|index| index + 1 < self.columns().len())
    }

    /// Only a column of the done group that is not the default done one
    /// offers to become it.
    pub fn offers_default_done(&self, status: &StatusId) -> bool {
        self.column(status)
            .is_some_and(|column| column.group == StatusGroup::Done && !column.retiring)
            && !self.is_default_done(status)
    }

    /// The default done column is never removed: another one is made
    /// default first (D37).
    pub fn can_remove(&self, status: &StatusId) -> bool {
        self.settled(status) && !self.is_default_done(status)
    }

    /// The column whose menu is open.
    pub fn menu(&self) -> Option<&StatusId> {
        self.menu.as_ref()
    }

    /// The form to add a status, while it is open.
    pub fn adding(&self) -> Option<&NewStatus> {
        self.adding.as_ref()
    }

    pub fn renaming(&self) -> Option<&Renaming> {
        self.renaming.as_ref()
    }

    /// The modal that confirms removing a column, while it is open. Ending
    /// a removal under way has none.
    pub fn removing(&self) -> Option<&Removing> {
        self.removing
            .as_ref()
            .filter(|removing| !removing.finishing)
    }

    pub fn notice(&self) -> Option<BoardNotice> {
        self.notice
    }

    /// Whether pressing «Reintentar» asks the board again: it could not be
    /// loaded, it gave up being prepared, or reading it again after a change
    /// that left it out of date failed. It never sends a change again.
    pub fn can_retry(&self) -> bool {
        self.notice == Some(BoardNotice::Preparing { gave_up: true })
            || self.workflow == Loadable::Failed
            || (self.out_of_date
                && self.loading.is_none()
                && self.waiting.is_none()
                && matches!(self.workflow, Loadable::Loaded(_)))
    }

    /// The board is asked for again after a change was refused or got no
    /// answer: what it shows may be out of date until it arrives, so no
    /// other change is accepted meanwhile.
    pub fn is_reloading(&self) -> bool {
        self.loading.is_some() && matches!(self.workflow, Loadable::Loaded(_))
    }

    /// A change is on its way, or the board is out of date or being asked
    /// for again: the others wait for an answer or for the board to be read.
    pub fn is_saving(&self) -> bool {
        self.is_reloading()
            || (self.out_of_date && matches!(self.workflow, Loadable::Loaded(_)))
            || self.is_sending()
    }

    /// A change is on its way, or a read of the board: an automatic read
    /// waits for it (D42). A board out of date with nothing on its way is
    /// read again.
    pub(crate) fn is_busy(&self) -> bool {
        self.loading.is_some() || self.is_sending()
    }

    fn is_sending(&self) -> bool {
        self.shown.is_some()
            || self.adding.as_ref().is_some_and(NewStatus::is_sending)
            || self.renaming.as_ref().is_some_and(Renaming::is_sending)
            || self.removing.as_ref().is_some_and(Removing::is_sending)
    }
}
