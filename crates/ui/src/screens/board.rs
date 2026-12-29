//! The board of a project, where its admin configures the workflow (E5-1):
//! each status is a column, as approved in `docs/mockups/proyecto-flujo.html`
//! (D39). The issues on the board come with E4 and E5-4.

use std::collections::{HashMap, HashSet};

use crate::app::Ticket;
use crate::gateway::{
    AccountId, BoardIssue, BoardMode, BoardStatus, ColumnDraft, Failure, IssueAttachment,
    IssueComment, IssueGitHub, IssueHistoryEntry, IssueId, IssueType, IssueWatcher, Placement,
    Priority, StatusGroup, StatusId, Workflow, WorkflowChange,
};
use crate::screens::account::Loadable;
use crate::screens::timeline::Progress;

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
    Preparing { gave_up: bool },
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
    /// An issue is in a status the board could not read yet (D44):
    /// «Reintentar» reads the board again.
    UnknownColumn,
    /// No answer.
    Unreachable,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// The longest name of a column, in characters, without spaces around it.
const COLUMN_NAME_MAX: usize = 40;

/// What is wrong with the name of a column of several statuses (D98).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnNameError {
    /// `column_name_missing`.
    Missing,
    /// `column_name_too_long`.
    TooLong,
}

impl ColumnNameError {
    /// The error of the name for an error code of the API, if it is one.
    pub(crate) fn of(code: Option<&str>) -> Option<Self> {
        match code {
            Some("column_name_missing") => Some(Self::Missing),
            Some("column_name_too_long") => Some(Self::TooLong),
            _ => None,
        }
    }

    /// What the interface can tell without asking.
    pub(crate) fn in_name(name: &str) -> Option<Self> {
        match name.trim().chars().count() {
            0 => Some(Self::Missing),
            length if length > COLUMN_NAME_MAX => Some(Self::TooLong),
            _ => None,
        }
    }
}

/// A column of the board as it is drawn (E5-5, D98): a run of statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column<'a> {
    name: &'a str,
    first: &'a BoardStatus,
    statuses: Vec<&'a BoardStatus>,
    limit: Option<u32>,
}

impl<'a> Column<'a> {
    /// What addresses the column: its first status.
    pub fn id(&self) -> &'a StatusId {
        &self.first.id
    }

    pub fn name(&self) -> &'a str {
        self.name
    }

    /// The issues it may hold before it is marked (E5-2, D99).
    pub fn limit(&self) -> Option<u32> {
        self.limit
    }

    /// Whether `cards`, the ones it shows, are more than its limit.
    pub fn is_over(&self, cards: usize) -> bool {
        self.limit.is_some_and(|limit| cards > limit as usize)
    }

    /// The status whose group marks the header.
    pub fn first(&self) -> &'a BoardStatus {
        self.first
    }

    pub fn statuses(&self) -> &[&'a BoardStatus] {
        &self.statuses
    }

    pub fn holds(&self, status: &StatusId) -> bool {
        self.statuses.iter().any(|held| held.id == *status)
    }

    /// Whether it has several statuses, and so a name of its own.
    pub fn is_joined(&self) -> bool {
        self.statuses.len() > 1
    }

    /// Whether all its statuses are being removed: it takes no card from
    /// another column and keeps its place.
    pub fn is_retiring(&self) -> bool {
        self.statuses.iter().all(|status| status.retiring)
    }

    /// The status a card from another column goes to (D98).
    fn landing(&self) -> Option<&'a BoardStatus> {
        self.statuses
            .iter()
            .find(|status| !status.retiring)
            .copied()
    }
}

/// A status in a column of the draft of the «Board columns» window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftStatus {
    pub id: StatusId,
    pub name: String,
}

/// A column of the draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftColumn {
    /// Only used while it has several statuses.
    pub(crate) name: String,
    pub(crate) statuses: Vec<DraftStatus>,
    pub(crate) error: Option<ColumnNameError>,
    /// As typed: blank for no limit (E5-2, D99).
    pub(crate) limit: String,
    pub(crate) limit_error: bool,
}

/// The highest limit of a column (D99); the lowest is 1.
const COLUMN_LIMIT_MAX: u32 = 999;

impl DraftColumn {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn statuses(&self) -> &[DraftStatus] {
        &self.statuses
    }

    pub fn error(&self) -> Option<ColumnNameError> {
        self.error
    }

    pub fn limit(&self) -> &str {
        &self.limit
    }

    pub fn has_limit_error(&self) -> bool {
        self.limit_error
    }

    /// The limit typed, none for a blank field; `Err` if it is not a whole
    /// number from 1 to 999.
    fn typed_limit(&self) -> Result<Option<u32>, ()> {
        let text = self.limit.trim();
        if text.is_empty() {
            return Ok(None);
        }
        match text.parse() {
            Ok(limit @ 1..=COLUMN_LIMIT_MAX) if !text.starts_with('+') => Ok(Some(limit)),
            _ => Err(()),
        }
    }

    /// Whether it has a name of its own, to be typed.
    pub fn is_joined(&self) -> bool {
        self.statuses.len() > 1
    }

    /// What the other columns call it.
    pub fn label(&self) -> String {
        if self.is_joined() && !self.name.trim().is_empty() {
            return self.name.trim().to_owned();
        }
        let names: Vec<&str> = self.statuses.iter().map(|s| s.name.as_str()).collect();
        names.join(", ")
    }
}

/// The «Board columns» window (E5-5, D98): a draft of every column, saved
/// whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arranging {
    pub(crate) columns: Vec<DraftColumn>,
    /// The layout it opened with: saving it asks nothing.
    pub(crate) opened: Vec<ColumnDraft>,
    pub(crate) pending: Option<Ticket>,
}

impl Arranging {
    /// The draft of the columns of the board as they are.
    pub(crate) fn of(columns: &[Column<'_>]) -> Self {
        let columns: Vec<DraftColumn> = columns
            .iter()
            .map(|column| DraftColumn {
                name: column.name().to_owned(),
                statuses: column
                    .statuses()
                    .iter()
                    .map(|status| DraftStatus {
                        id: status.id.clone(),
                        name: status.name.clone(),
                    })
                    .collect(),
                error: None,
                limit: column.limit().map_or_else(String::new, |l| l.to_string()),
                limit_error: false,
            })
            .collect();
        let mut arranging = Self {
            columns,
            opened: Vec::new(),
            pending: None,
        };
        arranging.opened = arranging.layout();
        arranging
    }

    pub fn columns(&self) -> &[DraftColumn] {
        &self.columns
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    /// The draft as it would be saved: names trimmed, none for a column of
    /// one status.
    pub(crate) fn layout(&self) -> Vec<ColumnDraft> {
        self.columns
            .iter()
            .map(|column| ColumnDraft {
                name: column.is_joined().then(|| column.name.trim().to_owned()),
                statuses: column.statuses.iter().map(|s| s.id.clone()).collect(),
                wip_limit: column.typed_limit().unwrap_or_default(),
            })
            .collect()
    }

    fn find(&self, status: &StatusId) -> Option<(usize, usize)> {
        self.columns.iter().enumerate().find_map(|(at, column)| {
            column
                .statuses
                .iter()
                .position(|held| held.id == *status)
                .map(|row| (at, row))
        })
    }

    /// Puts the status at the end of the column `to`.
    pub(crate) fn move_status(&mut self, status: &StatusId, to: usize) {
        let Some((from, row)) = self.find(status) else {
            return;
        };
        if from == to || to >= self.columns.len() {
            return;
        }
        let moved = self.columns[from].statuses.remove(row);
        let target = &mut self.columns[to];
        // A column of one status starts with its name.
        if let [only] = target.statuses.as_slice() {
            target.name = only.name.clone();
            target.error = None;
        }
        target.statuses.push(moved);
        if self.columns[from].statuses.is_empty() {
            self.columns.remove(from);
        }
    }

    /// Puts the status in a column of its own, right after its own.
    pub(crate) fn separate(&mut self, status: &StatusId) {
        let Some((from, row)) = self.find(status) else {
            return;
        };
        if !self.columns[from].is_joined() {
            return;
        }
        let moved = self.columns[from].statuses.remove(row);
        self.columns.insert(
            from + 1,
            DraftColumn {
                name: moved.name.clone(),
                statuses: vec![moved],
                error: None,
                limit: String::new(),
                limit_error: false,
            },
        );
    }

    /// Puts the status one place higher in its column.
    pub(crate) fn raise(&mut self, status: &StatusId) {
        if let Some((column, row)) = self.find(status)
            && row > 0
        {
            self.columns[column].statuses.swap(row - 1, row);
        }
    }

    /// Types the name of the column that has the status.
    pub(crate) fn name(&mut self, status: &StatusId, name: String) {
        if let Some((column, _)) = self.find(status) {
            self.columns[column].name = name;
            self.columns[column].error = None;
        }
    }

    /// Types the limit of the column that has the status.
    pub(crate) fn limit(&mut self, status: &StatusId, limit: String) {
        if let Some((column, _)) = self.find(status) {
            self.columns[column].limit = limit;
            self.columns[column].limit_error = false;
        }
    }

    /// Flags the limits that are wrong; whether any is.
    pub(crate) fn flag_limits(&mut self) -> bool {
        let mut wrong = false;
        for column in &mut self.columns {
            column.limit_error = column.typed_limit().is_err();
            wrong |= column.limit_error;
        }
        wrong
    }

    /// The server refused a limit without saying which one.
    pub(crate) fn refuse_limits(&mut self) {
        for column in &mut self.columns {
            column.limit_error = !column.limit.trim().is_empty();
        }
    }

    /// Flags the names that are wrong; whether any is.
    pub(crate) fn flag_names(&mut self) -> bool {
        let mut wrong = false;
        for column in &mut self.columns {
            column.error = column
                .is_joined()
                .then(|| ColumnNameError::in_name(&column.name))
                .flatten();
            wrong |= column.error.is_some();
        }
        wrong
    }

    /// The server refused a name without saying which one.
    pub(crate) fn refuse_names(&mut self, error: ColumnNameError) {
        for column in &mut self.columns {
            if column.is_joined() {
                column.error = Some(error);
            }
        }
    }
}

/// The dialog that changes how the board works (E5-3, D100).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangingMode {
    pub(crate) to: BoardMode,
    /// `sprint_active`, until the sprints are read again.
    pub(crate) refused: bool,
    pub(crate) pending: Option<Ticket>,
}

impl ChangingMode {
    pub(crate) fn to_other_than(mode: BoardMode) -> Self {
        Self {
            to: match mode {
                BoardMode::Sprint => BoardMode::Kanban,
                BoardMode::Kanban => BoardMode::Sprint,
            },
            refused: false,
            pending: None,
        }
    }

    /// How the board would work.
    pub fn to(&self) -> BoardMode {
        self.to
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}

/// What is wrong with the title of a new issue, shown under its field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueTitleError {
    Missing,
    /// `issue_title_too_long`.
    TooLong,
}

/// What is wrong with the parent of a new issue, shown under its field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentError {
    /// A subtask without a parent (also `subtask_without_parent`).
    Missing,
    /// `parent_not_found`, `parent_not_epic`, `subtask_parent_not_allowed`
    /// or `epic_with_parent`: the issues are read again.
    NoLongerFits,
}

/// A notice inside the modal of a new issue (D44).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueFormNotice {
    /// `changed_meanwhile`: the board and the issues were read again.
    ChangedMeanwhile,
    /// `workflow_not_prepared`.
    Preparing,
    /// No answer: it may have been created; it is never sent again by
    /// itself, and the issues are read again.
    Unreachable,
    /// A code the modal has no words for, explained by its kind (E19-3).
    Failed(Failure),
}

/// The modal of a new issue (E4-1, D44).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewIssueForm {
    pub(crate) issue_type: IssueType,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) parent: Option<IssueId>,
    pub(crate) title_error: Option<IssueTitleError>,
    pub(crate) parent_error: Option<ParentError>,
    pub(crate) notice: Option<IssueFormNotice>,
    pub(crate) pending: Option<Ticket>,
}

impl NewIssueForm {
    pub(crate) fn new() -> Self {
        Self {
            issue_type: IssueType::Task,
            title: String::new(),
            description: String::new(),
            parent: None,
            title_error: None,
            parent_error: None,
            notice: None,
            pending: None,
        }
    }

    pub fn issue_type(&self) -> IssueType {
        self.issue_type
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn parent(&self) -> Option<&IssueId> {
        self.parent.as_ref()
    }

    pub fn title_error(&self) -> Option<IssueTitleError> {
        self.title_error
    }

    pub fn parent_error(&self) -> Option<ParentError> {
        self.parent_error
    }

    pub fn notice(&self) -> Option<IssueFormNotice> {
        self.notice
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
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

/// Which issues the board shows (E6-2, D55).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardScope {
    /// The issues of the active sprint, and the subtasks of those, when
    /// there is an active sprint; every issue otherwise.
    ActiveSprint,
    /// Every issue of the project, in a sprint or in the backlog.
    All,
}

/// Which issues the backlog view shows by their epic (E6-4, D95).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum EpicFilter {
    #[default]
    All,
    /// Only the children of this epic.
    Epic(IssueId),
    /// Only the issues without an epic.
    Without,
}

impl EpicFilter {
    /// Whether a row of the backlog view is seen with this choice.
    pub(crate) fn lets_through(&self, issue: &BoardIssue) -> bool {
        match self {
            Self::All => true,
            Self::Epic(epic) => issue.parent.as_ref() == Some(epic),
            Self::Without => issue.parent.is_none(),
        }
    }
}

/// An epic of the panel of the backlog view and how many of its children
/// are done (E6-4, D95).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicSummary<'a> {
    pub issue: &'a BoardIssue,
    pub progress: Progress,
}

/// The active sprint of the project, as the board shows it (E6-2, D55).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSprint {
    pub id: String,
    pub name: String,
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
    /// Reads of the workflow asked for because an issue was in a status the
    /// board did not have (D44): at most two in a row, never a loop.
    pub(crate) unknown_reads: u8,
    pub(crate) menu: Option<StatusId>,
    /// The status of the open menu of a column of several whose own menu is
    /// shown (D98).
    pub(crate) status_menu: Option<StatusId>,
    /// The «Board columns» window, while it is open (E5-5).
    pub(crate) arranging: Option<Arranging>,
    /// The dialog that changes the board mode, while it is open (E5-3).
    pub(crate) changing_mode: Option<ChangingMode>,
    pub(crate) adding: Option<NewStatus>,
    pub(crate) renaming: Option<Renaming>,
    pub(crate) removing: Option<Removing>,
    pub(crate) shown: Option<Shown>,
    pub(crate) notice: Option<BoardNotice>,
    /// A change was refused or left unsure and what the board shows may not
    /// be what the server has, until it is read again.
    pub(crate) out_of_date: bool,
    /// An issue is in a column the board could not read (D44). Kept apart
    /// from `out_of_date`: each cause is cleared by what answers it.
    pub(crate) unknown_column: bool,
    /// The change that got no answer, until the board is read again.
    pub(crate) unanswered: Option<WorkflowChange>,
    /// The issues of the project, by number (E4-1, D44).
    pub(crate) issues: Loadable<Vec<BoardIssue>>,
    pub(crate) issues_loading: Option<Ticket>,
    /// The modal of a new issue, while it is open.
    pub(crate) creating: Option<NewIssueForm>,
    /// The key of the issue just created, for its notice.
    pub(crate) created: Option<String>,
    /// The issue open in its panel (E4-2), if any.
    pub(crate) panel: Option<IssuePanel>,
    /// The card dropped whose move is on its way (E5-4, D54).
    pub(crate) card_move: Option<CardMove>,
    /// What the last card dropped answered, when it went back or may have
    /// moved.
    pub(crate) card_move_notice: Option<CardMoveNotice>,
    /// The card dropped that got no answer: once a read shows it where it
    /// was dropped, its notice goes (as with the columns, D39).
    pub(crate) unsure_move: Option<CardMove>,
    /// Every move of an issue of this project on its way, from this board,
    /// from a panel that was closed or from a page that was left (D54: one
    /// move at a time). Kept by `App` after every message.
    pub(crate) moves_on_their_way: Vec<Ticket>,
    /// A read of the issues arrived while a move was on its way: an answer
    /// that only changes the order cannot tell, by its revision, whether
    /// that read was older or newer (D54.7).
    pub(crate) read_while_moving: bool,
    /// Which issues the board shows (E6-2, D55).
    pub(crate) scope: BoardScope,
    /// The active sprints, once the sprints are read, the oldest first; with
    /// none, the board shows every issue. More than one only if the rules of
    /// the project allow it (E2-6).
    pub(crate) active_sprints: Vec<ActiveSprint>,
    /// The one of them chosen to be shown, if any.
    pub(crate) chosen_sprint: Option<String>,
    /// The planned and active sprints of the last list read (D52), with the
    /// ticket of that read; `None` until a list is read.
    pub(crate) open_sprints: Option<(Ticket, Vec<String>)>,
    /// The sprints known to be closed (D58): one that a list read had and a
    /// later one does not, or one that issues read before a list point to
    /// and that list does not have. Only their issues are left out: a
    /// sprint the list does not have yet, because it was created after the
    /// list was read, is not one of them. A closed sprint never opens again
    /// (D56), so none leaves this list.
    pub(crate) closed_sprints: Vec<String>,
    /// The ticket of the read of the issues on the board.
    pub(crate) issues_read: Option<Ticket>,
    /// A sprint closed whose unfinished issues the server moves an instant
    /// after answering (E6-3, D56), and how many reads already waited for
    /// it: while a read still shows one of them in it, the issues are read
    /// again after a wait.
    pub(crate) released: Option<(String, u8)>,
    /// The wait before that read.
    pub(crate) release_wait: Option<Ticket>,
    /// The epic chosen in the backlog view (E6-4, D95). Read it with
    /// [`Board::epic_filter`]: that epic may be gone.
    pub(crate) epic: EpicFilter,
}

impl Board {
    pub(crate) fn new() -> Self {
        Self {
            workflow: Loadable::Loading,
            loading: None,
            waiting: None,
            attempts: 0,
            retiring_reads: 0,
            unknown_reads: 0,
            menu: None,
            status_menu: None,
            arranging: None,
            changing_mode: None,
            adding: None,
            renaming: None,
            removing: None,
            shown: None,
            notice: None,
            out_of_date: false,
            unknown_column: false,
            unanswered: None,
            issues: Loadable::Loading,
            issues_loading: None,
            creating: None,
            created: None,
            panel: None,
            card_move: None,
            card_move_notice: None,
            unsure_move: None,
            moves_on_their_way: Vec::new(),
            read_while_moving: false,
            scope: BoardScope::ActiveSprint,
            active_sprints: Vec::new(),
            chosen_sprint: None,
            open_sprints: None,
            closed_sprints: Vec::new(),
            issues_read: None,
            released: None,
            release_wait: None,
            epic: EpicFilter::All,
        }
    }

    /// Whether an issue read is still unfinished in the sprint just closed
    /// (E6-3, D56), or in the version just released (E7-1, D84): its move has
    /// not been stored yet.
    pub(crate) fn awaits_release(&self, left: &str) -> bool {
        let Loadable::Loaded(workflow) = &self.workflow else {
            return false;
        };
        let done: Vec<&StatusId> = workflow
            .statuses
            .iter()
            .filter(|status| status.group == StatusGroup::Done)
            .map(|status| &status.id)
            .collect();
        self.issues().iter().any(|issue| {
            [&issue.sprint, &issue.version]
                .into_iter()
                .any(|place| place.as_deref() == Some(left))
                && !done.contains(&&issue.status)
        })
    }

    /// Which issues the board shows (E6-2, D55).
    pub fn scope(&self) -> BoardScope {
        self.scope
    }

    /// How the board works, once the workflow is read (E5-3, D100).
    pub fn mode(&self) -> Option<BoardMode> {
        self.workflow.loaded().map(|workflow| workflow.mode)
    }

    /// A continuous board knows no sprints (E5-3, D100).
    pub(crate) fn is_continuous(&self) -> bool {
        self.mode() == Some(BoardMode::Kanban)
    }

    /// The active sprint the board shows, if the sprints were read and there
    /// is one: the one chosen while it is active, or the first. None in a
    /// continuous board, even if one started at the very moment it became so
    /// (E5-3, D100).
    pub fn active_sprint(&self) -> Option<&ActiveSprint> {
        self.active_sprints()
            .iter()
            .find(|sprint| Some(&sprint.id) == self.chosen_sprint.as_ref())
            .or_else(|| self.active_sprints().first())
    }

    /// The active sprints of the project, to choose which one is shown.
    pub fn active_sprints(&self) -> &[ActiveSprint] {
        if self.is_continuous() {
            &[]
        } else {
            &self.active_sprints
        }
    }

    /// The dialog that changes the board mode, while it is open (E5-3).
    pub fn changing_mode(&self) -> Option<&ChangingMode> {
        self.changing_mode.as_ref()
    }

    /// The names of the active sprints that keep the board from becoming
    /// continuous, if that is what the dialog asks and there are any: they
    /// are closed first (D100). Empty while the server says there are and
    /// they are not read yet.
    pub fn blocking_sprints(&self) -> Option<Vec<&str>> {
        let changing = self.changing_mode.as_ref()?;
        let blocked = changing.to == BoardMode::Kanban
            && (changing.refused || !self.active_sprints.is_empty());
        blocked.then(|| {
            self.active_sprints
                .iter()
                .map(|sprint| sprint.name.as_str())
                .collect()
        })
    }

    /// Closes the dialog of the board mode, unless its change is on its way.
    pub(crate) fn leave_mode_dialog(&mut self) {
        if !self
            .changing_mode
            .as_ref()
            .is_some_and(ChangingMode::is_sending)
        {
            self.changing_mode = None;
        }
    }

    /// The subtasks of an issue, which are deleted with it (E2-6).
    pub(crate) fn subtasks_of(&self, issue: &IssueId) -> usize {
        self.issues()
            .iter()
            .filter(|other| is_subtask_of(other, issue))
            .count()
    }

    /// The sprint an issue is in (E6-2, D55): its own, or for a subtask, the
    /// one of its parent.
    pub fn sprint_of<'a>(&'a self, issue: &'a BoardIssue) -> Option<&'a str> {
        match (&issue.parent, issue.issue_type) {
            (Some(parent), IssueType::Subtask) => self
                .issues()
                .iter()
                .find(|candidate| candidate.id == *parent)
                .and_then(|parent| parent.sprint.as_deref()),
            _ => issue.sprint.as_deref(),
        }
    }

    /// The version an issue goes in (E7-1, D84): its own, or for a subtask,
    /// that of its parent.
    pub fn version_of<'a>(&'a self, issue: &'a BoardIssue) -> Option<&'a str> {
        match (&issue.parent, issue.issue_type) {
            (Some(parent), IssueType::Subtask) => self
                .issue(parent)
                .and_then(|parent| parent.version.as_deref()),
            _ => issue.version.as_deref(),
        }
    }

    /// Whether the issue has a version of its own (E7-1, D84): all but the
    /// subtasks.
    pub fn takes_version(issue: &BoardIssue) -> bool {
        issue.issue_type != IssueType::Subtask
    }

    /// Whether the issue takes a sprint of its own (E6-2, D55): a story, a
    /// task or a bug. An epic is in none, and a subtask is where its parent
    /// is.
    pub fn takes_sprint(issue: &BoardIssue) -> bool {
        matches!(
            issue.issue_type,
            IssueType::Story | IssueType::Task | IssueType::Bug
        )
    }

    /// Whether the board shows the issue in its column (E6-2, D55): with an
    /// active sprint and its scope, only the issues of that sprint. In any
    /// scope, never the issues of a closed sprint, nor their subtasks, as in
    /// the backlog (D57.2, D58).
    pub fn shows(&self, issue: &BoardIssue) -> bool {
        if self.in_closed_sprint(issue) {
            return false;
        }
        match (self.scope, self.active_sprint()) {
            (BoardScope::ActiveSprint, Some(active)) => {
                self.sprint_of(issue) == Some(active.id.as_str())
            }
            _ => true,
        }
    }

    /// Whether the issue is in a sprint known to be closed (D58), itself or,
    /// for a subtask, through its parent. While no list was read, none is.
    pub(crate) fn in_closed_sprint(&self, issue: &BoardIssue) -> bool {
        self.sprint_of(issue)
            .is_some_and(|sprint| self.is_closed(sprint))
    }

    /// Whether the sprint is known to be closed (D58).
    pub(crate) fn is_closed(&self, sprint: &str) -> bool {
        self.closed_sprints.iter().any(|closed| closed == sprint)
    }

    /// The sprints the issues read are in, themselves or through their
    /// parent, that the last list read does not have and are not known to
    /// be closed.
    fn unlisted_sprints(&self) -> Vec<String> {
        let Some((_, open)) = &self.open_sprints else {
            return Vec::new();
        };
        let mut unlisted: Vec<String> = Vec::new();
        for issue in self.issues() {
            if let Some(sprint) = self.sprint_of(issue)
                && !open.iter().any(|id| id == sprint)
                && !self.is_closed(sprint)
                && !unlisted.iter().any(|id| id == sprint)
            {
                unlisted.push(sprint.to_owned());
            }
        }
        unlisted
    }

    /// Records the sprints as closed; returns the ones that were not yet.
    fn mark_closed(&mut self, sprints: Vec<String>) -> Vec<String> {
        let mut new = Vec::new();
        for sprint in sprints {
            if !self.is_closed(&sprint) {
                self.closed_sprints.push(sprint.clone());
                new.push(sprint);
            }
        }
        new
    }

    /// A list of sprints read with `ticket` (D52, D58). A sprint the
    /// previous list had and this one does not was closed; so is one the
    /// issues point to and this list, asked for after them, does not have.
    /// Returns the sprints found closed now.
    pub(crate) fn sprints_read(&mut self, ticket: Ticket, open: Vec<String>) -> Vec<String> {
        let mut closed: Vec<String> = match &self.open_sprints {
            Some((_, before)) => before
                .iter()
                .filter(|sprint| !open.contains(sprint))
                .cloned()
                .collect(),
            None => Vec::new(),
        };
        let after_issues = self.issues_read.is_some_and(|issues| ticket > issues);
        self.open_sprints = Some((ticket, open));
        if after_issues {
            closed.extend(self.unlisted_sprints());
        }
        self.mark_closed(closed)
    }

    /// The issues read with `ticket` are on the board (D58). Returns whether
    /// they point to a sprint the list does not have and that is not known
    /// to be closed: it may have been created after the list was read, so
    /// the list must be read again before leaving its issues out.
    pub(crate) fn issues_read_with(&mut self, ticket: Ticket) -> bool {
        self.issues_read = Some(ticket);
        let unlisted = self.unlisted_sprints();
        if unlisted.is_empty() {
            return false;
        }
        let list_is_newer = self
            .open_sprints
            .as_ref()
            .is_some_and(|(read, _)| *read > ticket);
        if list_is_newer {
            self.mark_closed(unlisted);
            false
        } else {
            true
        }
    }

    pub fn workflow(&self) -> &Loadable<Workflow> {
        &self.workflow
    }

    /// The issues of the project, by number; none until they are loaded.
    pub fn issues(&self) -> &[BoardIssue] {
        match &self.issues {
            Loadable::Loaded(issues) => issues,
            _ => &[],
        }
    }

    /// The cards of the column that has `status`: the issues in any of its
    /// statuses, by rank, then by number (D54, D98). A card dropped whose
    /// move is on its way is drawn where it was dropped (E5-4): the issues
    /// loaded are left as they are, so a read arriving meanwhile does not
    /// undo it, and a move refused sends it back by itself.
    pub fn issues_in(&self, status: &StatusId) -> Vec<&BoardIssue> {
        // A row dropped in the backlog view keeps its status, and its place
        // in its column comes with the answer (E6-4, D57).
        let dropped = self
            .card_move
            .as_ref()
            .filter(|dropped| !dropped.in_backlog);
        let Some(column) = self.column(status) else {
            return Vec::new();
        };
        let mut cards: Vec<&BoardIssue> = self
            .issues()
            .iter()
            .filter(|issue| column.holds(&issue.status))
            .filter(|issue| self.shows(issue))
            .filter(|issue| dropped.is_none_or(|dropped| dropped.issue != issue.id))
            .collect();
        cards.sort_by(|a, b| a.rank.cmp(&b.rank).then(a.number.cmp(&b.number)));
        if let Some(dropped) = dropped
            && column.holds(&dropped.to)
            && let Some(issue) = self.issue(&dropped.issue)
        {
            let at = Self::landing(&cards, issue, &dropped.placement);
            cards.insert(at, issue);
        }
        cards
    }

    /// Where a card dropped lands among the other cards of its column: next
    /// to its neighbour, or by its rank when it keeps it.
    fn landing(cards: &[&BoardIssue], issue: &BoardIssue, placement: &Placement) -> usize {
        let next_to = |neighbour: &IssueId| cards.iter().position(|card| card.id == *neighbour);
        let by_rank = || {
            cards
                .iter()
                .position(|card| (&card.rank, card.number) > (&issue.rank, issue.number))
                .unwrap_or(cards.len())
        };
        match placement {
            Placement::After(neighbour) => next_to(neighbour).map_or_else(by_rank, |at| at + 1),
            Placement::Before(neighbour) => next_to(neighbour).unwrap_or_else(by_rank),
            Placement::Keep => by_rank(),
        }
    }

    /// Where a card dropped in the gap `gap` of the column of `to` lands
    /// (E5-4, D54), and in which status (D98): its own inside its column,
    /// else the first one of the column not being removed. The gaps are
    /// counted among the cards of that column without the one dragged. A
    /// column without other cards keeps its rank; the first gap is above the
    /// first card; any other one is right below the card above it. `None`
    /// when the card would stay where it is.
    pub(crate) fn placement(
        &self,
        issue: &IssueId,
        to: &StatusId,
        gap: usize,
    ) -> Option<(StatusId, Placement)> {
        let card = self.issue(issue)?;
        let column = self.column(to)?;
        let own = column.holds(&card.status);
        let status = if own {
            card.status.clone()
        } else {
            column.landing()?.id.clone()
        };
        let cards = self.issues_in(to);
        let others: Vec<&BoardIssue> = cards
            .iter()
            .copied()
            .filter(|other| other.id != *issue)
            .collect();
        let gap = gap.min(others.len());
        let stays = own && cards.iter().position(|other| other.id == *issue) == Some(gap);
        if stays {
            return None;
        }
        let placement = match gap.checked_sub(1) {
            _ if others.is_empty() => Placement::Keep,
            None => Placement::Before(others.first()?.id.clone()),
            Some(above) => Placement::After(others.get(above)?.id.clone()),
        };
        Some((status, placement))
    }

    /// The status of the neighbour of `placement`, when it is not `to`: the
    /// server looks for it there (D98).
    pub(crate) fn neighbour_status(
        &self,
        placement: &Placement,
        to: &StatusId,
    ) -> Option<StatusId> {
        let (Placement::After(neighbour) | Placement::Before(neighbour)) = placement else {
            return None;
        };
        let status = &self.issue(neighbour)?.status;
        (status != to).then(|| status.clone())
    }

    /// The card right above or below the issue in its column, for «Subir»
    /// and «Bajar» (E5-4, D54).
    pub(crate) fn neighbour(&self, issue: &IssueId, below: bool) -> Option<&BoardIssue> {
        let status = &self.issue(issue)?.status;
        let cards = self.issues_in(status);
        let at = cards.iter().position(|card| card.id == *issue)?;
        let other = if below {
            at.checked_add(1)?
        } else {
            at.checked_sub(1)?
        };
        cards.get(other).copied()
    }

    /// Whether a card may start being dragged (E5-4, D54): the issues are
    /// loaded and no move is on its way. Whether the person may write is up
    /// to the page.
    pub(crate) fn may_move_cards(&self) -> bool {
        matches!(self.issues, Loadable::Loaded(_)) && !self.is_moving_an_issue()
    }

    /// Whether a move of an issue of this project is on its way (D54: one
    /// at a time), from this board, from a panel or from a page left.
    pub fn is_moving_an_issue(&self) -> bool {
        !self.moves_on_their_way.is_empty()
            || self.card_move.is_some()
            || self.panel.as_ref().is_some_and(IssuePanel::is_moving)
    }

    /// Whether the issues read show the card where it was dropped: next to
    /// its neighbour, or in its column when it kept its rank.
    pub(crate) fn shows_dropped(&self, dropped: &CardMove) -> bool {
        if dropped.in_backlog {
            return self.backlog_shows_dropped(dropped);
        }
        if self
            .issue(&dropped.issue)
            .is_none_or(|issue| issue.status != dropped.to)
        {
            return false;
        }
        let cards = self.issues_in(&dropped.to);
        let Some(at) = cards.iter().position(|card| card.id == dropped.issue) else {
            return false;
        };
        match &dropped.placement {
            Placement::Keep => true,
            Placement::After(neighbour) => at
                .checked_sub(1)
                .and_then(|above| cards.get(above))
                .is_some_and(|above| above.id == *neighbour),
            Placement::Before(neighbour) => at
                .checked_add(1)
                .and_then(|below| cards.get(below))
                .is_some_and(|below| below.id == *neighbour),
        }
    }

    /// Whether the backlog view lists the issue (E6-4, D57): stories, tasks
    /// and bugs. Epics have their own panel (D95), and a subtask is where
    /// its parent is.
    pub fn listed_in_backlog(issue: &BoardIssue) -> bool {
        !matches!(issue.issue_type, IssueType::Epic | IssueType::Subtask)
    }

    /// The rows of a section of the backlog view that its epic lets through
    /// (E6-4, D57, D95), in the order of the section.
    pub fn backlog_issues(&self, sprint: Option<&str>) -> Vec<&BoardIssue> {
        let mut rows = self.section_rows(sprint);
        let epic = self.epic_filter();
        rows.retain(|issue| epic.lets_through(issue));
        rows
    }

    /// Whether a row goes in the section of `sprint`. A continuous board has
    /// a single one, with every issue that is not in a closed sprint (E5-3,
    /// D100).
    fn in_section(&self, issue: &BoardIssue, sprint: Option<&str>) -> bool {
        if !Self::listed_in_backlog(issue) {
            false
        } else if self.is_continuous() {
            sprint.is_none() && !self.in_closed_sprint(issue)
        } else {
            issue.sprint.as_deref() == sprint
        }
    }

    /// The section of the backlog view a row is in.
    fn section_of<'a>(&self, issue: &'a BoardIssue) -> Option<&'a str> {
        issue.sprint.as_deref().filter(|_| !self.is_continuous())
    }

    /// Every row of a section of the backlog view (E6-4, D57): the stories,
    /// tasks and bugs in `sprint`, or in none for the backlog, by rank and
    /// then by number, as the columns (D54). A row dropped whose order is
    /// on its way is drawn where it was dropped.
    fn section_rows(&self, sprint: Option<&str>) -> Vec<&BoardIssue> {
        let dropped = self.card_move.as_ref().filter(|dropped| dropped.in_backlog);
        let mut rows: Vec<&BoardIssue> = self
            .issues()
            .iter()
            .filter(|issue| self.in_section(issue, sprint))
            .filter(|issue| dropped.is_none_or(|dropped| dropped.issue != issue.id))
            .collect();
        rows.sort_by(|a, b| a.rank.cmp(&b.rank).then(a.number.cmp(&b.number)));
        if let Some(dropped) = dropped
            && let Some(issue) = self.issue(&dropped.issue)
            && self.in_section(issue, sprint)
        {
            let at = Self::landing(&rows, issue, &dropped.placement);
            rows.insert(at, issue);
        }
        rows
    }

    /// The epic chosen in the backlog view (E6-4, D95), or all of them once
    /// the one chosen is no longer there.
    pub fn epic_filter(&self) -> &EpicFilter {
        match &self.epic {
            EpicFilter::Epic(epic)
                if self
                    .issue(epic)
                    .is_none_or(|issue| issue.issue_type != IssueType::Epic) =>
            {
                &EpicFilter::All
            }
            chosen => chosen,
        }
    }

    /// The epics of the panel of the backlog view (E6-4, D95), by rank and
    /// then by number. One that is done with nothing left to do below it is
    /// left out, unless it is the one chosen.
    pub fn epics(&self) -> Vec<EpicSummary<'_>> {
        let mut progress: HashMap<&IssueId, Progress> = HashMap::new();
        for issue in self.issues() {
            if let Some(parent) = &issue.parent {
                let progress = progress.entry(parent).or_default();
                progress.total += 1;
                progress.done += usize::from(self.is_done(issue));
            }
        }
        let chosen = self.epic_filter();
        let mut epics: Vec<EpicSummary<'_>> = self
            .issues()
            .iter()
            .filter(|issue| issue.issue_type == IssueType::Epic)
            .map(|issue| EpicSummary {
                issue,
                progress: progress.get(&issue.id).copied().unwrap_or_default(),
            })
            .filter(|epic| {
                !self.is_done(epic.issue)
                    || epic.progress.done < epic.progress.total
                    || matches!(chosen, EpicFilter::Epic(chosen) if *chosen == epic.issue.id)
            })
            .collect();
        epics.sort_by(|a, b| {
            let (a, b) = (a.issue, b.issue);
            a.rank.cmp(&b.rank).then(a.number.cmp(&b.number))
        });
        epics
    }

    /// Where a row dropped in the gap `gap` of its own section lands (E6-4,
    /// D57), counted among the rows of that section without the one
    /// dragged: the first gap is above the first row, any other one right
    /// below the row above it. `None` when it would stay where it is, or
    /// has no other row to be placed next to.
    pub(crate) fn backlog_placement(&self, issue: &IssueId, gap: usize) -> Option<Placement> {
        let row = self.issue(issue)?;
        if !Self::listed_in_backlog(row) {
            return None;
        }
        let rows = self.backlog_issues(self.section_of(row));
        let others: Vec<&BoardIssue> = rows
            .iter()
            .copied()
            .filter(|other| other.id != *issue)
            .collect();
        let gap = gap.min(others.len());
        if others.is_empty() || rows.iter().position(|other| other.id == *issue) == Some(gap) {
            return None;
        }
        match gap.checked_sub(1) {
            None => others
                .first()
                .map(|below| Placement::Before(below.id.clone())),
            Some(above) => others
                .get(above)
                .map(|above| Placement::After(above.id.clone())),
        }
    }

    /// The row right above or below the issue in its section of the
    /// backlog view, for its «Subir» and «Bajar» (E6-4, D57).
    pub(crate) fn backlog_neighbour(&self, issue: &IssueId, below: bool) -> Option<&BoardIssue> {
        let row = self.issue(issue)?;
        if !Self::listed_in_backlog(row) {
            return None;
        }
        let rows = self.backlog_issues(self.section_of(row));
        let at = rows.iter().position(|other| other.id == *issue)?;
        let other = if below {
            at.checked_add(1)?
        } else {
            at.checked_sub(1)?
        };
        rows.get(other).copied()
    }

    /// Whether the issues read show the row where it was dropped in the
    /// backlog view: in its section, next to its neighbour.
    fn backlog_shows_dropped(&self, dropped: &CardMove) -> bool {
        let Some(issue) = self.issue(&dropped.issue) else {
            return false;
        };
        // Every row, whichever epic is chosen now: the server placed it
        // right next to its neighbour.
        let rows = self.section_rows(self.section_of(issue));
        let Some(at) = rows.iter().position(|row| row.id == dropped.issue) else {
            return false;
        };
        match &dropped.placement {
            Placement::Keep => true,
            Placement::After(neighbour) => at
                .checked_sub(1)
                .and_then(|above| rows.get(above))
                .is_some_and(|above| above.id == *neighbour),
            Placement::Before(neighbour) => at
                .checked_add(1)
                .and_then(|below| rows.get(below))
                .is_some_and(|below| below.id == *neighbour),
        }
    }

    /// The key of the parent of an issue, if it has one on the board.
    pub fn parent_key(&self, issue: &BoardIssue) -> Option<&str> {
        let parent = issue.parent.as_ref()?;
        self.issues()
            .iter()
            .find(|candidate| candidate.id == *parent)
            .map(|candidate| candidate.key.as_str())
    }

    /// The issues could not be loaded: «Volver a intentar» asks for them.
    pub fn issues_failed(&self) -> bool {
        self.issues == Loadable::Failed && self.issues_loading.is_none()
    }

    /// Whether the issues of the project were read.
    pub fn has_issues_read(&self) -> bool {
        self.issues.loaded().is_some()
    }

    /// Whether the workflow or the issues could not be read, and nothing is
    /// reading them again.
    pub(crate) fn gave_up_reading(&self) -> bool {
        (self.workflow == Loadable::Failed && self.loading.is_none())
            || self.notice == Some(BoardNotice::Preparing { gave_up: true })
            || self.issues_failed()
    }

    /// The issues a new one of `issue_type` may hang from (D40, D44). A
    /// subtask is where its parent is (D55), so one in a closed sprint is
    /// not offered: the subtask would never be seen on the board (D58).
    pub fn parent_options(&self, issue_type: IssueType) -> Vec<&BoardIssue> {
        self.parent_options_keeping(issue_type, None)
    }

    /// As [`Board::parent_options`], keeping `current`, the parent an issue
    /// already has, so its form never drops it without being asked.
    pub fn parent_options_keeping(
        &self,
        issue_type: IssueType,
        current: Option<&IssueId>,
    ) -> Vec<&BoardIssue> {
        self.issues()
            .iter()
            .filter(|issue| issue_type.may_hang_from(issue.issue_type))
            .filter(|issue| {
                issue_type != IssueType::Subtask
                    || !self.in_closed_sprint(issue)
                    || current == Some(&issue.id)
            })
            .collect()
    }

    /// Whether the issue is done: its status is of that group.
    pub fn is_done(&self, issue: &BoardIssue) -> bool {
        self.status(&issue.status)
            .is_some_and(|status| status.group == StatusGroup::Done)
    }

    /// The issues that must be done before this one and are not yet (E4-9,
    /// D78); none if this one is done already.
    pub fn waits_for(&self, issue: &BoardIssue) -> Vec<&BoardIssue> {
        if issue.blocked_by.is_empty() || self.is_done(issue) {
            return Vec::new();
        }
        self.issues()
            .iter()
            .filter(|other| issue.blocked_by.contains(&other.id) && !self.is_done(other))
            .collect()
    }

    /// The issues that wait for this one (E4-9, D78): none once it is done.
    pub fn blocks(&self, issue: &BoardIssue) -> Vec<&BoardIssue> {
        if self.is_done(issue) {
            return Vec::new();
        }
        self.issues()
            .iter()
            .filter(|other| other.blocked_by.contains(&issue.id) && !self.is_done(other))
            .collect()
    }

    /// The issues still to be done that may block this one, besides the
    /// ones in `chosen` (E4-9, D78): not itself, nor those that wait for it
    /// directly or through others.
    pub fn blocker_options(&self, issue: &IssueId, chosen: &[IssueId]) -> Vec<&BoardIssue> {
        let mut waiting: HashSet<&IssueId> = HashSet::from([issue]);
        let mut next = vec![issue];
        while let Some(blocker) = next.pop() {
            for other in self.issues() {
                if other.blocked_by.contains(blocker) && waiting.insert(&other.id) {
                    next.push(&other.id);
                }
            }
        }
        self.issues()
            .iter()
            .filter(|other| !waiting.contains(&other.id) && !chosen.contains(&other.id))
            .filter(|other| !self.is_done(other) && !self.in_closed_sprint(other))
            .collect()
    }

    /// The modal of a new issue, while it is open.
    pub fn creating(&self) -> Option<&NewIssueForm> {
        self.creating.as_ref()
    }

    /// The key of the issue just created.
    pub fn created(&self) -> Option<&str> {
        self.created.as_deref()
    }

    /// The issue open in its panel (E4-2).
    pub fn panel(&self) -> Option<&IssuePanel> {
        self.panel.as_ref()
    }

    /// The issue of the project with that identifier, while it is on the
    /// board.
    pub fn issue(&self, id: &IssueId) -> Option<&BoardIssue> {
        self.issues().iter().find(|issue| issue.id == *id)
    }

    /// The statuses of the workflow, in the order of the board; none until
    /// it is loaded.
    pub fn statuses(&self) -> &[BoardStatus] {
        match &self.workflow {
            Loadable::Loaded(workflow) => &workflow.statuses,
            _ => &[],
        }
    }

    pub fn status(&self, status: &StatusId) -> Option<&BoardStatus> {
        self.statuses().iter().find(|held| held.id == *status)
    }

    /// The columns of the board, from left to right (D98).
    pub fn columns(&self) -> Vec<Column<'_>> {
        let Loadable::Loaded(workflow) = &self.workflow else {
            return Vec::new();
        };
        workflow
            .columns
            .iter()
            .filter_map(|column| {
                let statuses: Vec<&BoardStatus> = column
                    .statuses
                    .iter()
                    .filter_map(|id| self.status(id))
                    .collect();
                Some(Column {
                    name: &column.name,
                    first: statuses.first().copied()?,
                    statuses,
                    limit: column.wip_limit,
                })
            })
            .collect()
    }

    /// The column that has `status`.
    pub fn column(&self, status: &StatusId) -> Option<Column<'_>> {
        self.columns()
            .into_iter()
            .find(|column| column.holds(status))
    }

    pub fn is_default_done(&self, status: &StatusId) -> bool {
        matches!(&self.workflow, Loadable::Loaded(workflow) if workflow.default_done == *status)
    }

    /// The statuses an issue may move to from its panel (E4-3): every one,
    /// in order, but the ones being removed (D42, D47).
    pub fn status_options(&self) -> Vec<&BoardStatus> {
        self.statuses()
            .iter()
            .filter(|status| !status.retiring)
            .collect()
    }

    /// The status a card says it is in: only in a column of several (D98).
    /// A card dropped says the one it is going to.
    pub fn card_status<'a>(&'a self, issue: &'a BoardIssue) -> Option<&'a BoardStatus> {
        let status = self
            .card_move
            .as_ref()
            .filter(|dropped| !dropped.in_backlog && dropped.issue == issue.id)
            .map_or(&issue.status, |dropped| &dropped.to);
        self.column(status)
            .filter(Column::is_joined)
            .and_then(|_| self.status(status))
    }

    /// The status is being removed (D42): it only offers to end that.
    pub fn is_retiring(&self, status: &StatusId) -> bool {
        self.status(status).is_some_and(|status| status.retiring)
    }

    /// A status there that is not being removed.
    fn settled(&self, status: &StatusId) -> bool {
        self.status(status).is_some_and(|status| !status.retiring)
    }

    /// Whether any status is being removed.
    pub(crate) fn has_retiring(&self) -> bool {
        self.statuses().iter().any(|status| status.retiring)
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
            .is_some_and(|status| self.status(status).is_none())
        {
            self.menu = None;
        }
        // The board already works as the dialog asks.
        if self
            .changing_mode
            .as_ref()
            .is_some_and(|changing| self.mode() == Some(changing.to))
        {
            self.leave_mode_dialog();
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

    /// A column being removed, all of its statuses, keeps its place: it has
    /// no handle (D42, D98).
    pub fn can_drag(&self, status: &StatusId) -> bool {
        self.column(status)
            .is_some_and(|column| !column.is_retiring())
    }

    /// «Terminar de quitar» on a column being removed (D42).
    pub fn can_finish_removal(&self, status: &StatusId) -> bool {
        self.is_retiring(status)
    }

    /// Where the column of `status` is, from the left.
    fn position(&self, status: &StatusId) -> Option<usize> {
        self.columns()
            .iter()
            .position(|column| column.holds(status))
    }

    pub fn can_move_left(&self, status: &StatusId) -> bool {
        self.can_drag(status) && self.position(status).is_some_and(|index| index > 0)
    }

    pub fn can_move_right(&self, status: &StatusId) -> bool {
        self.can_drag(status)
            && self
                .position(status)
                .is_some_and(|index| index + 1 < self.columns().len())
    }

    /// Only a column of the done group that is not the default done one
    /// offers to become it.
    pub fn offers_default_done(&self, status: &StatusId) -> bool {
        self.status(status)
            .is_some_and(|status| status.group == StatusGroup::Done && !status.retiring)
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

    /// The status whose menu is shown in the open menu of its column, when
    /// that column has several (D98).
    pub fn status_menu(&self) -> Option<&StatusId> {
        let column = self.column(self.menu.as_ref()?)?;
        self.status_menu
            .as_ref()
            .filter(|status| column.holds(status))
    }

    /// The «Board columns» window, while it is open (E5-5).
    pub fn arranging(&self) -> Option<&Arranging> {
        self.arranging.as_ref()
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

    /// Whether the status being removed shares its column, which then
    /// stays (D98).
    pub fn removes_from_joined_column(&self) -> bool {
        self.removing()
            .and_then(|removing| self.column(&removing.status))
            .is_some_and(|column| column.is_joined())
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
            || ((self.out_of_date || self.unknown_column)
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
            || ((self.out_of_date || self.unknown_column)
                && matches!(self.workflow, Loadable::Loaded(_)))
            || self.is_sending()
    }

    /// A change is on its way, or a read of the board: an automatic read
    /// waits for it (D42). A board out of date with nothing on its way is
    /// read again.
    pub(crate) fn is_busy(&self) -> bool {
        self.loading.is_some() || self.is_sending()
    }

    /// The board could not show the column of an issue: it is out of date
    /// until a read shows it, and «Reintentar» asks for it (D44).
    /// A notice already shown for another reason the board is out of date
    /// stays: its «Reintentar» reads the board, which answers both.
    pub(crate) fn mark_unknown_column(&mut self) {
        self.unknown_column = true;
        if !self.out_of_date {
            self.notice = Some(BoardNotice::UnknownColumn);
        }
    }

    /// No issue is in an unknown column any more: only what that cause set
    /// goes; another reason to be out of date keeps the board waiting.
    pub(crate) fn clear_unknown_column(&mut self) {
        self.unknown_column = false;
        if self.notice == Some(BoardNotice::UnknownColumn) {
            self.notice = None;
        }
    }

    /// An issue is in a status that is not among the columns (D44).
    pub(crate) fn has_unknown_statuses(&self) -> bool {
        matches!(self.workflow, Loadable::Loaded(_))
            && self
                .issues()
                .iter()
                .any(|issue| self.status(&issue.status).is_none())
    }

    /// A card may be dropped in a column with a status that is not being
    /// removed, not even one of its own cards otherwise (E5-4, D54, D98);
    /// its cards may be dragged out.
    pub fn can_drop_in(&self, status: &StatusId) -> bool {
        self.column(status)
            .is_some_and(|column| !column.is_retiring())
    }

    /// The card dropped whose move is on its way, to draw it as waiting.
    pub fn moving_card(&self) -> Option<&IssueId> {
        self.card_move.as_ref().map(|dropped| &dropped.issue)
    }

    /// What the last card dropped answered, when it went back or may have
    /// moved (E5-4).
    pub fn card_move_notice(&self) -> Option<CardMoveNotice> {
        self.card_move_notice
    }

    pub(crate) fn is_sending(&self) -> bool {
        self.shown.is_some()
            || self.adding.as_ref().is_some_and(NewStatus::is_sending)
            || self.renaming.as_ref().is_some_and(Renaming::is_sending)
            || self.removing.as_ref().is_some_and(Removing::is_sending)
            || self.arranging.as_ref().is_some_and(Arranging::is_sending)
            || self
                .changing_mode
                .as_ref()
                .is_some_and(ChangingMode::is_sending)
    }
}

/// A card dropped on the board whose move is on its way (E5-4, D54): it is
/// drawn where it was dropped until the server answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardMove {
    pub(crate) ticket: Ticket,
    pub(crate) issue: IssueId,
    pub(crate) to: StatusId,
    pub(crate) placement: Placement,
    /// Dropped in the backlog view (E6-4, D57): it keeps its status and
    /// lands next to an issue of its own section, not of its column.
    pub(crate) in_backlog: bool,
}

/// A notice above the board about the last card dropped (E5-4, D54): the
/// card went back to where it was, or it may have moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardMoveNotice {
    /// `changed_meanwhile`: someone moved it, or its neighbour, meanwhile;
    /// the issues were read again.
    ChangedMeanwhile,
    /// `status_retiring` or `status_not_found`: the column is being removed
    /// or is gone; the board was read again.
    StatusGone,
    /// `rank_exhausted`: no room left in that gap; the issues were read
    /// again.
    RankExhausted,
    /// No answer: it may have moved; the issues were read again. It goes
    /// once a read shows the card where it was dropped.
    Unreachable,
    /// An answer that could not be read: it may have moved too, and goes
    /// the same way.
    OutcomeUnknown,
    /// `not_allowed`: the role changed; the project was asked for again.
    NotAllowed,
    /// `issue_not_found`: the issue was deleted meanwhile; the issues were
    /// read again.
    IssueGone,
    /// Any other refusal, explained by its kind (E19-3): the card went
    /// back.
    Failed(Failure),
}

/// The field of an edited issue that an error is about (E4-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditField {
    Title,
    Parent,
    Assignee,
    Points,
    Labels,
    Dates,
    /// The sprint (E6-2, D55).
    Sprint,
    /// The version (E7-1, D84).
    Version,
    /// What must be done before (E4-9, D78).
    Blockers,
}

/// What is wrong with the edit of an issue (E4-2), shown under its field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueEditError {
    /// The title is empty; the interface checks it without asking.
    TitleMissing,
    /// `issue_title_too_long`.
    TitleTooLong,
    /// A subtask without a parent; the interface checks it without asking.
    ParentMissing,
    /// `parent_not_found`, `parent_not_epic`, `subtask_parent_not_allowed`
    /// or `epic_with_parent`: the issues are read again.
    ParentNoLongerFits,
    /// `assignee_not_allowed`: that account may not write in the project.
    AssigneeNotAllowed,
    /// `epic_with_points`.
    EpicWithPoints,
    /// The points are not a whole number.
    PointsInvalid,
    LabelEmpty,
    LabelTooLong,
    TooManyLabels,
    LabelRepeated,
    LabelInvalidCharacter,
    StartAfterDue,
    InvalidDate,
    /// `sprint_not_found` or `sprint_closed` (E6-2, D55): the sprint is no
    /// longer one an issue may go to; the sprints are read again.
    SprintUnavailable,
    /// `epic_with_sprint` or `subtask_with_sprint`: the issue does not take
    /// a sprint of its own.
    SprintNotAllowed,
    /// `version_not_found` or `version_released` (E7-1, D84): the version
    /// takes no issues; the versions are read again.
    VersionUnavailable,
    /// `subtask_with_version`: it goes in that of its parent.
    VersionNotAllowed,
    /// `blocker_not_found` (E4-9, D78): one of them was deleted; the issues
    /// are read again.
    BlockerGone,
    /// `blocked_in_circle` or `blocked_by_itself`: one of them already waits
    /// for this issue; the issues are read again.
    BlockedInCircle,
    /// `too_many_blockers`.
    TooManyBlockers,
}

impl IssueEditError {
    pub fn field(self) -> EditField {
        match self {
            Self::TitleMissing | Self::TitleTooLong => EditField::Title,
            Self::ParentMissing | Self::ParentNoLongerFits => EditField::Parent,
            Self::AssigneeNotAllowed => EditField::Assignee,
            Self::EpicWithPoints | Self::PointsInvalid => EditField::Points,
            Self::LabelEmpty
            | Self::LabelTooLong
            | Self::TooManyLabels
            | Self::LabelRepeated
            | Self::LabelInvalidCharacter => EditField::Labels,
            Self::StartAfterDue | Self::InvalidDate => EditField::Dates,
            Self::SprintUnavailable | Self::SprintNotAllowed => EditField::Sprint,
            Self::VersionUnavailable | Self::VersionNotAllowed => EditField::Version,
            Self::BlockerGone | Self::BlockedInCircle | Self::TooManyBlockers => {
                EditField::Blockers
            }
        }
    }

    /// The error of a code of the API, if it is one of this form.
    pub(crate) fn of(code: Option<&str>) -> Option<Self> {
        match code {
            Some("issue_title_missing") => Some(Self::TitleMissing),
            Some("issue_title_too_long") => Some(Self::TitleTooLong),
            Some("subtask_without_parent") => Some(Self::ParentMissing),
            Some(
                "parent_not_found"
                | "parent_not_epic"
                | "subtask_parent_not_allowed"
                | "epic_with_parent",
            ) => Some(Self::ParentNoLongerFits),
            Some("assignee_not_allowed") => Some(Self::AssigneeNotAllowed),
            // The issue is an epic: it cannot have points, whatever was
            // typed.
            Some("epic_with_points") => Some(Self::EpicWithPoints),
            Some("label_empty") => Some(Self::LabelEmpty),
            Some("label_too_long") => Some(Self::LabelTooLong),
            Some("too_many_labels") => Some(Self::TooManyLabels),
            Some("label_repeated") => Some(Self::LabelRepeated),
            Some("label_invalid_character") => Some(Self::LabelInvalidCharacter),
            Some("start_after_due") => Some(Self::StartAfterDue),
            Some("invalid_date") => Some(Self::InvalidDate),
            Some("sprint_not_found" | "sprint_closed") => Some(Self::SprintUnavailable),
            Some("epic_with_sprint" | "subtask_with_sprint") => Some(Self::SprintNotAllowed),
            Some("version_not_found" | "version_released") => Some(Self::VersionUnavailable),
            Some("subtask_with_version") => Some(Self::VersionNotAllowed),
            Some("blocker_not_found") => Some(Self::BlockerGone),
            Some("blocked_in_circle" | "blocked_by_itself") => Some(Self::BlockedInCircle),
            Some("too_many_blockers") => Some(Self::TooManyBlockers),
            _ => None,
        }
    }
}

/// A notice in the panel of an issue, above its form (E4-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueEditNotice {
    /// `changed_meanwhile`: the issues were read again; try again.
    ChangedMeanwhile,
    /// `not_allowed`: the role changed, and the project is asked for again.
    NotAllowed,
    /// No answer: it may have been saved.
    Unreachable,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// The edit form of an issue (E4-2): the values as they are typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueEditForm {
    /// The revision of the issue when the form opened: the edit is made
    /// from it, whatever a later read of the issues says (E4-2). It only
    /// moves when the form is reconciled after `changed_meanwhile`.
    pub(crate) revision: u64,
    /// The issue the form was made from, to tell what was typed from what
    /// was left as it was.
    pub(crate) opened: Box<BoardIssue>,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) assignee: Option<AccountId>,
    pub(crate) priority: Option<Priority>,
    pub(crate) points: String,
    pub(crate) parent: Option<IssueId>,
    /// Comma-separated, as the field is typed.
    pub(crate) labels: String,
    /// `YYYY-MM-DD`.
    pub(crate) start_date: String,
    /// `YYYY-MM-DD`.
    pub(crate) due_date: String,
    /// The sprint chosen (E6-2, D55); none is the backlog.
    pub(crate) sprint: Option<String>,
    /// The version chosen (E7-1, D84), if any.
    pub(crate) version: Option<String>,
    /// What must be done before (E4-9, D78), in the order of an issue.
    pub(crate) blocked_by: Vec<IssueId>,
    pub(crate) error: Option<IssueEditError>,
    pub(crate) notice: Option<IssueEditNotice>,
    pub(crate) pending: Option<Ticket>,
}

impl IssueEditForm {
    /// The form that shows the issue as it is.
    pub(crate) fn of(issue: &BoardIssue) -> Self {
        Self {
            revision: issue.revision,
            opened: Box::new(issue.clone()),
            title: issue.title.clone(),
            description: issue.description.clone().unwrap_or_default(),
            assignee: issue.assignee.clone(),
            priority: issue.priority,
            points: issue
                .points
                .map(|points| points.to_string())
                .unwrap_or_default(),
            parent: issue.parent.clone(),
            labels: issue.labels.join(", "),
            start_date: issue.start_date.clone().unwrap_or_default(),
            due_date: issue.due_date.clone().unwrap_or_default(),
            sprint: issue.sprint.clone(),
            version: issue.version.clone(),
            blocked_by: issue.blocked_by.clone(),
            error: None,
            notice: None,
            pending: None,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Moves the form to the issue as it is now, after `changed_meanwhile`
    /// (E4-2): a field left as it was takes the new value, a field that was
    /// typed keeps what was typed, and the edit is made from the new
    /// revision. Nothing is sent: the person has been told and saves again.
    pub(crate) fn reconcile(&mut self, now: &BoardIssue) {
        fn keep_typed<T: PartialEq + Clone>(typed: &mut T, was: &T, now: &T) {
            if typed == was {
                *typed = now.clone();
            }
        }
        let was = Self::of(&self.opened);
        let new = Self::of(now);
        keep_typed(&mut self.title, &was.title, &new.title);
        keep_typed(&mut self.description, &was.description, &new.description);
        keep_typed(&mut self.assignee, &was.assignee, &new.assignee);
        keep_typed(&mut self.priority, &was.priority, &new.priority);
        keep_typed(&mut self.points, &was.points, &new.points);
        keep_typed(&mut self.parent, &was.parent, &new.parent);
        keep_typed(&mut self.labels, &was.labels, &new.labels);
        keep_typed(&mut self.start_date, &was.start_date, &new.start_date);
        keep_typed(&mut self.due_date, &was.due_date, &new.due_date);
        keep_typed(&mut self.sprint, &was.sprint, &new.sprint);
        keep_typed(&mut self.version, &was.version, &new.version);
        keep_typed(&mut self.blocked_by, &was.blocked_by, &new.blocked_by);
        self.revision = now.revision;
        *self.opened = now.clone();
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn assignee(&self) -> Option<&AccountId> {
        self.assignee.as_ref()
    }

    pub fn priority(&self) -> Option<Priority> {
        self.priority
    }

    pub fn points(&self) -> &str {
        &self.points
    }

    pub fn parent(&self) -> Option<&IssueId> {
        self.parent.as_ref()
    }

    pub fn labels(&self) -> &str {
        &self.labels
    }

    pub fn start_date(&self) -> &str {
        &self.start_date
    }

    pub fn due_date(&self) -> &str {
        &self.due_date
    }

    /// The sprint chosen (E6-2, D55).
    pub fn sprint(&self) -> Option<&str> {
        self.sprint.as_deref()
    }

    /// The version chosen (E7-1, D84).
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// What must be done before (E4-9, D78).
    pub fn blocked_by(&self) -> &[IssueId] {
        &self.blocked_by
    }

    pub fn error(&self) -> Option<IssueEditError> {
        self.error
    }

    pub fn notice(&self) -> Option<IssueEditNotice> {
        self.notice
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    /// The points as a number; `None` when the field is empty, and an
    /// error when it is not a whole number.
    pub(crate) fn points_value(&self) -> Result<Option<u32>, IssueEditError> {
        let text = self.points.trim();
        if text.is_empty() {
            return Ok(None);
        }
        text.parse()
            .map(Some)
            .map_err(|_| IssueEditError::PointsInvalid)
    }

    /// The labels split by commas, without empty pieces.
    pub(crate) fn labels_value(&self) -> Vec<String> {
        labels_of(&self.labels)
    }

    /// A date of the form, or none when the field is empty.
    pub(crate) fn date_value(text: &str) -> Option<String> {
        (!text.trim().is_empty()).then(|| text.trim().to_owned())
    }
}

/// The labels typed in a field, separated by commas.
pub(crate) fn labels_of(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `other` is a subtask of `issue`. What an epic has under it are
/// not subtasks (D48).
pub(crate) fn is_subtask_of(other: &BoardIssue, issue: &IssueId) -> bool {
    other.issue_type == IssueType::Subtask && other.parent.as_ref() == Some(issue)
}

/// The panel of an issue (E4-2): the issue as it is, or its edit form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuePanel {
    pub(crate) issue: IssueId,
    /// The edit form, while the issue is being edited.
    pub(crate) form: Option<IssueEditForm>,
    /// A move to another status on its way (E4-3): the selector waits.
    pub(crate) moving: Option<Ticket>,
    /// What the last move answered, when it was not the issue moved.
    pub(crate) move_notice: Option<IssueMoveNotice>,
    /// «Eliminar» was pressed and the confirmation is shown (E4-8).
    pub(crate) confirming_delete: bool,
    /// The subtasks the confirmation says will go too (E2-6): the ones the
    /// request accepts to lose, even if the board reads more meanwhile.
    pub(crate) doomed_subtasks: usize,
    /// A deletion on its way: the panel waits.
    pub(crate) deleting: Option<Ticket>,
    /// What the last deletion answered, when the issue was not deleted.
    pub(crate) delete_notice: Option<IssueDeleteNotice>,
    /// The comments of the issue, as the panel reads them (E4-4, D49).
    pub(crate) comments: Loadable<Vec<IssueComment>>,
    /// A read of the comments on its way.
    pub(crate) comments_loading: Option<Ticket>,
    /// What is typed in the box of a new comment.
    pub(crate) comment_draft: String,
    /// A comment on its way: the button waits.
    pub(crate) sending_comment: Option<Ticket>,
    /// The text of the comment on its way: what the box may have become
    /// since is not answered by it.
    pub(crate) comment_sent: String,
    /// What the last send answered, when the comment was not stored.
    pub(crate) comment_notice: Option<IssueCommentNotice>,
    /// What is wrong with the text of the box, under it.
    pub(crate) comment_error: Option<IssueCommentError>,
    /// The people watching the issue (E4-7, D50).
    pub(crate) watchers: Loadable<Vec<IssueWatcher>>,
    pub(crate) watchers_loading: Option<Ticket>,
    /// The files of the issue (E4-6, D82).
    pub(crate) attachments: Loadable<Vec<IssueAttachment>>,
    pub(crate) attachments_loading: Option<Ticket>,
    /// A file on its way: another one waits.
    pub(crate) attaching: Option<Ticket>,
    /// The file whose «Quitar» was pressed, still to be confirmed.
    pub(crate) removing: Option<String>,
    /// Its removal on its way.
    pub(crate) removing_attachment: Option<Ticket>,
    pub(crate) attachment_notice: Option<IssueAttachmentNotice>,
    /// What GitHub has of the issue (E12-2).
    pub(crate) github: Loadable<IssueGitHub>,
    pub(crate) github_loading: Option<Ticket>,
    /// A preference change waiting for the server.
    pub(crate) saving_watch: Option<Ticket>,
    pub(crate) watch_notice: Option<IssueWatchNotice>,
    /// The selected tab in the panel (D50).
    pub(crate) tab: IssuePanelTab,
    /// The history, loaded only when its tab is opened.
    pub(crate) history: Loadable<Vec<IssueHistoryEntry>>,
    pub(crate) history_loading: Option<Ticket>,
    /// The cursor of the next page of the history, if more follow (D50).
    pub(crate) history_next: Option<String>,
    /// A next page on its way.
    pub(crate) history_more: Option<Ticket>,
    /// The last next page could not be read; what was loaded stays.
    pub(crate) history_more_failed: bool,
}

/// A tab of the issue panel (D50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuePanelTab {
    Comments,
    History,
}

/// A notice about changing the watch preference (E4-7, D50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueWatchNotice {
    /// The outcome is unknown; the list was read again, never re-sent.
    Unreachable,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
    /// The account sent too many writes this minute (D51); not saved.
    TooFast,
}

/// A notice of the deletion of an issue, in its panel (E4-8, D48).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueDeleteNotice {
    /// `issue_has_children`: delete its children or move them first.
    HasChildren,
    /// No answer: it may have been deleted; the issues were read again.
    Unreachable,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// What is wrong with the text of a comment, under its box (E4-4, D49).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueCommentError {
    /// Only spaces, tabs or line breaks.
    Empty,
    /// `comment_body_too_long`.
    TooLong,
}

/// A notice of the comment box of the panel (E4-4, D49).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueCommentNotice {
    /// No answer: it may have been saved; the comments were read again.
    Unreachable,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
    /// The account sent too many writes this minute (D51); not saved.
    TooFast,
}

/// A notice of the files of the panel (E4-6, D82).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueAttachmentNotice {
    /// It weighs more than fits, or `payload_too_large`.
    TooLarge,
    Empty,
    /// `attachment_name_invalid`: a name with characters it cannot have.
    NameInvalid,
    /// `attachment_name_too_long`.
    NameTooLong,
    /// `too_many_attachments`: the issue has no room for another.
    TooMany,
    /// `organization_attachments_full`: the files of the organization weigh
    /// all they may.
    OrganizationFull,
    /// The browser could not read the chosen file.
    Unreadable,
    /// No answer: it may have been attached; the files were read again.
    Unreachable,
    /// No answer to a removal: it may be gone; the files were read again.
    RemovalUnreachable,
    /// The account sent too many writes this minute (D51); not saved.
    TooFast,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// A notice of the status selector of the panel (E4-3, D47).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueMoveNotice {
    /// `changed_meanwhile`: someone moved it meanwhile; the issues were read
    /// again and the selector shows where it is now.
    ChangedMeanwhile,
    /// `status_retiring` or `status_not_found`: the status is being removed
    /// or is gone; the board was read again.
    StatusGone,
    /// No answer: it may have moved; the issues were read again.
    Unreachable,
    /// `rank_exhausted`: no room left in that gap (D54); the issues were
    /// read again.
    RankExhausted,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

impl IssuePanel {
    pub(crate) fn view(issue: IssueId) -> Self {
        Self {
            issue,
            form: None,
            moving: None,
            move_notice: None,
            confirming_delete: false,
            doomed_subtasks: 0,
            deleting: None,
            delete_notice: None,
            comments: Loadable::Loading,
            comments_loading: None,
            comment_draft: String::new(),
            sending_comment: None,
            comment_sent: String::new(),
            comment_notice: None,
            comment_error: None,
            watchers: Loadable::Loading,
            watchers_loading: None,
            attachments: Loadable::Loading,
            attachments_loading: None,
            attaching: None,
            removing: None,
            removing_attachment: None,
            attachment_notice: None,
            github: Loadable::Loading,
            github_loading: None,
            saving_watch: None,
            watch_notice: None,
            tab: IssuePanelTab::Comments,
            history: Loadable::Loading,
            history_loading: None,
            history_next: None,
            history_more: None,
            history_more_failed: false,
        }
    }

    /// The confirmation of a deletion is shown (E4-8).
    pub fn is_confirming_delete(&self) -> bool {
        self.confirming_delete
    }

    /// How many subtasks go with the issue, for the confirmation (E2-6).
    pub fn doomed_subtasks(&self) -> usize {
        self.doomed_subtasks
    }

    /// A deletion of the issue is on its way.
    pub fn is_deleting(&self) -> bool {
        self.deleting.is_some()
    }

    pub fn delete_notice(&self) -> Option<IssueDeleteNotice> {
        self.delete_notice
    }

    /// Something of the issue is on its way: an edit, a move or a deletion.
    pub(crate) fn is_busy(&self) -> bool {
        // A comment on its way is not counted: it does not change the issue
        // (D49), so moving, editing or deleting it may go at the same time.
        // Only closing the panel waits for it.
        self.is_moving()
            || self.is_deleting()
            || self.form.as_ref().is_some_and(IssueEditForm::is_sending)
    }

    /// The comments of the issue, as the panel reads them (E4-4, D49).
    pub fn comments(&self) -> &Loadable<Vec<IssueComment>> {
        &self.comments
    }

    /// The files of the issue (E4-6, D82).
    pub fn attachments(&self) -> &Loadable<Vec<IssueAttachment>> {
        &self.attachments
    }

    /// A file is on its way.
    pub fn is_attaching(&self) -> bool {
        self.attaching.is_some()
    }

    /// The file asked to be removed, while it is not confirmed or answered.
    pub fn removing(&self) -> Option<&str> {
        self.removing.as_deref()
    }

    pub fn is_removing_attachment(&self) -> bool {
        self.removing_attachment.is_some()
    }

    pub fn attachment_notice(&self) -> Option<IssueAttachmentNotice> {
        self.attachment_notice
    }

    pub fn github(&self) -> &Loadable<IssueGitHub> {
        &self.github
    }

    pub fn watchers(&self) -> &Loadable<Vec<IssueWatcher>> {
        &self.watchers
    }

    pub fn is_watching(&self, account: &AccountId) -> bool {
        matches!(&self.watchers, Loadable::Loaded(watchers) if watchers.iter().any(|watcher| watcher.account == *account))
    }

    /// Whether the watchers are loaded and no read of them is on its way:
    /// only then the count and the toggle say the current preference (D50).
    pub fn knows_watchers(&self) -> bool {
        matches!(self.watchers, Loadable::Loaded(_)) && self.watchers_loading.is_none()
    }

    pub fn is_saving_watch(&self) -> bool {
        self.saving_watch.is_some()
    }

    pub fn watch_notice(&self) -> Option<IssueWatchNotice> {
        self.watch_notice
    }

    pub fn tab(&self) -> IssuePanelTab {
        self.tab
    }

    pub fn history(&self) -> &Loadable<Vec<IssueHistoryEntry>> {
        &self.history
    }

    /// Whether more history follows what is loaded (D50).
    pub fn has_more_history(&self) -> bool {
        self.history_next.is_some()
    }

    pub fn is_loading_more_history(&self) -> bool {
        self.history_more.is_some()
    }

    pub fn more_history_failed(&self) -> bool {
        self.history_more_failed
    }

    /// What is typed in the box of a new comment.
    pub fn comment_draft(&self) -> &str {
        &self.comment_draft
    }

    /// A comment is on its way.
    pub fn is_sending_comment(&self) -> bool {
        self.sending_comment.is_some()
    }

    /// What is wrong with the text of the box, under it.
    pub fn comment_error(&self) -> Option<IssueCommentError> {
        self.comment_error
    }

    /// What the last send answered, when the comment was not stored.
    pub fn comment_notice(&self) -> Option<IssueCommentNotice> {
        self.comment_notice
    }

    /// A move of the issue is on its way (E4-3).
    pub fn is_moving(&self) -> bool {
        self.moving.is_some()
    }

    pub fn move_notice(&self) -> Option<IssueMoveNotice> {
        self.move_notice
    }

    pub fn issue(&self) -> &IssueId {
        &self.issue
    }

    /// The form of the edit, while it is open.
    pub fn form(&self) -> Option<&IssueEditForm> {
        self.form.as_ref()
    }

    pub fn is_editing(&self) -> bool {
        self.form.is_some()
    }
}
