//! Changing and deleting many issues of the list at once (E8-4, D88): the
//! selection, the two dialogs and what each answer does to the page.

use std::collections::{HashMap, HashSet};

use super::{App, Command, Screen, Ticket};
use crate::gateway::{
    AccountId, BoardIssue, ChangedIssues, DeletedIssues, Failure, GatewayError, IssueId,
    IssuesChange, Priority, ProjectId, RefusedIssue, StatusId,
};
use crate::screens::account::Loadable;
use crate::screens::board::{IssueEditError, IssuePanelTab, labels_of};
use crate::screens::bulk::{
    BulkDialog, BulkError, BulkSaid, ChangeForm, DrawnSelection, Refusal, Refused, Sending,
};
use crate::screens::project::{ProjectPage, ProjectTab, ProjectView};

impl App {
    /// The list on screen, for whoever may select in it: whoever writes
    /// (`DeleteIssues` goes to the same roles).
    fn selecting_page(&mut self) -> Option<&mut ProjectPage> {
        self.project_page_mut()
            .filter(|page| page.tab == ProjectTab::List && page.writes())
    }

    pub(super) fn toggle_row_selection(&mut self, issue: IssueId) -> Vec<Command> {
        let Some(page) = self.selecting_page() else {
            return Vec::new();
        };
        if page.list.bulk.selected.contains(&issue) {
            page.list.bulk.deselect([&issue]);
        } else if page.board.issue(&issue).is_some()
            && page
                .list
                .result()
                .is_some_and(|found| found.contains(&issue))
        {
            page.list.bulk.select([issue]);
        }
        Vec::new()
    }

    /// The rows drawn, all of them; or none, if all of them already are.
    pub(super) fn toggle_drawn_selection(&mut self) -> Vec<Command> {
        let Some(page) = self.selecting_page() else {
            return Vec::new();
        };
        let drawn: Vec<IssueId> = page
            .list_rows()
            .iter()
            .map(|issue| issue.id.clone())
            .collect();
        if DrawnSelection::of(&drawn, &page.list.bulk.selected) == DrawnSelection::All {
            page.list.bulk.deselect(&drawn);
        } else {
            page.list.bulk.select(drawn);
        }
        Vec::new()
    }

    /// «Seleccionar las N de la consulta»: those drawn and those not yet.
    pub(super) fn select_found(&mut self) -> Vec<Command> {
        let Some(page) = self.selecting_page() else {
            return Vec::new();
        };
        let known: HashSet<&IssueId> = page.board.issues().iter().map(|issue| &issue.id).collect();
        let found: Vec<IssueId> = page
            .list
            .result()
            .unwrap_or_default()
            .iter()
            .filter(|id| known.contains(id))
            .cloned()
            .collect();
        page.list.bulk.select(found);
        Vec::new()
    }

    pub(super) fn clear_selection(&mut self) -> Vec<Command> {
        if let Some(page) = self.selecting_page() {
            page.list.bulk.clear_selection();
        }
        Vec::new()
    }

    /// Opens a dialog about the selection, one change at a time.
    pub(super) fn open_bulk(&mut self, dialog: BulkDialog) -> Vec<Command> {
        if let Some(page) = self.selecting_page() {
            let bulk = &mut page.list.bulk;
            if !bulk.selected.is_empty() && bulk.dialog.is_none() && bulk.sending.is_none() {
                bulk.error = None;
                // So closing it goes back to the button, not to an old answer.
                bulk.said = None;
                bulk.dialog = Some(dialog);
            }
        }
        Vec::new()
    }

    pub(super) fn close_bulk_dialog(&mut self) -> Vec<Command> {
        if let Some(page) = self.selecting_page()
            && page.list.bulk.sending.is_none()
        {
            page.list.bulk.dialog = None;
            page.list.bulk.error = None;
        }
        Vec::new()
    }

    /// Changes the form of «Cambiar» while nothing is on its way.
    fn edit_bulk(&mut self, edit: impl FnOnce(&mut ChangeForm)) -> Vec<Command> {
        if let Some(page) = self.selecting_page() {
            let bulk = &mut page.list.bulk;
            if bulk.sending.is_none()
                && let Some(BulkDialog::Change(form)) = &mut bulk.dialog
            {
                edit(form);
                bulk.error = None;
            }
        }
        Vec::new()
    }

    pub(super) fn choose_bulk_status(&mut self, status: Option<StatusId>) -> Vec<Command> {
        self.edit_bulk(|form| form.change.status = status)
    }

    pub(super) fn choose_bulk_assignee(
        &mut self,
        assignee: Option<Option<AccountId>>,
    ) -> Vec<Command> {
        self.edit_bulk(|form| form.change.assignee = assignee)
    }

    pub(super) fn choose_bulk_priority(
        &mut self,
        priority: Option<Option<Priority>>,
    ) -> Vec<Command> {
        self.edit_bulk(|form| form.change.priority = priority)
    }

    pub(super) fn choose_bulk_sprint(&mut self, sprint: Option<Option<String>>) -> Vec<Command> {
        self.edit_bulk(|form| form.change.sprint = sprint)
    }

    pub(super) fn choose_bulk_version(&mut self, version: Option<Option<String>>) -> Vec<Command> {
        self.edit_bulk(|form| form.change.version = version)
    }

    pub(super) fn type_added_labels(&mut self, labels: String) -> Vec<Command> {
        self.edit_bulk(|form| form.added = labels)
    }

    pub(super) fn type_removed_labels(&mut self, labels: String) -> Vec<Command> {
        self.edit_bulk(|form| form.removed = labels)
    }

    pub(super) fn submit_bulk_change(&mut self) -> Vec<Command> {
        let Some(page) = self.selecting_page() else {
            return Vec::new();
        };
        let change = match &page.list.bulk.dialog {
            Some(BulkDialog::Change(form)) if !form.is_empty() => IssuesChange {
                add_labels: labels_of(&form.added),
                remove_labels: labels_of(&form.removed),
                ..form.change.clone()
            },
            _ => return Vec::new(),
        };
        self.send_bulk(Some(change))
    }

    pub(super) fn confirm_bulk_deletion(&mut self) -> Vec<Command> {
        if self
            .selecting_page()
            .is_none_or(|page| page.list.bulk.dialog != Some(BulkDialog::Delete))
        {
            return Vec::new();
        }
        self.send_bulk(None)
    }

    /// Sends the selection once, in the order of the list: a change, or
    /// without one its deletion.
    fn send_bulk(&mut self, change: Option<IssuesChange>) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.selecting_page() else {
            return Vec::new();
        };
        if page.list.bulk.sending.is_some() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let keys: HashMap<&IssueId, &str> = page
            .board
            .issues()
            .iter()
            .map(|issue| (&issue.id, issue.key.as_str()))
            .collect();
        let keys: Vec<(IssueId, String)> = page
            .list
            .result()
            .unwrap_or_default()
            .iter()
            .filter(|id| page.list.bulk.selected.contains(id))
            .filter_map(|id| Some((id.clone(), (*keys.get(id)?).to_owned())))
            .collect();
        if keys.is_empty() {
            return Vec::new();
        }
        let issues: Vec<IssueId> = keys.iter().map(|(id, _)| id.clone()).collect();
        let bulk = &mut page.list.bulk;
        bulk.error = None;
        bulk.said = None;
        bulk.sending = Some(Sending { ticket, keys });
        self.sent_bulk
            .retain(|(sent, _)| sent.0 > self.session_began);
        self.sent_bulk.push((ticket, project.clone()));
        vec![match change {
            Some(change) => Command::ChangeIssues(ticket, organization, project, issues, change),
            None => Command::DeleteIssues(ticket, organization, project, issues),
        }]
    }

    pub(super) fn bulk_changed(
        &mut self,
        ticket: Ticket,
        answer: Result<ChangedIssues, GatewayError>,
    ) -> Vec<Command> {
        let (sent, project) = match self.bulk_answered(ticket, answer.as_ref().err()) {
            Answered::Ours(sent, project) => (sent, project),
            Answered::Other(commands) => return commands,
        };
        let answer = match answer {
            Ok(answer) => answer,
            Err(error) => return self.bulk_failed(&error),
        };
        let done = answer.issues.len();
        let mut commands = self.take_changed(&project, answer.issues);
        let (refused, reload) = self.take_refused(sent, answer.failed);
        if let Some(bulk) = self.bulk_mut() {
            bulk.said = Some(BulkSaid::Changed { done, refused });
        }
        commands.extend(reload);
        commands
    }

    pub(super) fn bulk_deleted(
        &mut self,
        ticket: Ticket,
        answer: Result<DeletedIssues, GatewayError>,
    ) -> Vec<Command> {
        let (sent, _) = match self.bulk_answered(ticket, answer.as_ref().err()) {
            Answered::Ours(sent, project) => (sent, project),
            Answered::Other(commands) => return commands,
        };
        let answer = match answer {
            Ok(answer) => answer,
            Err(error) => return self.bulk_failed(&error),
        };
        let done = answer.deleted.len();
        let mut commands = self.take_deleted(answer.deleted);
        let (refused, reload) = self.take_refused(sent, answer.failed);
        if let Some(bulk) = self.bulk_mut() {
            bulk.said = Some(BulkSaid::Deleted { done, refused });
        }
        commands.extend(reload);
        commands
    }

    fn bulk_mut(&mut self) -> Option<&mut crate::screens::bulk::Bulk> {
        self.project_page_mut().map(|page| &mut page.list.bulk)
    }

    /// Whether the page open is the one that sent `ticket`. If it is not,
    /// its board may show the issues as they were before.
    fn bulk_answered(&mut self, ticket: Ticket, error: Option<&GatewayError>) -> Answered {
        if let Some(error) = error
            && self.ended(ticket, error)
        {
            return Answered::Other(Vec::new());
        }
        let project = self
            .sent_bulk
            .iter()
            .position(|(sent, _)| *sent == ticket)
            .map(|index| self.sent_bulk.remove(index).1);
        let sending = self
            .bulk_mut()
            .and_then(|bulk| bulk.sending.take_if(|sending| sending.ticket == ticket));
        match (sending, project) {
            (Some(sending), Some(project)) => Answered::Ours(sending, project),
            (_, Some(project)) if error.is_none_or(may_be_done) => {
                Answered::Other(self.reload_issues_if_open(&project, ticket))
            }
            _ => Answered::Other(Vec::new()),
        }
    }

    /// The issues as they were stored take their places, never over a later
    /// revision the page read since. A read started before the change would
    /// show them as they were, so it is left behind and asked again.
    fn take_changed(&mut self, project: &ProjectId, issues: Vec<BoardIssue>) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if page.project.id != *project {
            return Vec::new();
        }
        let board = &mut page.board;
        let stale = board.issues_loading.take().is_some();
        // An open history would miss the change (D50).
        let history_open = board.panel.as_ref().is_some_and(|panel| {
            panel.tab == IssuePanelTab::History
                && issues.iter().any(|issue| issue.id == panel.issue)
        });
        let mut stored: HashMap<IssueId, BoardIssue> = issues
            .into_iter()
            .map(|issue| (issue.id.clone(), issue))
            .collect();
        if let Loadable::Loaded(known) = &mut board.issues {
            for issue in known {
                if let Some(now) = stored.remove(&issue.id)
                    && issue.revision < now.revision
                {
                    *issue = now;
                }
            }
        }
        let mut commands = if stale {
            self.load_issues()
        } else {
            Vec::new()
        };
        if history_open {
            commands.extend(self.load_issue_history());
        }
        commands
    }

    /// The deleted issues leave the page, as after deleting one (D48).
    fn take_deleted(&mut self, deleted: Vec<IssueId>) -> Vec<Command> {
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        let deleted: HashSet<IssueId> = deleted.into_iter().collect();
        let stale = board.issues_loading.take().is_some();
        if board
            .panel
            .as_ref()
            .is_some_and(|panel| deleted.contains(&panel.issue))
        {
            board.panel = None;
        }
        if let Loadable::Loaded(issues) = &mut board.issues {
            issues.retain(|issue| !deleted.contains(&issue.id));
        }
        if stale {
            self.load_issues()
        } else {
            Vec::new()
        }
    }

    /// Closes the dialog and leaves selected only what was refused. Also
    /// reads again what a reason says has changed.
    fn take_refused(
        &mut self,
        sent: Sending,
        failed: Vec<RefusedIssue>,
    ) -> (Vec<Refused>, Vec<Command>) {
        let mut codes: HashMap<IssueId, String> = failed
            .into_iter()
            .map(|refused| (refused.issue, refused.code))
            .collect();
        let mut done = Vec::new();
        let mut refused = Vec::new();
        for (id, key) in sent.keys {
            match codes.remove(&id) {
                Some(code) => refused.push(Refused {
                    id,
                    key,
                    reason: Refusal::of(&code),
                }),
                None => done.push(id),
            }
        }
        if let Some(bulk) = self.bulk_mut() {
            bulk.dialog = None;
            bulk.deselect(&done);
        }
        let commands = self.read_after(&refused);
        (refused, commands)
    }

    fn read_after(&mut self, refused: &[Refused]) -> Vec<Command> {
        let said = |reason: Refusal| refused.iter().any(|refused| refused.reason == reason);
        // The board brings the issues, the sprints and the versions.
        if said(Refusal::StatusGone) {
            return self.load_board();
        }
        let sprint = said(Refusal::Edit(IssueEditError::SprintUnavailable));
        let version = said(Refusal::Edit(IssueEditError::VersionUnavailable));
        let mut commands = Vec::new();
        if sprint {
            commands.extend(self.load_sprints());
        }
        if version {
            commands.extend(self.load_versions());
        }
        if sprint
            || version
            || said(Refusal::ChangedMeanwhile)
            || said(Refusal::Gone)
            || said(Refusal::HasChildren)
        {
            commands.extend(self.load_issues());
        }
        commands
    }

    /// The whole request was refused, or got no answer.
    fn bulk_failed(&mut self, error: &GatewayError) -> Vec<Command> {
        let Some(bulk) = self.bulk_mut() else {
            return Vec::new();
        };
        // It may have been done: never sent again by itself; the issues are
        // read to show what was.
        if may_be_done(error) {
            bulk.dialog = None;
            bulk.said = Some(match error.failure() {
                Failure::Unreachable => BulkSaid::Unreachable,
                failure => BulkSaid::Failed(failure),
            });
            let mut commands = self.load_issues();
            commands.extend(self.reload_open_history());
            return commands;
        }
        match error.code() {
            Some("not_allowed") => {
                bulk.clear_selection();
                bulk.dialog = None;
                bulk.said = Some(BulkSaid::Failed(error.failure()));
                return self.refresh_project();
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                return Vec::new();
            }
            _ => {}
        }
        // The tab may have been left, and its dialog with it.
        if bulk.dialog.is_none() {
            bulk.said = Some(BulkSaid::Failed(error.failure()));
            return Vec::new();
        }
        bulk.error = Some(match error.code() {
            Some("too_many_requests") => BulkError::TooFast,
            Some("no_change") => BulkError::NoChange,
            Some("too_many_issues") => BulkError::TooMany,
            Some("no_issues") => BulkError::NoIssues,
            _ => BulkError::Failed(error.failure()),
        });
        Vec::new()
    }
}

/// What an answer to a change or deletion of many is to the page open.
enum Answered {
    Ours(Sending, ProjectId),
    Other(Vec<Command>),
}

/// Whether some of it may be stored: no answer, or a failure of the system,
/// which stops halfway and keeps what was done.
pub(super) fn may_be_done(error: &GatewayError) -> bool {
    error.outcome_unknown() || matches!(error.failure(), Failure::System { .. })
}
