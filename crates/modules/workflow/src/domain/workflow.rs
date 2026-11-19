use ceiba_kernel::{Id, Language, Timestamp};

use super::events::WorkflowEvent;
use super::references::{AccountId, OrganizationId, ProjectId};
use super::status::{Status, StatusCategory, StatusId, StatusName, StatusNameViolation};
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

/// A column of the board. Until E5-5 (after the MVP) there is one per
/// status, in the order of the statuses (D37).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardColumn {
    pub name: StatusName,
    pub statuses: Vec<StatusId>,
}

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
/// Invariants: every group has at least one status; no two statuses share a
/// name, ignoring case; the default done status is one of them and belongs
/// to the done group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    project_id: ProjectId,
    organization_id: OrganizationId,
    statuses: Vec<Status>,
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

    /// Rebuilds a workflow that is already stored, without checks or events.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        project_id: ProjectId,
        organization_id: OrganizationId,
        statuses: Vec<Status>,
        default_done: StatusId,
        board_mode: BoardMode,
        revision: u32,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            project_id,
            organization_id,
            statuses,
            default_done,
            board_mode,
            revision,
            created_at,
            updated_at,
        }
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
    /// group, in the order of the workflow, wherever it is in the list
    /// (D40). Every workflow has one, since no group is ever left empty.
    pub fn initial_status(&self) -> &Status {
        self.statuses
            .iter()
            .find(|status| status.category() == StatusCategory::ToDo)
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

    /// The board: one column per status, in their order (D37).
    pub fn board(&self) -> Board {
        Board {
            mode: self.board_mode,
            columns: self
                .statuses
                .iter()
                .map(|status| BoardColumn {
                    name: status.name().clone(),
                    statuses: vec![status.id()],
                })
                .collect(),
        }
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
        self.touch(change.now);
        Ok(WorkflowEvent::StatusAdded {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name,
            category,
            account_id: change.actor,
            occurred_at: change.now,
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
        let from = self.statuses[index].name().clone();
        if from == name {
            return Err(WorkflowViolation::SameName);
        }
        self.check_name_free(&name, Some(id))?;
        self.statuses[index].rename(name.clone());
        self.touch(change.now);
        Ok(WorkflowEvent::StatusRenamed {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            from,
            to: name,
            account_id: change.actor,
            occurred_at: change.now,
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
        let current = self.statuses[index].category();
        if current == category {
            return Err(WorkflowViolation::SameCategory);
        }
        if id == self.default_done {
            return Err(WorkflowViolation::IsDefaultDone);
        }
        self.check_not_last_of(current, id)?;
        self.statuses[index].move_to(category);
        self.touch(change.now);
        Ok(WorkflowEvent::StatusCategoryChanged {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name: self.statuses[index].name().clone(),
            category,
            account_id: change.actor,
            occurred_at: change.now,
        })
    }

    /// Puts the statuses in the order of `order`, which names each of them
    /// exactly once.
    pub fn reorder(
        &mut self,
        order: &[StatusId],
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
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
        if self
            .statuses
            .iter()
            .map(Status::id)
            .eq(order.iter().copied())
        {
            return Err(WorkflowViolation::SameOrder);
        }
        let mut reordered = Vec::with_capacity(order.len());
        for id in order {
            let index = self.index_of(*id)?;
            reordered.push(self.statuses[index].clone());
        }
        self.statuses = reordered;
        self.touch(change.now);
        Ok(WorkflowEvent::StatusesReordered {
            event_id: change.event_id,
            project_id: self.project_id,
            order: order.to_vec(),
            account_id: change.actor,
            occurred_at: change.now,
        })
    }

    /// Removes a status. Whether it still has issues is checked by the use
    /// case once the issues module exists (E4-1).
    pub fn remove_status(
        &mut self,
        id: StatusId,
        change: Change,
    ) -> Result<WorkflowEvent, WorkflowViolation> {
        let index = self.index_of(id)?;
        if id == self.default_done {
            return Err(WorkflowViolation::IsDefaultDone);
        }
        self.check_not_last_of(self.statuses[index].category(), id)?;
        let removed = self.statuses.remove(index);
        self.touch(change.now);
        Ok(WorkflowEvent::StatusRemoved {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name: removed.name().clone(),
            account_id: change.actor,
            occurred_at: change.now,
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
        if self.statuses[index].category() != StatusCategory::Done {
            return Err(WorkflowViolation::NotDone);
        }
        self.default_done = id;
        self.touch(change.now);
        Ok(WorkflowEvent::DefaultDoneStatusChanged {
            event_id: change.event_id,
            project_id: self.project_id,
            status_id: id,
            name: self.statuses[index].name().clone(),
            account_id: change.actor,
            occurred_at: change.now,
        })
    }

    fn index_of(&self, id: StatusId) -> Result<usize, WorkflowViolation> {
        self.statuses
            .iter()
            .position(|status| status.id() == id)
            .ok_or(WorkflowViolation::StatusNotFound)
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

    /// Fails if `leaving` is the only status of `category`.
    fn check_not_last_of(
        &self,
        category: StatusCategory,
        leaving: StatusId,
    ) -> Result<(), WorkflowViolation> {
        let others = self
            .statuses
            .iter()
            .any(|status| status.id() != leaving && status.category() == category);
        if others {
            Ok(())
        } else {
            Err(WorkflowViolation::CategoryLeftEmpty(category))
        }
    }

    fn touch(&mut self, now: Timestamp) {
        self.revision += 1;
        self.updated_at = now;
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
        workflow.remove_status(blocked, change()).unwrap();
        assert_eq!(workflow.revision(), 3);
    }

    #[test]
    fn a_refused_change_leaves_the_workflow_as_it_was() {
        let mut workflow = scrum(Language::Spanish);
        let before = workflow.clone();
        let to_do = id_of(&workflow, "Por hacer");
        assert_eq!(
            workflow.remove_status(to_do, change()),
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
}
