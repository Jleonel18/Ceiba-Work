use ceiba_kernel::{Id, Language, Timestamp};

use super::events::WorkflowEvent;
use super::references::{AccountId, OrganizationId, ProjectId};
use super::status::{
    ColumnName, RetirementMark, Status, StatusCategory, StatusId, StatusName, StatusNameViolation,
};
use super::template::{BoardMode, WorkflowTemplate};

/// Why a change of the workflow breaks its rules (E5-1, D37).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowViolation {
    Name(StatusNameViolation),
    /// Another status of the workflow already has that name, ignoring case.
    NameTaken,
    /// The workflow has no status with that identifier.
    StatusNotFound,
    /// The change would leave this group without statuses.
    CategoryLeftEmpty(StatusCategory),
    /// The status is the default done status: it can be neither removed nor
    /// moved to another group. Choose another one first.
    IsDefaultDone,
    /// Only a status of the done group can be the default done status.
    NotDone,
    /// It already is the default done status.
    AlreadyDefaultDone,
    /// The status already has that name.
    SameName,
    /// The status is already in that group.
    SameCategory,
    /// The new order does not name every status exactly once.
    IncompleteOrder,
    /// The statuses are already in that order.
    SameOrder,
    /// The order separates the statuses of a column (E5-5, D98).
    SplitColumn,
    /// The name of a column with several statuses is missing or not valid.
    ColumnName(StatusNameViolation),
    /// A column without statuses.
    EmptyColumn,
    /// The limit of a column is not from 1 to 999 (E5-2, D99).
    ColumnLimitOutOfRange,
    /// The columns are already like that.
    SameColumns,
    /// The board already works that way (E5-3, D100).
    SameBoardMode,
    /// The status is being removed: it can be neither renamed, nor moved to
    /// another group, nor made the default done status (D42).
    StatusRetiring,
    /// The status is not being removed with that mark: it was removed, came
    /// back to the workflow or was marked again meanwhile (D42).
    NotRetiring,
}

impl From<StatusNameViolation> for WorkflowViolation {
    fn from(violation: StatusNameViolation) -> Self {
        Self::Name(violation)
    }
}

/// Who changes the workflow, when, and the identifier of the event the
/// change emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub event_id: Id,
    pub actor: AccountId,
    pub now: Timestamp,
}

/// The most issues a column of the board is meant to hold (E5-2, D99): going
/// over it is only marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WipLimit(u16);

impl WipLimit {
    const MAX: u16 = 999;

    pub fn new(limit: u32) -> Result<Self, WorkflowViolation> {
        u16::try_from(limit)
            .ok()
            .filter(|limit| (1..=Self::MAX).contains(limit))
            .map(Self)
            .ok_or(WorkflowViolation::ColumnLimitOutOfRange)
    }

    pub fn get(self) -> u32 {
        u32::from(self.0)
    }
}

/// A column of the board as it is shown: with its own name, or with the one
/// of its only status (E5-5, D98).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardColumn {
    pub name: ColumnName,
    pub statuses: Vec<StatusId>,
    pub wip_limit: Option<WipLimit>,
}

/// A column as the workflow keeps it: the next `len` statuses in order. It
/// has a name of its own only when it has several, and may have a limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnRun {
    pub len: usize,
    pub name: Option<ColumnName>,
    pub wip_limit: Option<WipLimit>,
}

impl ColumnRun {
    /// The column of one status.
    fn single() -> Self {
        Self {
            len: 1,
            name: None,
            wip_limit: None,
        }
    }
}

/// A column as it is asked for: its statuses, its name if it has several and
/// its limit if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnLayout {
    pub name: Option<String>,
    pub statuses: Vec<StatusId>,
    pub wip_limit: Option<u32>,
}

/// A column as it was configured, with its own name and its limit if it has
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfiguredColumn {
    pub name: Option<ColumnName>,
    pub statuses: Vec<StatusId>,
    pub wip_limit: Option<WipLimit>,
}

/// Stored columns that do not match the statuses: an empty one, statuses
/// without a column, or a name that should not be there or is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrokenColumns;

/// The board of a project as it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    pub mode: BoardMode,
    pub columns: Vec<BoardColumn>,
}

/// The workflow of a project: its statuses in order, the group of each one
/// and the default done status (E5-1). Transitions between statuses are
/// free (D9).
///
/// Invariants: every group has at least one status that is not being
/// removed; no two statuses share a name, ignoring case, also with the ones
/// being removed; the default done status is one of them, belongs to the
/// done group and is not being removed (D37, D42). Every status is in one
/// column of the board, a run of consecutive statuses; a column of several
/// has a name and a column of one has none (D98).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    project_id: ProjectId,
    organization_id: OrganizationId,
    statuses: Vec<Status>,
    /// The columns, from left to right: they split `statuses` in runs.
    columns: Vec<ColumnRun>,
    default_done: StatusId,
    board_mode: BoardMode,
    /// Starts at 1 and grows by one with every change: a save made from a
    /// stale copy is refused.
    revision: u32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Workflow {
    /// Prepares the workflow of a new project from its template (D24),
    /// with the statuses named in `language` (D37). `new_id` gives the
    /// identifier of each status; the creator of the project is the actor
    /// of the event.
    #[allow(clippy::too_many_arguments)]
    pub fn from_template(
        project_id: ProjectId,
        organization_id: OrganizationId,
        template: WorkflowTemplate,
        language: Language,
        mut new_id: impl FnMut() -> Id,
        event_id: Id,
        creator: AccountId,
        now: Timestamp,
    ) -> (Self, WorkflowEvent) {
        let (names, done_position) = template.statuses(language);
        let statuses: Vec<Status> = names
            .into_iter()
            .map(|(name, category)| {
                // The names of a template are always valid.
                let name = StatusName::new(name).unwrap_or_else(|_| unreachable!());
                Status::new(StatusId::new(new_id()), name, category)
            })
            .collect();
        let default_done = statuses[done_position].id();
        let workflow = Self {
            project_id,
            organization_id,
            statuses: statuses.clone(),
            columns: vec![ColumnRun::single(); statuses.len()],
            default_done,
            board_mode: template.board_mode(),
            revision: 1,
            created_at: now,
            updated_at: now,
        };
        let event = WorkflowEvent::WorkflowCreated {
            event_id,
            project_id,
            template,
            statuses,
            default_done,
            account_id: creator,
            occurred_at: now,
        };
        (workflow, event)
    }

    /// Rebuilds a workflow that is already stored, without events. Only the
    /// columns are checked against the statuses.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        project_id: ProjectId,
        organization_id: OrganizationId,
        statuses: Vec<Status>,
        columns: Vec<ColumnRun>,
        default_done: StatusId,
        board_mode: BoardMode,
        revision: u32,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Result<Self, BrokenColumns> {
        let mut left = statuses.len();
        for column in &columns {
            if column.len == 0 || column.name.is_some() != (column.len > 1) {
                return Err(BrokenColumns);
            }
            left = left.checked_sub(column.len).ok_or(BrokenColumns)?;
        }
        if left != 0 {
            return Err(BrokenColumns);
        }
        Ok(Self {
            project_id,
            organization_id,
            statuses,
            columns,
            default_done,
            board_mode,
            revision,
            created_at,
            updated_at,
        })
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    /// Every status, in order.
    pub fn statuses(&self) -> &[Status] {
        &self.statuses
    }

    pub fn status(&self, id: StatusId) -> Option<&Status> {
        self.statuses.iter().find(|status| status.id() == id)
    }

    /// The status a new issue starts in: the first status of the to-do
    /// group that is not being removed, in the order of the workflow,
    /// wherever it is in the list (D40, D42). Every workflow has one, since
    /// no group is ever left without such a status.
    pub fn initial_status(&self) -> &Status {
        self.statuses
            .iter()
            .find(|status| status.category() == StatusCategory::ToDo && !status.is_retiring())
            // The invariant: every group has at least one status.
            .unwrap_or_else(|| unreachable!("a workflow without a to-do status"))
    }

    pub fn default_done(&self) -> StatusId {
        self.default_done
    }

    pub fn board_mode(&self) -> BoardMode {
        self.board_mode
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }

    /// The columns, from left to right, as runs of [`Self::statuses`].
    pub fn column_runs(&self) -> &[ColumnRun] {
        &self.columns
    }

    /// Each column with its statuses.
    fn columns_with_statuses(&self) -> impl Iterator<Item = (&ColumnRun, &[Status])> {
        let mut rest = self.statuses.as_slice();
        self.columns.iter().map(move |column| {
            let (statuses, after) = rest.split_at(column.len);
            rest = after;
            (column, statuses)
        })
    }

    /// The board: its columns with the name each one shows (D98).
    pub fn board(&self) -> Board {
        Board {
            mode: self.board_mode,
            columns: self
                .columns_with_statuses()
                .map(|(column, statuses)| BoardColumn {
                    name: column
                        .name
                        .clone()
                        // A column without a name has exactly one status.
                        .unwrap_or_else(|| ColumnName::from(statuses[0].name())),
                    statuses: statuses.iter().map(Status::id).collect(),
                    wip_limit: column.wip_limit,
                })
                .collect(),
        }
    }

    /// Whether the columns are the ones of `layout`. The name of a column of
    /// one status is not looked at: it is the one of its status (D98).
    pub fn has_columns(&self, layout: &[ColumnLayout]) -> bool {
        self.columns.len() == layout.len()
            && self
                .columns_with_statuses()
                .zip(layout)
                .all(|((column, statuses), seen)| {
                    statuses
                        .iter()
                        .map(Status::id)
                        .eq(seen.statuses.iter().copied())
                        && column
                            .name
                            .as_ref()
                            .is_none_or(|name| seen.name.as_deref() == Some(name.as_str()))
                        && column.wip_limit.map(WipLimit::get) == seen.wip_limit
                })
    }

    /// Groups the statuses into the columns of `layout`, from left to right,
    /// which names each status exactly once: their order becomes the one of
    /// the layout. A column of one status keeps no name of its own (D98).
    pub fn configure_columns(
        &mut self,
        layout: &[ColumnLayout],
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        if layout.iter().any(|column| column.statuses.is_empty()) {
            return Err(WorkflowViolation::EmptyColumn);
        }
        let order: Vec<StatusId> = layout
            .iter()
            .flat_map(|column| column.statuses.iter().copied())
            .collect();
        let statuses = self.in_order(&order)?;
        let columns = layout
            .iter()
            .map(|column| {
                let len = column.statuses.len();
                let name = (len > 1)
                    .then(|| ColumnName::new(column.name.as_deref().unwrap_or_default()))
                    .transpose()
                    .map_err(WorkflowViolation::ColumnName)?;
                let wip_limit = column.wip_limit.map(WipLimit::new).transpose()?;
                Ok(ColumnRun {
                    len,
                    name,
                    wip_limit,
                })
            })
            .collect::<Result<Vec<_>, WorkflowViolation>>()?;
        if statuses == self.statuses && columns == self.columns {
            return Err(WorkflowViolation::SameColumns);
        }
        self.statuses = statuses;
        self.columns = columns;
        let now = self.touch(change.now);
        Ok(WorkflowEvent::BoardColumnsConfigured {
            event_id: change.event_id,
            project_id: self.project_id,
            columns: self
                .columns_with_statuses()
                .map(|(column, statuses)| ConfiguredColumn {
                    name: column.name.clone(),
                    statuses: statuses.iter().map(Status::id).collect(),
                    wip_limit: column.wip_limit,
                })
                .collect(),
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// Makes the board work by sprints or continuously (E5-3, D100).
    /// Whether an active sprint allows it is not the workflow's to know.
    pub fn set_board_mode(
        &mut self,
        mode: BoardMode,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        if self.board_mode == mode {
            return Err(WorkflowViolation::SameBoardMode);
        }
        self.board_mode = mode;
        let now = self.touch(change.now);
        Ok(WorkflowEvent::BoardModeChanged {
            event_id: change.event_id,
            project_id: self.project_id,
            mode,
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// Adds a status at the end, in `category`.
    pub fn add_status(
        &mut self,
        id: StatusId,
        name: &str,
        category: StatusCategory,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let name = StatusName::new(name)?;
        self.check_name_free(&name, None)?;
        self.statuses.push(Status::new(id, name.clone(), category));
        // In a column of its own, at the end (D98).
        self.columns.push(ColumnRun::single());
        let now = self.touch(change.now);
        Ok(WorkflowEvent::StatusAdded {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name,
            category,
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// Gives a status another name. Changing only its case is a new name.
    pub fn rename_status(
        &mut self,
        id: StatusId,
        name: &str,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let name = StatusName::new(name)?;
        let index = self.index_of(id)?;
        self.check_not_retiring(index)?;
        let from = self.statuses[index].name().clone();
        if from == name {
            return Err(WorkflowViolation::SameName);
        }
        self.check_name_free(&name, Some(id))?;
        self.statuses[index].rename(name.clone());
        let now = self.touch(change.now);
        Ok(WorkflowEvent::StatusRenamed {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            from,
            to: name,
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// Moves a status to another group.
    pub fn change_category(
        &mut self,
        id: StatusId,
        category: StatusCategory,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let index = self.index_of(id)?;
        self.check_not_retiring(index)?;
        let current = self.statuses[index].category();
        if current == category {
            return Err(WorkflowViolation::SameCategory);
        }
        if id == self.default_done {
            return Err(WorkflowViolation::IsDefaultDone);
        }
        self.check_not_last_of(current, id)?;
        self.statuses[index].move_to(category);
        let now = self.touch(change.now);
        Ok(WorkflowEvent::StatusCategoryChanged {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name: self.statuses[index].name().clone(),
            category,
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// Puts the statuses in the order of `order`, which names each of them
    /// exactly once. It moves whole columns: the statuses of one may change
    /// their order, but stay together (D98).
    pub fn reorder(
        &mut self,
        order: &[StatusId],
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let reordered = self.in_order(order)?;
        if reordered == self.statuses {
            return Err(WorkflowViolation::SameOrder);
        }
        let columns = self.columns_in_order(order)?;
        self.statuses = reordered;
        self.columns = columns;
        let now = self.touch(change.now);
        Ok(WorkflowEvent::StatusesReordered {
            event_id: change.event_id,
            project_id: self.project_id,
            order: order.to_vec(),
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// The statuses in the order of `order`, which names each of them
    /// exactly once.
    fn in_order(&self, order: &[StatusId]) -> Result<Vec<Status>, WorkflowViolation> {
        let complete = order.len() == self.statuses.len()
            && self.statuses.iter().all(|status| {
                order
                    .iter()
                    .filter(|&&wanted| wanted == status.id())
                    .count()
                    == 1
            });
        if !complete {
            return Err(WorkflowViolation::IncompleteOrder);
        }
        order
            .iter()
            .map(|id| Ok(self.statuses[self.index_of(*id)?].clone()))
            .collect()
    }

    /// The columns in the order their statuses have in `order`, which names
    /// every status exactly once.
    fn columns_in_order(&self, order: &[StatusId]) -> Result<Vec<ColumnRun>, WorkflowViolation> {
        let mut columns = Vec::with_capacity(self.columns.len());
        let mut rest = order;
        while let Some(first) = rest.first() {
            let (column, statuses) = self
                .columns_with_statuses()
                .find(|(_, statuses)| statuses.iter().any(|status| status.id() == *first))
                .ok_or(WorkflowViolation::StatusNotFound)?;
            let together = rest.get(..column.len).is_some_and(|run| {
                run.iter()
                    .all(|id| statuses.iter().any(|status| status.id() == *id))
            });
            if !together {
                return Err(WorkflowViolation::SplitColumn);
            }
            columns.push(column.clone());
            rest = &rest[column.len..];
        }
        Ok(columns)
    }

    /// First step of removing a status (D42): it is marked as retiring, with
    /// the revision this change gives the workflow as its mark. From then on
    /// it is not the initial status of new issues. The rules of removing it
    /// are checked here; whether it has issues is decided by the issues
    /// module afterwards.
    pub fn begin_removal(
        &mut self,
        id: StatusId,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let index = self.index_of(id)?;
        self.check_not_retiring(index)?;
        if id == self.default_done {
            return Err(WorkflowViolation::IsDefaultDone);
        }
        self.check_not_last_of(self.statuses[index].category(), id)?;
        let now = self.touch(change.now);
        let mark = RetirementMark::new(self.revision);
        self.statuses[index].mark_retiring(Some(mark));
        Ok(WorkflowEvent::StatusRetiring {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name: self.statuses[index].name().clone(),
            mark,
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// Last step (D42): the issues module retired the status for `mark`, so
    /// it leaves the workflow. Always valid for a status retiring with that
    /// mark: it no longer counts for any group nor can be the default done
    /// status.
    pub fn complete_removal(
        &mut self,
        id: StatusId,
        mark: RetirementMark,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let index = self.index_retiring(id, mark)?;
        self.leave_column(index);
        let removed = self.statuses.remove(index);
        let now = self.touch(change.now);
        Ok(WorkflowEvent::StatusRemoved {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name: removed.name().clone(),
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// The status had issues (D42): it is back in the workflow, where it was.
    pub fn cancel_removal(
        &mut self,
        id: StatusId,
        mark: RetirementMark,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let index = self.index_retiring(id, mark)?;
        self.statuses[index].mark_retiring(None);
        let now = self.touch(change.now);
        Ok(WorkflowEvent::StatusRetirementCancelled {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name: self.statuses[index].name().clone(),
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// Makes a status of the done group the default done status.
    pub fn set_default_done(
        &mut self,
        id: StatusId,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let index = self.index_of(id)?;
        if id == self.default_done {
            return Err(WorkflowViolation::AlreadyDefaultDone);
        }
        self.check_not_retiring(index)?;
        if self.statuses[index].category() != StatusCategory::Done {
            return Err(WorkflowViolation::NotDone);
        }
        self.default_done = id;
        let now = self.touch(change.now);
        Ok(WorkflowEvent::DefaultDoneStatusChanged {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name: self.statuses[index].name().clone(),
            account_id: change.actor,
            occurred_at: now,
        })
    }

    /// Takes the status at `index` out of its column: the column left with
    /// one status loses its name, and the one left with none goes (D98).
    fn leave_column(&mut self, index: usize) {
        let mut before = 0;
        let Some(position) = self.columns.iter().position(|column| {
            before += column.len;
            index < before
        }) else {
            return;
        };
        let column = &mut self.columns[position];
        column.len -= 1;
        match column.len {
            0 => {
                self.columns.remove(position);
            }
            1 => column.name = None,
            _ => {}
        }
    }

    fn index_of(&self, id: StatusId) -> Result<usize, WorkflowViolation> {
        self.statuses
            .iter()
            .position(|status| status.id() == id)
            .ok_or(WorkflowViolation::StatusNotFound)
    }

    /// The position of a status being removed with `mark`.
    fn index_retiring(
        &self,
        id: StatusId,
        mark: RetirementMark,
    ) -> Result<usize, WorkflowViolation> {
        self.statuses
            .iter()
            .position(|status| status.id() == id && status.retiring() == Some(mark))
            .ok_or(WorkflowViolation::NotRetiring)
    }

    fn check_not_retiring(&self, index: usize) -> Result<(), WorkflowViolation> {
        if self.statuses[index].is_retiring() {
            Err(WorkflowViolation::StatusRetiring)
        } else {
            Ok(())
        }
    }

    /// Fails if a status other than `except` already has the name.
    fn check_name_free(
        &self,
        name: &StatusName,
        except: Option<StatusId>,
    ) -> Result<(), WorkflowViolation> {
        let taken = self
            .statuses
            .iter()
            .any(|status| Some(status.id()) != except && status.name().same_as(name));
        if taken {
            Err(WorkflowViolation::NameTaken)
        } else {
            Ok(())
        }
    }

    /// Fails if `leaving` is the only status of `category` that is not
    /// being removed.
    fn check_not_last_of(
        &self,
        category: StatusCategory,
        leaving: StatusId,
    ) -> Result<(), WorkflowViolation> {
        let others = self.statuses.iter().any(|status| {
            status.id() != leaving && status.category() == category && !status.is_retiring()
        });
        if others {
            Ok(())
        } else {
            Err(WorkflowViolation::CategoryLeftEmpty(category))
        }
    }

    /// One revision later, and the instant of the change: never before the
    /// previous one, even if the clock was set back.
    fn touch(&mut self, now: Timestamp) -> Timestamp {
        self.revision += 1;
        self.updated_at = now.max(self.updated_at);
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap()
    }

    fn new_id() -> Id {
        Id::new_v7(now())
    }

    fn change() -> Change {
        Change {
            event_id: new_id(),
            actor: AccountId::new(new_id()),
            now: now(),
        }
    }

    fn scrum(language: Language) -> Workflow {
        Workflow::from_template(
            ProjectId::new(new_id()),
            OrganizationId::new(new_id()),
            WorkflowTemplate::Scrum,
            language,
            new_id,
            new_id(),
            AccountId::new(new_id()),
            now(),
        )
        .0
    }

    fn id_of(workflow: &Workflow, name: &str) -> StatusId {
        workflow
            .statuses()
            .iter()
            .find(|status| status.name().as_str() == name)
            .unwrap()
            .id()
    }

    /// Two servers may have clocks apart: neither the last change nor its
    /// event go back.
    #[test]
    fn a_change_with_a_clock_behind_keeps_the_last_instant() {
        let mut workflow = scrum(Language::Spanish);
        let to_do = id_of(&workflow, "Por hacer");
        let behind = Change {
            now: Timestamp::UNIX_EPOCH,
            ..change()
        };
        let event = workflow.rename_status(to_do, "Pendiente", behind).unwrap();
        assert_eq!(workflow.updated_at(), now());
        assert_eq!(event.occurred_at(), now());
    }

    #[test]
    fn a_new_issue_starts_in_the_first_to_do_status_in_order() {
        let mut workflow = scrum(Language::Spanish);
        assert_eq!(workflow.initial_status().name().as_str(), "Por hacer");
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Pendiente",
                StatusCategory::ToDo,
                change(),
            )
            .unwrap();
        // Added at the end: «Por hacer» still comes first.
        assert_eq!(workflow.initial_status().name().as_str(), "Por hacer");
        let order =
            ["En curso", "Pendiente", "Por hacer", "Hecho"].map(|name| id_of(&workflow, name));
        workflow.reorder(&order, change()).unwrap();
        // Not the first status, but the first of the to-do group.
        assert_eq!(workflow.initial_status().name().as_str(), "Pendiente");
    }

    fn names(workflow: &Workflow) -> Vec<&str> {
        workflow
            .statuses()
            .iter()
            .map(|status| status.name().as_str())
            .collect()
    }

    #[test]
    fn scrum_starts_with_three_statuses_and_done_as_default() {
        let workflow = scrum(Language::Spanish);
        assert_eq!(names(&workflow), ["Por hacer", "En curso", "Hecho"]);
        assert_eq!(workflow.default_done(), id_of(&workflow, "Hecho"));
        assert_eq!(workflow.revision(), 1);
        assert_eq!(workflow.board().columns.len(), 3);
        assert_eq!(workflow.board().mode, BoardMode::Sprint);

        let english = scrum(Language::English);
        assert_eq!(names(&english), ["To do", "In progress", "Done"]);
        assert_eq!(english.default_done(), id_of(&english, "Done"));
    }

    #[test]
    fn every_change_raises_the_revision() {
        let mut workflow = scrum(Language::Spanish);
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Bloqueado",
                StatusCategory::InProgress,
                change(),
            )
            .unwrap();
        assert_eq!(workflow.revision(), 2);
        let blocked = id_of(&workflow, "Bloqueado");
        workflow.begin_removal(blocked, change()).unwrap();
        assert_eq!(workflow.revision(), 3);
        let mark = workflow.status(blocked).unwrap().retiring().unwrap();
        workflow.complete_removal(blocked, mark, change()).unwrap();
        assert_eq!(workflow.revision(), 4);
    }

    #[test]
    fn a_refused_change_leaves_the_workflow_as_it_was() {
        let mut workflow = scrum(Language::Spanish);
        let before = workflow.clone();
        let to_do = id_of(&workflow, "Por hacer");
        assert_eq!(
            workflow.begin_removal(to_do, change()),
            Err(WorkflowViolation::CategoryLeftEmpty(StatusCategory::ToDo))
        );
        assert_eq!(workflow, before);
    }

    #[test]
    fn renaming_only_the_case_is_allowed() {
        let mut workflow = scrum(Language::Spanish);
        let done = id_of(&workflow, "Hecho");
        assert!(workflow.rename_status(done, "HECHO", change()).is_ok());
        assert_eq!(
            workflow.rename_status(done, "HECHO", change()),
            Err(WorkflowViolation::SameName)
        );
    }

    #[test]
    fn an_order_with_a_repeated_status_is_incomplete() {
        let mut workflow = scrum(Language::Spanish);
        let to_do = id_of(&workflow, "Por hacer");
        let done = id_of(&workflow, "Hecho");
        assert_eq!(
            workflow.reorder(&[to_do, done, done], change()),
            Err(WorkflowViolation::IncompleteOrder)
        );
    }

    #[test]
    fn the_mark_of_a_removal_is_the_revision_saved_with_it() {
        let mut workflow = scrum(Language::Spanish);
        let doing = id_of(&workflow, "En curso");
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Bloqueado",
                StatusCategory::InProgress,
                change(),
            )
            .unwrap();
        let event = workflow.begin_removal(doing, change()).unwrap();
        let mark = workflow.status(doing).unwrap().retiring().unwrap();
        assert_eq!(mark.revision(), workflow.revision());
        assert!(matches!(event, WorkflowEvent::StatusRetiring { mark: m, .. } if m == mark));
    }

    #[test]
    fn a_retiring_status_is_not_the_initial_status() {
        let mut workflow = scrum(Language::Spanish);
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Pendiente",
                StatusCategory::ToDo,
                change(),
            )
            .unwrap();
        let to_do = id_of(&workflow, "Por hacer");
        workflow.begin_removal(to_do, change()).unwrap();
        assert_eq!(workflow.initial_status().name().as_str(), "Pendiente");
        // «Pendiente» is now the only to-do status that stays.
        let pending = id_of(&workflow, "Pendiente");
        assert_eq!(
            workflow.begin_removal(pending, change()),
            Err(WorkflowViolation::CategoryLeftEmpty(StatusCategory::ToDo))
        );
    }

    #[test]
    fn a_retiring_status_keeps_its_name_and_refuses_other_changes() {
        let mut workflow = scrum(Language::Spanish);
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Validado",
                StatusCategory::Done,
                change(),
            )
            .unwrap();
        let checked = id_of(&workflow, "Validado");
        workflow.begin_removal(checked, change()).unwrap();
        let before = workflow.clone();
        assert_eq!(
            workflow.rename_status(checked, "Aprobado", change()),
            Err(WorkflowViolation::StatusRetiring)
        );
        assert_eq!(
            workflow.change_category(checked, StatusCategory::InProgress, change()),
            Err(WorkflowViolation::StatusRetiring)
        );
        assert_eq!(
            workflow.set_default_done(checked, change()),
            Err(WorkflowViolation::StatusRetiring)
        );
        assert_eq!(
            workflow.begin_removal(checked, change()),
            Err(WorkflowViolation::StatusRetiring)
        );
        assert_eq!(
            workflow.add_status(
                StatusId::new(new_id()),
                "validado",
                StatusCategory::InProgress,
                change()
            ),
            Err(WorkflowViolation::NameTaken)
        );
        assert_eq!(workflow, before);
    }

    #[test]
    fn cancelling_brings_the_status_back_where_it_was() {
        let mut workflow = scrum(Language::Spanish);
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Pendiente",
                StatusCategory::ToDo,
                change(),
            )
            .unwrap();
        let pending = id_of(&workflow, "Pendiente");
        workflow.begin_removal(pending, change()).unwrap();
        let mark = workflow.status(pending).unwrap().retiring().unwrap();
        workflow.cancel_removal(pending, mark, change()).unwrap();
        assert!(!workflow.status(pending).unwrap().is_retiring());
        assert_eq!(
            names(&workflow),
            ["Por hacer", "En curso", "Hecho", "Pendiente"]
        );
        // The mark is spent: neither step applies to it any more.
        assert_eq!(
            workflow.complete_removal(pending, mark, change()),
            Err(WorkflowViolation::NotRetiring)
        );
    }

    #[test]
    fn only_the_current_mark_completes_a_removal() {
        let mut workflow = scrum(Language::Spanish);
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Pendiente",
                StatusCategory::ToDo,
                change(),
            )
            .unwrap();
        let pending = id_of(&workflow, "Pendiente");
        workflow.begin_removal(pending, change()).unwrap();
        let first = workflow.status(pending).unwrap().retiring().unwrap();
        workflow.cancel_removal(pending, first, change()).unwrap();
        workflow.begin_removal(pending, change()).unwrap();
        let second = workflow.status(pending).unwrap().retiring().unwrap();
        assert!(second > first);
        assert_eq!(
            workflow.complete_removal(pending, first, change()),
            Err(WorkflowViolation::NotRetiring)
        );
        assert!(workflow.complete_removal(pending, second, change()).is_ok());
        assert_eq!(names(&workflow), ["Por hacer", "En curso", "Hecho"]);
    }

    fn layout(workflow: &Workflow, columns: &[(Option<&str>, &[&str])]) -> Vec<ColumnLayout> {
        columns
            .iter()
            .map(|(name, statuses)| ColumnLayout {
                name: name.map(str::to_owned),
                statuses: statuses.iter().map(|one| id_of(workflow, one)).collect(),
                wip_limit: None,
            })
            .collect()
    }

    /// Each column as the name it shows and the names of its statuses.
    fn columns(workflow: &Workflow) -> Vec<(String, Vec<String>)> {
        workflow
            .board()
            .columns
            .into_iter()
            .map(|column| {
                let statuses = column
                    .statuses
                    .iter()
                    .map(|id| workflow.status(*id).unwrap().name().as_str().to_owned())
                    .collect();
                (column.name.as_str().to_owned(), statuses)
            })
            .collect()
    }

    fn column(name: &str, statuses: &[&str]) -> (String, Vec<String>) {
        (
            name.to_owned(),
            statuses.iter().map(|&one| one.to_owned()).collect(),
        )
    }

    /// Scrum with «En revisión», and «En curso» and «En revisión» together
    /// in «Desarrollo».
    fn grouped() -> Workflow {
        let mut workflow = scrum(Language::Spanish);
        workflow
            .add_status(
                StatusId::new(new_id()),
                "En revisión",
                StatusCategory::InProgress,
                change(),
            )
            .unwrap();
        let columns = layout(
            &workflow,
            &[
                (None, &["Por hacer"]),
                (Some("Desarrollo"), &["En curso", "En revisión"]),
                (None, &["Hecho"]),
            ],
        );
        workflow.configure_columns(&columns, change()).unwrap();
        workflow
    }

    #[test]
    fn configuring_the_columns_orders_the_statuses_and_tells_every_column() {
        let mut workflow = scrum(Language::Spanish);
        let wanted = layout(
            &workflow,
            &[
                (Some("  Trabajo  "), &["Hecho", "Por hacer"]),
                (Some("x"), &["En curso"]),
            ],
        );
        let event = workflow.configure_columns(&wanted, change()).unwrap();
        assert_eq!(names(&workflow), ["Hecho", "Por hacer", "En curso"]);
        assert_eq!(
            columns(&workflow),
            [
                column("Trabajo", &["Hecho", "Por hacer"]),
                column("En curso", &["En curso"]),
            ]
        );
        assert_eq!(workflow.revision(), 2);
        let WorkflowEvent::BoardColumnsConfigured { columns, .. } = event else {
            panic!("{event:?}");
        };
        let names: Vec<Option<&str>> = columns
            .iter()
            .map(|column| column.name.as_ref().map(ColumnName::as_str))
            .collect();
        // The name given to a column of one status is not kept.
        assert_eq!(names, [Some("Trabajo"), None]);
        assert_eq!(columns[0].statuses, wanted[0].statuses);
    }

    #[test]
    fn a_wrong_layout_leaves_the_workflow_as_it_was() {
        let mut workflow = grouped();
        let before = workflow.clone();
        let too_long = "a".repeat(41);
        let all: &[&str] = &["Por hacer", "En curso", "En revisión", "Hecho"];
        for (wanted, violation) in [
            (
                layout(&workflow, &[(None, all)]),
                WorkflowViolation::ColumnName(StatusNameViolation::Empty),
            ),
            (
                layout(&workflow, &[(Some(too_long.as_str()), all)]),
                WorkflowViolation::ColumnName(StatusNameViolation::TooLong),
            ),
            (
                layout(&workflow, &[(Some("a\0"), all)]),
                WorkflowViolation::ColumnName(StatusNameViolation::InvalidCharacter),
            ),
            (
                layout(&workflow, &[(Some("Todo"), all), (None, &[])]),
                WorkflowViolation::EmptyColumn,
            ),
            (
                layout(&workflow, &[(Some("Todo"), &all[1..])]),
                WorkflowViolation::IncompleteOrder,
            ),
            (
                layout(&workflow, &[(Some("Todo"), all), (None, &["Hecho"])]),
                WorkflowViolation::IncompleteOrder,
            ),
            (
                layout(
                    &workflow,
                    &[
                        (Some("Se ignora"), &["Por hacer"]),
                        (Some("Desarrollo"), &["En curso", "En revisión"]),
                        (None, &["Hecho"]),
                    ],
                ),
                WorkflowViolation::SameColumns,
            ),
        ] {
            assert_eq!(
                workflow.configure_columns(&wanted, change()),
                Err(violation)
            );
            assert_eq!(workflow, before);
        }
    }

    #[test]
    fn an_order_moves_whole_columns_with_their_names() {
        let mut workflow = grouped();
        let order =
            ["En revisión", "En curso", "Hecho", "Por hacer"].map(|name| id_of(&workflow, name));
        workflow.reorder(&order, change()).unwrap();
        assert_eq!(
            columns(&workflow),
            [
                column("Desarrollo", &["En revisión", "En curso"]),
                column("Hecho", &["Hecho"]),
                column("Por hacer", &["Por hacer"]),
            ]
        );
        // Inside its column a status changes its place.
        let inside =
            ["Hecho", "Por hacer", "En curso", "En revisión"].map(|name| id_of(&workflow, name));
        assert!(workflow.clone().reorder(&inside, change()).is_ok());
        let before = workflow.clone();
        for split in [
            ["En revisión", "Hecho", "En curso", "Por hacer"],
            ["Hecho", "En revisión", "Por hacer", "En curso"],
        ] {
            let order = split.map(|name| id_of(&workflow, name));
            assert_eq!(
                workflow.reorder(&order, change()),
                Err(WorkflowViolation::SplitColumn)
            );
        }
        assert_eq!(workflow, before);
    }

    #[test]
    fn a_column_loses_its_name_and_then_goes_as_its_statuses_are_removed() {
        let mut workflow = grouped();
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Probando",
                StatusCategory::InProgress,
                change(),
            )
            .unwrap();
        let wanted = layout(
            &workflow,
            &[
                (None, &["Por hacer"]),
                (Some("Desarrollo"), &["En curso", "En revisión", "Probando"]),
                (None, &["Hecho"]),
            ],
        );
        workflow.configure_columns(&wanted, change()).unwrap();
        let remove = |workflow: &mut Workflow, name: &str| {
            let id = id_of(workflow, name);
            workflow.begin_removal(id, change()).unwrap();
            let mark = workflow.status(id).unwrap().retiring().unwrap();
            // Still in its column while it is retiring.
            assert!(
                workflow
                    .board()
                    .columns
                    .iter()
                    .any(|column| column.statuses.contains(&id))
            );
            workflow.complete_removal(id, mark, change()).unwrap();
        };
        remove(&mut workflow, "Probando");
        assert_eq!(
            columns(&workflow)[1],
            column("Desarrollo", &["En curso", "En revisión"])
        );
        remove(&mut workflow, "En curso");
        assert_eq!(
            columns(&workflow)[1],
            column("En revisión", &["En revisión"])
        );
        assert_eq!(workflow.column_runs()[1].name, None);
        // A second in-progress status, so that the first one can go.
        workflow
            .add_status(
                StatusId::new(new_id()),
                "Otro",
                StatusCategory::InProgress,
                change(),
            )
            .unwrap();
        remove(&mut workflow, "En revisión");
        assert_eq!(
            columns(&workflow),
            [
                column("Por hacer", &["Por hacer"]),
                column("Hecho", &["Hecho"]),
                column("Otro", &["Otro"]),
            ]
        );
    }

    #[test]
    fn stored_columns_have_to_match_the_statuses() {
        let workflow = grouped();
        let restore = |runs: Vec<ColumnRun>| {
            Workflow::restore(
                workflow.project_id(),
                workflow.organization_id(),
                workflow.statuses().to_vec(),
                runs,
                workflow.default_done(),
                workflow.board_mode(),
                workflow.revision(),
                workflow.created_at(),
                workflow.updated_at(),
            )
        };
        let run = |len, name: Option<&str>| ColumnRun {
            len,
            name: name.map(|name| ColumnName::new(name).unwrap()),
            wip_limit: None,
        };
        assert_eq!(
            restore(workflow.column_runs().to_vec()),
            Ok(workflow.clone())
        );
        for broken in [
            vec![run(3, Some("a"))],
            vec![run(5, Some("a"))],
            vec![run(4, Some("a")), run(0, None)],
            vec![run(4, None)],
            vec![run(3, Some("a")), run(1, Some("b"))],
        ] {
            assert_eq!(restore(broken), Err(BrokenColumns));
        }
    }

    #[test]
    fn a_limit_is_from_1_to_999() {
        for limit in [1, 999] {
            assert_eq!(WipLimit::new(limit).map(WipLimit::get), Ok(limit));
        }
        for limit in [0, 1000, 65_537, u32::MAX] {
            assert_eq!(
                WipLimit::new(limit),
                Err(WorkflowViolation::ColumnLimitOutOfRange)
            );
        }
    }

    #[test]
    fn the_limit_of_a_column_of_one_status_is_compared_too() {
        let mut workflow = grouped();
        let mut columns = layout(
            &workflow,
            &[
                (None, &["Por hacer"]),
                (Some("Desarrollo"), &["En curso", "En revisión"]),
                (None, &["Hecho"]),
            ],
        );
        columns[0].wip_limit = Some(2);
        assert!(!workflow.has_columns(&columns));
        workflow.configure_columns(&columns, change()).unwrap();
        assert!(workflow.has_columns(&columns));
        columns[0].wip_limit = None;
        assert!(!workflow.has_columns(&columns));
    }
}
