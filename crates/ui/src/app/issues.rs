//! The issues on the board of a project: its cards, the modal that creates
//! one (E4-1, D44), the panel that edits one (E4-2), its status selector
//! (E4-3), its deletion (E4-8) and dragging cards (E5-4).

use super::{App, Command, Screen, Ticket};
use crate::gateway::{
    BoardIssue, GatewayError, IssueEdit, IssueId, IssueType, NewIssue, OrganizationId, ProjectId,
    StatusId,
};
use crate::gateway::{IssueComment, IssueHistoryPage, IssueWatcher, Placement};
use crate::screens::account::Loadable;
use crate::screens::board::{
    Board, BoardScope, CardMove, CardMoveNotice, EpicFilter, IssueCommentError, IssueCommentNotice,
    IssueDeleteNotice, IssueEditError, IssueEditForm, IssueEditNotice, IssueFormNotice,
    IssueMoveNotice, IssuePanel, IssuePanelTab, IssueTitleError, IssueWatchNotice, NewIssueForm,
    ParentError, is_subtask_of,
};
use crate::screens::project::ProjectView;

/// Reads of the workflow in a row for an issue in a status it lacks.
const UNKNOWN_READS: u8 = 2;

/// How long the board waits before reading the issues again while the
/// unfinished issues of a sprint just closed have not moved (E6-3, D56).
pub(super) const RELEASE_WAIT_MS: u32 = 400;

/// How many reads wait for them that short. After them the wait doubles,
/// up to [`RELEASE_MAX_WAIT_MS`], while the sprint is known to be closed:
/// its unfinished issues are left out of the board until they move (D58).
pub(super) const RELEASE_READS: u8 = 5;

/// The longest wait between two of those reads.
pub(super) const RELEASE_MAX_WAIT_MS: u32 = 15_000;

/// How long the board waits before the read that follows `reads` reads.
fn release_wait_ms(reads: u8) -> u32 {
    match reads.checked_sub(RELEASE_READS) {
        None => RELEASE_WAIT_MS,
        Some(after) => {
            let doublings = u32::from(after).saturating_add(1).min(8);
            RELEASE_WAIT_MS
                .saturating_mul(1 << doublings)
                .min(RELEASE_MAX_WAIT_MS)
        }
    }
}

impl App {
    /// Asks for the issues of the project open. A read already on its way
    /// is left behind: it may have started before what this one is asked
    /// for, so only the newest answer is taken.
    pub(super) fn load_issues(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        page.board.issues_loading = Some(ticket);
        vec![Command::LoadIssues(ticket, organization, project)]
    }

    pub(super) fn issues_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<BoardIssue>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        if board.issues_loading != Some(ticket) {
            return Vec::new();
        }
        board.issues_loading = None;
        match answer {
            Ok(issues) => {
                // Only a form told that the issue changed meanwhile moves to
                // the new revision; any other read leaves it where it opened,
                // so that a save never overwrites what it has not seen (E4-2).
                if let Some(panel) = board.panel.as_mut()
                    && let Some(form) = panel.form.as_mut()
                    && !form.is_sending()
                    && form.notice == Some(IssueEditNotice::ChangedMeanwhile)
                    && let Some(now) = issues.iter().find(|issue| issue.id == panel.issue)
                {
                    form.reconcile(now);
                }
                board.issues = Loadable::Loaded(issues);
                // An issue in a sprint the list does not have: it may be a
                // new one, so the list is read again before leaving the
                // issue out (D58).
                let unlisted = board.issues_read_with(ticket);
                if board.is_moving_an_issue() {
                    board.read_while_moving = true;
                }
                // A card that got no answer: once the board shows it where
                // it was dropped, it did move and its notice goes (D54).
                if let Some(unsure) = board.unsure_move.take() {
                    if board.shows_dropped(&unsure) {
                        board.card_move_notice = None;
                    } else {
                        board.unsure_move = Some(unsure);
                    }
                }
                self.timeline_read();
                let mut commands = self.wait_for_release();
                commands.extend(self.read_unknown_statuses());
                if unlisted {
                    commands.extend(self.read_sprints_after(ticket));
                }
                commands.extend(self.open_told_issue().unwrap_or_default());
                self.issue_to_open = None;
                return commands;
            }
            // Issues already shown stay; only a board without them says it.
            Err(_) => {
                if !matches!(board.issues, Loadable::Loaded(_)) {
                    board.issues = Loadable::Failed;
                }
            }
        }
        Vec::new()
    }

    /// Reads the sprints again, unless a read asked for after the issues
    /// read with `issues` is already on its way (D58).
    fn read_sprints_after(&mut self, issues: Ticket) -> Vec<Command> {
        let on_its_way = self
            .project_page_mut()
            .and_then(|page| page.sprints_loading)
            .is_some_and(|sprints| sprints > issues);
        if on_its_way {
            Vec::new()
        } else {
            self.load_sprints()
        }
    }

    /// After closing a sprint (E6-3, D56): while a read still shows an
    /// unfinished issue in it, the server has not moved it yet, and the
    /// issues are read again after a short wait, a few times at most.
    fn wait_for_release(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        let Some((sprint, reads)) = board.released.take() else {
            return Vec::new();
        };
        if !board.awaits_release(&sprint) {
            return Vec::new();
        }
        // A close without an answer that was not saved: after the short
        // reads the sprint is still in the list, and the wait ends (D56).
        if reads >= RELEASE_READS && !board.is_closed(&sprint) {
            return Vec::new();
        }
        let millis = release_wait_ms(reads);
        board.released = Some((sprint, reads.saturating_add(1)));
        board.release_wait = Some(ticket);
        vec![Command::Wait(ticket, millis)]
    }

    pub(super) fn open_new_issue(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.writes() || page.board.creating.is_some() {
            return Vec::new();
        }
        page.board.created = None;
        page.board.creating = Some(NewIssueForm::new());
        Vec::new()
    }

    /// Changes the form while nothing is on its way.
    pub(super) fn edit_new_issue(&mut self, edit: impl FnOnce(&mut NewIssueForm)) -> Vec<Command> {
        if let Some(form) = self
            .board_mut()
            .and_then(|board| board.creating.as_mut())
            .filter(|form| form.pending.is_none())
        {
            edit(form);
        }
        Vec::new()
    }

    /// A parent that does not fit the new type is cleared (D44).
    pub(super) fn choose_issue_type(&mut self, issue_type: IssueType) -> Vec<Command> {
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        let fits = |parent: &crate::gateway::IssueId| {
            board
                .parent_options(issue_type)
                .iter()
                .any(|option| option.id == *parent)
        };
        let keep = board
            .creating
            .as_ref()
            .and_then(|form| form.parent.as_ref())
            .is_some_and(fits);
        self.edit_new_issue(|form| {
            form.issue_type = issue_type;
            form.parent_error = None;
            if !keep {
                form.parent = None;
            }
        })
    }

    pub(super) fn close_new_issue(&mut self) -> Vec<Command> {
        if let Some(board) = self.board_mut()
            && board
                .creating
                .as_ref()
                .is_some_and(|form| form.pending.is_none())
        {
            board.creating = None;
        }
        Vec::new()
    }

    /// Checks the title and the parent of a subtask, and sends it once.
    pub(super) fn submit_new_issue(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(form) = page.board.creating.as_mut() else {
            return Vec::new();
        };
        if form.pending.is_some() {
            return Vec::new();
        }
        form.notice = None;
        form.title_error = form
            .title
            .trim()
            .is_empty()
            .then_some(IssueTitleError::Missing);
        form.parent_error = (form.issue_type == IssueType::Subtask && form.parent.is_none())
            .then_some(ParentError::Missing);
        if form.title_error.is_some() || form.parent_error.is_some() {
            return Vec::new();
        }
        form.pending = Some(ticket);
        let issue = NewIssue {
            issue_type: form.issue_type,
            title: form.title.clone(),
            description: (!form.description.is_empty()).then(|| form.description.clone()),
            parent: form
                .parent
                .clone()
                .filter(|_| form.issue_type != IssueType::Epic),
        };
        // Remembered with its project: if the page is left before the
        // answer, the board of that project open then reads the issues.
        self.sent_issues
            .retain(|(sent, _)| sent.0 > self.session_began);
        self.sent_issues.push((ticket, project.clone()));
        vec![Command::CreateIssue(ticket, organization, project, issue)]
    }

    pub(super) fn issue_created(
        &mut self,
        ticket: Ticket,
        answer: Result<BoardIssue, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let sent = self
            .sent_issues
            .iter()
            .position(|(sent, _)| *sent == ticket)
            .map(|index| self.sent_issues.remove(index).1);
        // Created, or maybe created: the server did not answer.
        let may_exist = answer
            .as_ref()
            .err()
            .is_none_or(GatewayError::outcome_unknown);
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        let owned = board
            .creating
            .as_ref()
            .is_some_and(|form| form.pending == Some(ticket));
        if !owned {
            // Sent from a page that is gone: the board of the same project
            // open now may have read its issues before it was created. A
            // form opened there since is not touched.
            return match sent {
                Some(project) if may_exist => self.reload_issues_if_open(&project, ticket),
                _ => Vec::new(),
            };
        }
        let error = match answer {
            Ok(issue) => {
                board.creating = None;
                board.created = Some(issue.key.clone());
                // A new issue is born in the backlog (D40): with the board on
                // the active sprint it would not be seen, so the board shows
                // every issue (E6-2, D55). One in a closed sprint is seen in
                // none (D58), so the board stays as it was.
                if !board.shows(&issue) && !board.in_closed_sprint(&issue) {
                    board.scope = BoardScope::All;
                }
                // Nor would the backlog view show it with another epic chosen
                // (D95).
                if Board::listed_in_backlog(&issue) && !board.epic_filter().lets_through(&issue) {
                    board.epic = EpicFilter::All;
                }
                // A read started before this answer would not bring it.
                let stale = board.issues_loading.take().is_some();
                let shown = match &mut board.issues {
                    Loadable::Loaded(issues) => {
                        issues.retain(|known| known.id != issue.id);
                        issues.push(issue);
                        issues.sort_by_key(|issue| issue.number);
                        true
                    }
                    _ => false,
                };
                // The issue created is checked now, with the list shown: the
                // read asked for again may fail.
                let mut commands = if stale || !shown {
                    self.load_issues()
                } else {
                    Vec::new()
                };
                commands.extend(self.read_unknown_statuses());
                return commands;
            }
            Err(error) => error,
        };
        let Some(form) = board.creating.as_mut() else {
            return Vec::new();
        };
        form.pending = None;
        // It may have been created: never sent again by itself; the issues
        // are read to show it if it was.
        if error.outcome_unknown() {
            form.notice = Some(match error {
                GatewayError::Unreachable => IssueFormNotice::Unreachable,
                GatewayError::Code { .. } => IssueFormNotice::Failed(error.failure()),
            });
            return self.load_issues();
        }
        match error.code() {
            Some("issue_title_missing") => form.title_error = Some(IssueTitleError::Missing),
            Some("issue_title_too_long") => form.title_error = Some(IssueTitleError::TooLong),
            Some("subtask_without_parent") => form.parent_error = Some(ParentError::Missing),
            Some(
                "parent_not_found"
                | "parent_not_epic"
                | "subtask_parent_not_allowed"
                | "epic_with_parent",
            ) => {
                form.parent_error = Some(ParentError::NoLongerFits);
                form.parent = None;
                return self.load_issues();
            }
            // Its first to-do status was being removed (D42): the board is
            // read again, with what was typed kept, to try again.
            Some("changed_meanwhile") => {
                form.notice = Some(IssueFormNotice::ChangedMeanwhile);
                return self.load_board();
            }
            Some("workflow_not_prepared") => form.notice = Some(IssueFormNotice::Preparing),
            // The role changed: the project is asked for again, and the
            // page is built again for the new role.
            Some("not_allowed") => {
                board.creating = None;
                return self.refresh_project();
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
            }
            Some(_) | None => form.notice = Some(IssueFormNotice::Failed(error.failure())),
        }
        Vec::new()
    }

    /// An issue in a status the board does not show yet (someone added it
    /// meanwhile): the workflow is read again (D44). A read already on its
    /// way may have started before that status, so it is left behind; only
    /// a change on its way is waited for, as it answers with the workflow.
    /// At most two reads in a row, so a status that never comes is no loop.
    pub(super) fn read_unknown_statuses(&mut self) -> Vec<Command> {
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        if board.is_sending() || !matches!(board.workflow, Loadable::Loaded(_)) {
            return Vec::new();
        }
        if !board.has_unknown_statuses() {
            board.unknown_reads = 0;
            board.clear_unknown_column();
            return Vec::new();
        }
        if board.unknown_reads >= UNKNOWN_READS {
            // Said, with «Reintentar», instead of asking again by itself.
            board.mark_unknown_column();
            return Vec::new();
        }
        board.unknown_reads += 1;
        self.load_workflow()
    }

    /// Reads the issues again if the board of `project` is open in the
    /// session that sent `ticket`.
    pub(super) fn reload_issues_if_open(
        &mut self,
        project: &ProjectId,
        ticket: Ticket,
    ) -> Vec<Command> {
        if ticket.0 <= self.session_began {
            return Vec::new();
        }
        match self.project_page_mut() {
            Some(page) if page.project.id == *project => self.load_issues(),
            _ => Vec::new(),
        }
    }

    // The panel of an issue (E4-2)

    /// Opens the panel of an issue; only one modal at a time. The members are
    /// read if they are not yet, for the names of the assignees.
    pub(super) fn open_issue_panel(&mut self, issue: IssueId) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if page.board.creating.is_some() {
            return Vec::new();
        }
        page.board.panel = Some(IssuePanel::view(issue));
        let members_loaded = matches!(page.members, Loadable::Loaded(_));
        let loading = page.loading.is_some();
        let mut commands = Vec::new();
        if !members_loaded && !loading {
            commands.extend(self.load_project_members());
        }
        commands.extend(self.load_issue_comments());
        commands.extend(self.load_attachments());
        commands.extend(self.load_issue_watchers());
        commands.extend(self.load_issue_github());
        commands
    }

    /// Closes the panel, unless an edit is on its way.
    pub(super) fn close_issue_panel(&mut self) -> Vec<Command> {
        if let Some(board) = self.board_mut()
            && !board.panel.as_ref().is_some_and(|panel| {
                panel.is_deleting()
                    || panel.is_sending_comment()
                    // A file on its way, or one being removed (E4-6).
                    || panel.is_attaching()
                    || panel.is_removing_attachment()
                    // A watch change on its way: its answer re-reads the
                    // watchers of this panel (D50).
                    || panel.is_saving_watch()
                    || panel.form().is_some_and(|form| form.is_sending())
            })
        {
            board.panel = None;
        }
        Vec::new()
    }

    /// Starts editing the issue of the panel, if the person may write in the
    /// project (D44, E4-2).
    pub(super) fn start_editing_issue(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.writes() {
            return Vec::new();
        }
        let Some(issue_id) = page.board.panel.as_ref().map(|panel| panel.issue.clone()) else {
            return Vec::new();
        };
        let Some(issue) = page.board.issue(&issue_id).cloned() else {
            return Vec::new();
        };
        if let Some(panel) = page.board.panel.as_mut() {
            panel.form = Some(IssueEditForm::of(&issue));
        }
        // The form offers the versions (E7-1, D84): read again if they could
        // not be, or if the issue is in one created since.
        let versions = &page.versions;
        let lacks_versions = versions.list.loaded().is_none()
            || issue
                .version
                .as_deref()
                .is_some_and(|version| versions.find(version).is_none());
        if lacks_versions && versions.loading.is_none() {
            return self.load_versions();
        }
        Vec::new()
    }

    /// Leaves the edit form without saving: the panel shows the issue again.
    pub(super) fn cancel_editing_issue(&mut self) -> Vec<Command> {
        if let Some(panel) = self.board_mut().and_then(|board| board.panel.as_mut())
            && !panel.form.as_ref().is_some_and(|form| form.is_sending())
        {
            panel.form = None;
        }
        Vec::new()
    }

    /// Changes the edit form while nothing is on its way.
    pub(super) fn edit_issue_form(
        &mut self,
        edit: impl FnOnce(&mut IssueEditForm),
    ) -> Vec<Command> {
        if let Some(form) = self
            .board_mut()
            .and_then(|board| board.panel.as_mut())
            .and_then(|panel| panel.form.as_mut())
            .filter(|form| !form.is_sending())
        {
            edit(form);
        }
        Vec::new()
    }

    /// Checks what the interface checks without asking, and sends the edit once
    /// (E4-2).
    pub(super) fn submit_issue_edit(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(issue_id) = page.board.panel.as_ref().map(|panel| panel.issue.clone()) else {
            return Vec::new();
        };
        let Some(issue) = page.board.issue(&issue_id).cloned() else {
            return Vec::new();
        };
        let listed: Vec<IssueId> = page
            .board
            .issues()
            .iter()
            .map(|issue| issue.id.clone())
            .collect();
        let Some(form) = page
            .board
            .panel
            .as_mut()
            .and_then(|panel| panel.form.as_mut())
        else {
            return Vec::new();
        };
        if form.pending.is_some() {
            return Vec::new();
        }
        form.notice = None;
        form.error = None;
        if form.title.trim().is_empty() {
            form.error = Some(IssueEditError::TitleMissing);
        }
        if form.error.is_none() {
            form.error = form.points_value().err();
        }
        if form.error.is_none() && issue.issue_type == IssueType::Subtask && form.parent.is_none() {
            form.error = Some(IssueEditError::ParentMissing);
        }
        if form.error.is_some() {
            return Vec::new();
        }
        let points = form.points_value().ok().flatten();
        // One deleted meanwhile blocks nothing: the server refused it, and
        // the issues were read again (E4-9).
        form.blocked_by.retain(|blocker| listed.contains(blocker));
        // The revision the form opened from, not the one a later read put on
        // the board: with the latter, the values typed would overwrite what
        // changed in between (E4-2).
        let edit = IssueEdit {
            revision: form.revision,
            title: form.title.trim().to_owned(),
            description: (!form.description.is_empty()).then(|| form.description.clone()),
            parent: form.parent.clone(),
            assignee: form.assignee.clone(),
            priority: form.priority,
            points,
            labels: form.labels_value(),
            start_date: IssueEditForm::date_value(&form.start_date),
            due_date: IssueEditForm::date_value(&form.due_date),
            sprint: form.sprint.clone(),
            version: form.version.clone(),
            blocked_by: (form.blocked_by != form.opened.blocked_by)
                .then(|| form.blocked_by.clone()),
        };
        form.pending = Some(ticket);
        self.sent_edits
            .retain(|(sent, _)| sent.0 > self.session_began);
        self.sent_edits.push((ticket, project.clone()));
        vec![Command::EditIssue(
            ticket,
            organization,
            project,
            issue_id,
            edit,
        )]
    }

    pub(super) fn issue_edited(
        &mut self,
        ticket: Ticket,
        answer: Result<BoardIssue, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let sent = self
            .sent_edits
            .iter()
            .position(|(sent, _)| *sent == ticket)
            .map(|index| self.sent_edits.remove(index).1);
        let may_exist = answer
            .as_ref()
            .err()
            .is_none_or(GatewayError::outcome_unknown);
        if self.saves_dates(ticket) {
            return self.dates_saved(answer);
        }
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let owned = page
            .board
            .panel
            .as_ref()
            .and_then(IssuePanel::form)
            .is_some_and(|form| form.pending == Some(ticket));
        if !owned {
            // Sent from a page that is gone: the board of the same project open
            // now may show the issue as it was before the edit.
            return match sent {
                Some(project) if may_exist => {
                    // A panel opened again may show a history read without it.
                    let mut commands = self.reload_issues_if_open(&project, ticket);
                    if !commands.is_empty() {
                        commands.extend(self.reload_open_history());
                    }
                    commands
                }
                _ => Vec::new(),
            };
        }
        let error = match answer {
            Ok(issue) => {
                if let Some(panel) = page.board.panel.as_mut() {
                    panel.form = None;
                }
                return self.take_edited(issue);
            }
            Err(error) => error,
        };
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        let Some(form) = panel.form.as_mut() else {
            return Vec::new();
        };
        form.pending = None;
        // It may have been saved: never sent again by itself; the issues are
        // read to show it if it was.
        if error.outcome_unknown() {
            form.notice = Some(match error {
                GatewayError::Unreachable => IssueEditNotice::Unreachable,
                GatewayError::Code { .. } => IssueEditNotice::Failed(error.failure()),
            });
            let mut commands = self.load_issues();
            commands.extend(self.reload_open_history());
            return commands;
        }
        match error.code() {
            // The role changed: the project is asked for again, and the panel
            // goes with it.
            Some("not_allowed") => {
                page.board.panel = None;
                self.refresh_project()
            }
            // Another edit won: the issues are read again, with what was typed
            // kept, so the person can try again.
            Some("changed_meanwhile") => {
                form.notice = Some(IssueEditNotice::ChangedMeanwhile);
                self.load_issues()
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Some("issue_not_found") => {
                page.board.panel = None;
                self.load_issues()
            }
            code => {
                form.error = IssueEditError::of(code);
                if form.error == Some(IssueEditError::ParentNoLongerFits) {
                    form.parent = None;
                    return self.load_issues();
                }
                if matches!(
                    form.error,
                    Some(IssueEditError::BlockerGone | IssueEditError::BlockedInCircle)
                ) {
                    // What the board knows of the others is old (E4-9).
                    return self.load_issues();
                }
                if form.error == Some(IssueEditError::SprintUnavailable) {
                    // The sprint was closed or is gone (E6-2, D55): the form
                    // goes back to the sprint the issue has, and the sprints
                    // and the issues are read again.
                    form.sprint = form.opened.sprint.clone();
                    let mut commands = self.load_sprints();
                    commands.extend(self.load_issues());
                    return commands;
                }
                if form.error == Some(IssueEditError::VersionUnavailable) {
                    // It was released or is gone (E7-1, D84), as above.
                    form.version = form.opened.version.clone();
                    let mut commands = self.load_versions();
                    commands.extend(self.load_issues());
                    return commands;
                }
                if form.error.is_none() {
                    form.notice = Some(IssueEditNotice::Failed(error.failure()));
                }
                Vec::new()
            }
        }
    }

    /// The issue as it was saved takes its place on the board.
    pub(super) fn take_edited(&mut self, issue: BoardIssue) -> Vec<Command> {
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        // A read started before the edit would show the issue as it was
        // before it: it is left behind and the issues are asked again (E4-2).
        let stale = board.issues_loading.take().is_some();
        // An open history would miss the edit: it is read again (D50).
        let history_open = board
            .panel
            .as_ref()
            .is_some_and(|panel| panel.tab == IssuePanelTab::History && panel.issue == issue.id);
        if let Loadable::Loaded(issues) = &mut board.issues
            && let Some(known) = issues.iter_mut().find(|known| known.id == issue.id)
        {
            *known = issue;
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

    // The status selector of the panel (E4-3, D47)

    /// Moves the issue of the panel to `to`, from the status the panel shows,
    /// if the person may write in the project, nothing else is on its way and
    /// `to` is offered: once, never again by itself.
    pub(super) fn move_issue(&mut self, to: StatusId) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.writes() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let board = &mut page.board;
        let Some(panel) = board.panel.as_ref() else {
            return Vec::new();
        };
        if panel.is_busy() || panel.is_editing() || panel.is_confirming_delete() {
            return Vec::new();
        }
        // One move at a time, from the board, a panel or a page left (D54).
        if board.is_moving_an_issue() {
            return Vec::new();
        }
        let Some(issue) = board.issue(&panel.issue).cloned() else {
            return Vec::new();
        };
        let offered = board.status_options().iter().any(|column| column.id == to);
        if !offered || issue.status == to {
            return Vec::new();
        }
        if let Some(panel) = board.panel.as_mut() {
            panel.moving = Some(ticket);
            panel.move_notice = None;
        }
        self.send_move(
            ticket,
            organization,
            project,
            issue,
            to,
            Placement::Keep,
            None,
        )
    }

    /// «Subir» or «Bajar» in the panel (E5-4, D54): the issue goes right
    /// above the card above it, or right below the card below it, in its
    /// own column, even one being removed. Like the status selector, once,
    /// never again by itself.
    pub(super) fn move_issue_within(&mut self, below: bool) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let allowed = if below {
            page.can_move_down()
        } else {
            page.can_move_up()
        };
        if !allowed {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let board = &mut page.board;
        let Some(panel) = board.panel.as_ref() else {
            return Vec::new();
        };
        let Some(issue) = board.issue(&panel.issue).cloned() else {
            return Vec::new();
        };
        let Some(neighbour) = board.neighbour(&issue.id, below) else {
            return Vec::new();
        };
        let placement = if below {
            Placement::After(neighbour.id.clone())
        } else {
            Placement::Before(neighbour.id.clone())
        };
        if let Some(panel) = board.panel.as_mut() {
            panel.moving = Some(ticket);
            panel.move_notice = None;
        }
        let to = issue.status.clone();
        let seen = page.board.neighbour_status(&placement, &to);
        self.send_move(ticket, organization, project, issue, to, placement, seen)
    }

    // Dragging cards on the board (E5-4, D54)

    /// A card dropped in the gap `gap` of the column `to`, counted among
    /// its cards without the one dragged. It is drawn there at once and its
    /// move is sent once, never again by itself; dropping it where it was
    /// sends nothing.
    pub(super) fn drop_card(&mut self, issue: IssueId, to: StatusId, gap: usize) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.can_drag_cards() || !page.board.can_drop_in(&to) {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let board = &mut page.board;
        let Some(card) = board.issue(&issue).cloned() else {
            return Vec::new();
        };
        let Some((to, placement)) = board.placement(&issue, &to, gap) else {
            return Vec::new();
        };
        let seen = board.neighbour_status(&placement, &to);
        board.card_move = Some(CardMove {
            ticket,
            issue,
            to: to.clone(),
            placement: placement.clone(),
            in_backlog: false,
        });
        board.card_move_notice = None;
        board.unsure_move = None;
        self.send_move(ticket, organization, project, card, to, placement, seen)
    }

    /// A row dropped in the backlog view (E6-4, D57): it lands in the act
    /// where it was dropped, among the rows of its own section, and its new
    /// order goes to the server. Dropped where it was, nothing is asked.
    pub(super) fn drop_backlog_row(&mut self, issue: IssueId, gap: usize) -> Vec<Command> {
        let placement = self
            .project_page_mut()
            .filter(|page| page.can_drag_backlog())
            .and_then(|page| page.board.backlog_placement(&issue, gap));
        match placement {
            Some(placement) => self.rank_backlog_row(issue, placement),
            None => Vec::new(),
        }
    }

    /// «Subir» and «Bajar» of a row of the backlog view (E6-4, D57): one
    /// place within its section, as in the panel of the board (D54).
    pub(super) fn move_backlog_row(&mut self, issue: IssueId, below: bool) -> Vec<Command> {
        let placement = self
            .project_page_mut()
            .filter(|page| page.can_drag_backlog())
            .and_then(|page| page.board.backlog_neighbour(&issue, below))
            .map(|neighbour| {
                if below {
                    Placement::After(neighbour.id.clone())
                } else {
                    Placement::Before(neighbour.id.clone())
                }
            });
        match placement {
            Some(placement) => self.rank_backlog_row(issue, placement),
            None => Vec::new(),
        }
    }

    /// Draws the row where it goes and sends its new order, as a card
    /// dropped on the board: its answer is a move's (D54).
    fn rank_backlog_row(&mut self, issue: IssueId, placement: Placement) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let board = &mut page.board;
        let Some(row) = board.issue(&issue).cloned() else {
            return Vec::new();
        };
        // In a continuous board the neighbour may be in another planned
        // sprint: the server is told where it is seen (E5-3, D100).
        let neighbour_sprint = match &placement {
            Placement::After(neighbour) | Placement::Before(neighbour) => board
                .issue(neighbour)
                .map(|neighbour| neighbour.sprint.clone())
                .filter(|sprint| *sprint != row.sprint),
            Placement::Keep => None,
        };
        board.card_move = Some(CardMove {
            ticket,
            issue: issue.clone(),
            to: row.status,
            placement: placement.clone(),
            in_backlog: true,
        });
        board.card_move_notice = None;
        board.unsure_move = None;
        board.read_while_moving = false;
        self.sent_moves
            .retain(|(sent, _)| sent.0 > self.session_began);
        self.sent_moves.push((ticket, project.clone()));
        vec![Command::RankIssue(
            ticket,
            organization,
            project,
            issue,
            placement,
            neighbour_sprint,
        )]
    }

    /// Sends the move of `issue` from the status it is in, remembering its
    /// project for an answer that arrives once the page is gone.
    #[allow(clippy::too_many_arguments)]
    fn send_move(
        &mut self,
        ticket: Ticket,
        organization: OrganizationId,
        project: ProjectId,
        issue: BoardIssue,
        to: StatusId,
        placement: Placement,
        neighbour_status: Option<StatusId>,
    ) -> Vec<Command> {
        if let Some(board) = self.board_mut() {
            board.read_while_moving = false;
        }
        self.sent_moves
            .retain(|(sent, _)| sent.0 > self.session_began);
        self.sent_moves.push((ticket, project.clone()));
        vec![Command::MoveIssue(
            ticket,
            organization,
            project,
            issue.id,
            issue.status,
            to,
            placement,
            neighbour_status,
        )]
    }

    pub(super) fn issue_moved(
        &mut self,
        ticket: Ticket,
        answer: Result<BoardIssue, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let sent = self
            .sent_moves
            .iter()
            .position(|(sent, _)| *sent == ticket)
            .map(|index| self.sent_moves.remove(index).1);
        let may_exist = answer
            .as_ref()
            .err()
            .is_none_or(GatewayError::outcome_unknown);
        let moved_meanwhile =
            answer.as_ref().err().and_then(GatewayError::code) == Some("changed_meanwhile");
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let owned = page
            .board
            .panel
            .as_ref()
            .is_some_and(|panel| panel.moving == Some(ticket));
        let dropped = page
            .board
            .card_move
            .as_ref()
            .is_some_and(|dropped| dropped.ticket == ticket);
        if dropped {
            return self.card_moved(answer);
        }
        if !owned {
            // Sent from a panel or a page that is gone: the board of the
            // same project open now may show the issue where it was, or
            // where it was before someone else moved it (`changed_meanwhile`).
            return match sent {
                Some(project) if may_exist || moved_meanwhile => {
                    // A panel opened again may show a history read without it.
                    let mut commands = self.reload_issues_if_open(&project, ticket);
                    if !commands.is_empty() {
                        commands.extend(self.reload_open_history());
                    }
                    commands
                }
                _ => Vec::new(),
            };
        }
        if let Some(panel) = page.board.panel.as_mut() {
            panel.moving = None;
        }
        let error = match answer {
            Ok(issue) => return self.take_moved(issue),
            Err(error) => error,
        };
        let notice = |page: &mut crate::screens::project::ProjectPage, notice| {
            if let Some(panel) = page.board.panel.as_mut() {
                panel.move_notice = Some(notice);
            }
        };
        // It may have moved: never sent again by itself; the issues are read
        // to show where it is.
        if error.outcome_unknown() {
            notice(
                page,
                match error {
                    GatewayError::Unreachable => IssueMoveNotice::Unreachable,
                    GatewayError::Code { .. } => IssueMoveNotice::Failed(error.failure()),
                },
            );
            let mut commands = self.load_issues();
            commands.extend(self.reload_open_history());
            return commands;
        }
        match error.code() {
            // Someone moved it meanwhile: the selector shows where it is
            // once the issues are read again.
            Some("changed_meanwhile") => {
                notice(page, IssueMoveNotice::ChangedMeanwhile);
                self.load_issues()
            }
            // The status is being removed or is gone: the board is read
            // again, and its columns with it (D42).
            Some("status_retiring" | "status_not_found") => {
                notice(page, IssueMoveNotice::StatusGone);
                self.load_board()
            }
            // The role changed: the project is asked for again, and the
            // panel goes with it.
            Some("not_allowed") => {
                page.board.panel = None;
                self.refresh_project()
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Some("issue_not_found") => {
                page.board.panel = None;
                self.load_issues()
            }
            // No room left in that gap (D54): the issues are read again.
            Some("rank_exhausted") => {
                notice(page, IssueMoveNotice::RankExhausted);
                self.load_issues()
            }
            Some(_) | None => {
                notice(page, IssueMoveNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }

    /// The issue as the move stored it. The card goes to its column, and to
    /// its place in it, without reading the board; a read started before
    /// the move would show it where it was, so it is left behind and asked
    /// again (D47). A read that already brought a later revision of the
    /// issue is kept: the answer of the move is older than it. A move that
    /// only changes the order keeps the revision (D54), so the same one is
    /// replaced; if a read arrived meanwhile with another rank at that
    /// revision, which one is newer cannot be told, so the issues are read
    /// again.
    fn take_moved(&mut self, issue: BoardIssue) -> Vec<Command> {
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        let read_while_moving = std::mem::take(&mut board.read_while_moving);
        let doubtful = read_while_moving
            && board
                .issue(&issue.id)
                .is_some_and(|known| known.revision == issue.revision && known.rank != issue.rank);
        let stale = board.issues_loading.take().is_some() || doubtful;
        // An open history of the issue would miss the move: it is read
        // again (D50).
        let history_open = board
            .panel
            .as_ref()
            .is_some_and(|panel| panel.tab == IssuePanelTab::History && panel.issue == issue.id);
        if let Loadable::Loaded(issues) = &mut board.issues
            && let Some(known) = issues.iter_mut().find(|known| known.id == issue.id)
            && known.revision <= issue.revision
        {
            *known = issue;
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

    /// The answer to the move of a card dropped on this board (E5-4, D54).
    /// Refused, the card goes back by itself, the board says why and the
    /// issues are read again; with no answer it may have moved, so it is
    /// never sent again by itself.
    fn card_moved(&mut self, answer: Result<BoardIssue, GatewayError>) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let dropped = page.board.card_move.take();
        let error = match answer {
            Ok(issue) => return self.take_moved(issue),
            Err(error) => error,
        };
        let notice = if error.outcome_unknown() {
            match error {
                GatewayError::Unreachable => Some(CardMoveNotice::Unreachable),
                GatewayError::Code { .. } => Some(CardMoveNotice::OutcomeUnknown),
            }
        } else {
            match error.code() {
                Some("changed_meanwhile") => Some(CardMoveNotice::ChangedMeanwhile),
                Some("status_retiring" | "status_not_found") => Some(CardMoveNotice::StatusGone),
                Some("rank_exhausted") => Some(CardMoveNotice::RankExhausted),
                Some("not_allowed") => Some(CardMoveNotice::NotAllowed),
                Some("issue_not_found") => Some(CardMoveNotice::IssueGone),
                Some("project_not_found") => None,
                Some(_) | None => Some(CardMoveNotice::Failed(error.failure())),
            }
        };
        page.board.card_move_notice = notice;
        // It may have moved: its notice goes once a read shows it there.
        if error.outcome_unknown() {
            page.board.unsure_move = dropped.clone();
        }
        match error.code() {
            // The column is being removed or is gone: the board is read
            // again, and its columns with it (D42).
            Some("status_retiring" | "status_not_found") => self.load_board(),
            // The role changed: the project is asked for again, and the
            // panel goes with it (D47).
            Some("not_allowed") => {
                page.board.panel = None;
                self.refresh_project()
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            // The issue was deleted meanwhile: a panel open on it closes,
            // as in E4-3, and the issues are read again.
            Some("issue_not_found") => {
                if dropped.is_some_and(|dropped| {
                    page.board
                        .panel
                        .as_ref()
                        .is_some_and(|panel| panel.issue == dropped.issue)
                }) {
                    page.board.panel = None;
                }
                self.load_issues()
            }
            _ => {
                let mut commands = self.load_issues();
                if error.outcome_unknown() {
                    commands.extend(self.reload_open_history());
                }
                commands
            }
        }
    }

    // Deleting the issue of the panel (E4-8, D48)

    /// «Eliminar»: shows the confirmation, if the person may delete issues
    /// and nothing else of the issue is on its way.
    pub(super) fn ask_to_delete_issue(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        // `DeleteIssues` goes to the same roles as `WriteIssues` (D48).
        if !page.writes() {
            return Vec::new();
        }
        let subtasks = page
            .board
            .panel
            .as_ref()
            .map_or(0, |panel| page.board.subtasks_of(&panel.issue));
        let allowed = page.project.rules.delete_with_subtasks;
        let Some(panel) = page
            .board
            .panel
            .as_mut()
            .filter(|panel| !panel.is_busy() && !panel.is_editing())
        else {
            return Vec::new();
        };
        if subtasks > 0 && !allowed {
            // The rules of the project prevent it (E2-6, D86): nothing to
            // confirm. They are read again, in case they changed.
            panel.delete_notice = Some(IssueDeleteNotice::HasChildren);
            return self.refresh_project();
        }
        panel.confirming_delete = true;
        panel.doomed_subtasks = subtasks;
        panel.delete_notice = None;
        Vec::new()
    }

    pub(super) fn cancel_issue_deletion(&mut self) -> Vec<Command> {
        if let Some(panel) = self.board_mut().and_then(|board| board.panel.as_mut())
            && !panel.is_deleting()
        {
            panel.confirming_delete = false;
        }
        Vec::new()
    }

    /// The confirmation: sends the deletion once, never again by itself.
    pub(super) fn delete_issue(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        if !panel.confirming_delete || panel.is_busy() {
            return Vec::new();
        }
        panel.deleting = Some(ticket);
        let issue = panel.issue.clone();
        let subtasks = panel.doomed_subtasks;
        self.sent_deletes
            .retain(|(sent, _)| sent.0 > self.session_began);
        self.sent_deletes.push((ticket, project.clone()));
        vec![Command::DeleteIssue(
            ticket,
            organization,
            project,
            issue,
            subtasks,
        )]
    }

    pub(super) fn issue_deleted(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let sent = self
            .sent_deletes
            .iter()
            .position(|(sent, _)| *sent == ticket)
            .map(|index| self.sent_deletes.remove(index).1);
        let may_exist = answer
            .as_ref()
            .err()
            .is_none_or(GatewayError::outcome_unknown);
        let gone = answer.as_ref().err().and_then(GatewayError::code) == Some("issue_not_found");
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let owned = page
            .board
            .panel
            .as_ref()
            .is_some_and(|panel| panel.deleting == Some(ticket));
        if !owned {
            // Sent from a page that is gone: the board of the same project
            // open now may still show the issue, deleted by this request or
            // by someone else before it (`issue_not_found`).
            return match sent {
                Some(project) if may_exist || gone => self.reload_issues_if_open(&project, ticket),
                _ => Vec::new(),
            };
        }
        let error = match answer {
            Ok(()) => {
                // The card goes, with those of its subtasks (E2-6), without
                // reading the board; a read started before the deletion would
                // bring them back, so it is left behind and asked again (D48).
                let deleted = page.board.panel.take().map(|panel| panel.issue);
                let stale = page.board.issues_loading.take().is_some();
                if let Loadable::Loaded(issues) = &mut page.board.issues
                    && let Some(deleted) = deleted
                {
                    issues.retain(|known| known.id != deleted && !is_subtask_of(known, &deleted));
                }
                return if stale {
                    self.load_issues()
                } else {
                    Vec::new()
                };
            }
            Err(error) => error,
        };
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        panel.deleting = None;
        panel.confirming_delete = false;
        // It may have been deleted: never sent again by itself; the issues
        // are read to show whether it was.
        if error.outcome_unknown() {
            panel.delete_notice = Some(match error {
                GatewayError::Unreachable => IssueDeleteNotice::Unreachable,
                GatewayError::Code { .. } => IssueDeleteNotice::Failed(error.failure()),
            });
            return self.load_issues();
        }
        match error.code() {
            Some("issue_has_children") => {
                panel.delete_notice = Some(IssueDeleteNotice::HasChildren);
                // It may have more than the board knew: the next
                // confirmation counts them again. Or its rules prevent it
                // since the project was read (E2-6).
                let mut commands = self.load_issues();
                commands.extend(self.refresh_project());
                commands
            }
            // Deleted meanwhile, by someone else: it goes, and the issues
            // are read again.
            Some("issue_not_found") => {
                page.board.panel = None;
                self.load_issues()
            }
            Some("not_allowed") => {
                page.board.panel = None;
                self.refresh_project()
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Some(_) | None => {
                panel.delete_notice = Some(IssueDeleteNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }

    // The comments of the issue in its panel (E4-4, D49)

    /// Asks for the comments of the issue in the panel. A read already on
    /// its way is left behind: only the newest answer is taken.
    pub(super) fn load_issue_comments(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        // A newer ticket: the answer of a read sent before, which may not
        // have seen a comment saved since, is ignored when it arrives.
        panel.comments_loading = Some(ticket);
        let issue = panel.issue.clone();
        vec![Command::LoadIssueComments(
            ticket,
            organization,
            project,
            issue,
        )]
    }

    pub(super) fn issue_comments_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<IssueComment>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        if panel.comments_loading != Some(ticket) {
            return Vec::new();
        }
        panel.comments_loading = None;
        panel.comments = match answer {
            Ok(comments) => Loadable::Loaded(comments),
            Err(_) => Loadable::Failed,
        };
        Vec::new()
    }

    /// Keeps what is typed in the box, and forgets what was wrong with it.
    /// Also while a comment is on its way: what is typed meanwhile is not
    /// lost when it is stored.
    pub(super) fn type_issue_comment(&mut self, text: String) -> Vec<Command> {
        if let Some(panel) = self.board_mut().and_then(|board| board.panel.as_mut()) {
            panel.comment_draft = text;
            panel.comment_error = None;
        }
        Vec::new()
    }

    /// Sends the comment of the box, if the person may write in the project
    /// and the text is not empty. It is never sent twice while one is on its
    /// way.
    pub(super) fn submit_issue_comment(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.writes() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        if panel.is_sending_comment() {
            return Vec::new();
        }
        if panel.comment_draft.trim().is_empty() {
            panel.comment_error = Some(IssueCommentError::Empty);
            return Vec::new();
        }
        let issue = panel.issue.clone();
        let body = panel.comment_draft.clone();
        panel.sending_comment = Some(ticket);
        panel.comment_sent = body.clone();
        panel.comment_error = None;
        panel.comment_notice = None;
        vec![Command::AddIssueComment(
            ticket,
            organization,
            project,
            issue,
            body,
        )]
    }

    pub(super) fn issue_comment_added(
        &mut self,
        ticket: Ticket,
        answer: Result<IssueComment, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        if panel.sending_comment != Some(ticket) {
            return Vec::new();
        }
        panel.sending_comment = None;
        // Whether the box still holds what was sent: what was typed
        // meanwhile is neither emptied nor blamed for the answer.
        let unchanged = panel.comment_draft == std::mem::take(&mut panel.comment_sent);
        let comment = match answer {
            Ok(comment) => {
                if unchanged {
                    panel.comment_draft.clear();
                    panel.comment_error = None;
                }
                // An open history may have been read without the comment: it
                // is read again (D50).
                let history_open = panel.tab == IssuePanelTab::History;
                // Added to the list only when the list is whole and no read
                // is on its way that could bring it back without the new
                // comment. Otherwise the comments are read again: a list
                // with only this comment would hide the others.
                let mut commands = if panel.comments_loading.is_none()
                    && let Loadable::Loaded(comments) = &mut panel.comments
                {
                    // A read answered before this may already bring it.
                    if !comments.iter().any(|known| known.id == comment.id) {
                        comments.push(comment);
                    }
                    Vec::new()
                } else {
                    panel.comments = Loadable::Loading;
                    self.load_issue_comments()
                };
                if history_open {
                    commands.extend(self.load_issue_history());
                }
                return commands;
            }
            Err(error) => error,
        };
        // It may have been saved: never sent again by itself; the comments
        // are read to show whether it was.
        if comment.outcome_unknown() {
            panel.comment_notice = Some(match comment {
                GatewayError::Unreachable => IssueCommentNotice::Unreachable,
                GatewayError::Code { .. } => IssueCommentNotice::Failed(comment.failure()),
            });
            let mut commands = self.load_issue_comments();
            commands.extend(self.reload_open_history());
            return commands;
        }
        match comment.code() {
            // The text is the problem: it stays in the box, with the reason.
            // Only if the box still holds that text.
            Some("comment_body_missing") => {
                if unchanged {
                    panel.comment_error = Some(IssueCommentError::Empty);
                }
                Vec::new()
            }
            Some("comment_body_too_long") => {
                if unchanged {
                    panel.comment_error = Some(IssueCommentError::TooLong);
                }
                Vec::new()
            }
            // The role changed: the project is asked for again, and the
            // panel goes with it.
            Some("not_allowed") => {
                page.board.panel = None;
                self.refresh_project()
            }
            Some("issue_not_found") => {
                page.board.panel = None;
                self.load_issues()
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            // Refused before being saved: the text stays in the box (D51).
            Some("too_many_requests") => {
                panel.comment_notice = Some(IssueCommentNotice::TooFast);
                Vec::new()
            }
            Some(_) | None => {
                panel.comment_notice = Some(IssueCommentNotice::Failed(comment.failure()));
                Vec::new()
            }
        }
    }

    /// Reads the watchers of the issue in the panel (E4-7, D50).
    pub(super) fn load_issue_watchers(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        panel.watchers_loading = Some(ticket);
        let issue = panel.issue.clone();
        vec![Command::LoadIssueWatchers(
            ticket,
            organization,
            project,
            issue,
        )]
    }

    pub(super) fn issue_watchers_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<IssueWatcher>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        if panel.watchers_loading != Some(ticket) {
            return Vec::new();
        }
        panel.watchers_loading = None;
        match answer {
            Ok(watchers) => panel.watchers = Loadable::Loaded(watchers),
            Err(error) => match error.code() {
                Some("not_allowed") => {
                    page.board.panel = None;
                    return self.refresh_project();
                }
                Some("issue_not_found") => {
                    page.board.panel = None;
                    return self.load_issues();
                }
                Some("project_not_found") => {
                    self.screen = Screen::Project(ProjectView::NotFound);
                    return Vec::new();
                }
                _ => panel.watchers = Loadable::Failed,
            },
        }
        Vec::new()
    }

    /// Toggles the current account's watch preference; success and an
    /// unknown outcome both re-read the server's watcher list (D50).
    pub(super) fn toggle_issue_watch(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let Some(account) = self
            .session
            .as_ref()
            .map(|session| session.account_id.clone())
        else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        // Only from a known preference: an unknown or old list would send
        // the opposite of what the person sees.
        if panel.saving_watch.is_some() || !panel.knows_watchers() {
            return Vec::new();
        }
        let issue = panel.issue.clone();
        let watching = panel.is_watching(&account);
        panel.saving_watch = Some(ticket);
        panel.watch_notice = None;
        if watching {
            vec![Command::UnwatchIssue(ticket, organization, project, issue)]
        } else {
            vec![Command::WatchIssue(ticket, organization, project, issue)]
        }
    }

    pub(super) fn issue_watch_saved(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        if panel.saving_watch != Some(ticket) {
            return Vec::new();
        }
        panel.saving_watch = None;
        match answer {
            Ok(()) => {
                panel.watch_notice = None;
                self.load_issue_watchers()
            }
            Err(error) if error.outcome_unknown() => {
                // Lost or unreadable: it may have been saved either way (D50).
                panel.watch_notice = Some(IssueWatchNotice::Unreachable);
                self.load_issue_watchers()
            }
            Err(error) => match error.code() {
                Some("not_allowed") => {
                    page.board.panel = None;
                    self.refresh_project()
                }
                Some("issue_not_found") => {
                    page.board.panel = None;
                    self.load_issues()
                }
                Some("project_not_found") => {
                    self.screen = Screen::Project(ProjectView::NotFound);
                    Vec::new()
                }
                // Refused before being saved; nothing changed (D51).
                Some("too_many_requests") => {
                    panel.watch_notice = Some(IssueWatchNotice::TooFast);
                    Vec::new()
                }
                _ => {
                    panel.watch_notice = Some(IssueWatchNotice::Failed(error.failure()));
                    Vec::new()
                }
            },
        }
    }

    pub(super) fn select_issue_panel_tab(&mut self, tab: IssuePanelTab) -> Vec<Command> {
        if let Some(panel) = self.board_mut().and_then(|board| board.panel.as_mut()) {
            panel.tab = tab;
        } else {
            return Vec::new();
        }
        if tab == IssuePanelTab::History {
            self.load_issue_history()
        } else {
            Vec::new()
        }
    }

    /// Reads the history again if its tab is open: a change that may have
    /// been saved would be missing from it (D50).
    pub(super) fn reload_open_history(&mut self) -> Vec<Command> {
        let open = self
            .board_mut()
            .and_then(|board| board.panel.as_ref())
            .is_some_and(|panel| panel.tab == IssuePanelTab::History);
        if open {
            self.load_issue_history()
        } else {
            Vec::new()
        }
    }

    pub(super) fn load_issue_history(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        // From the first page again: a next page on its way is left behind.
        panel.history = Loadable::Loading;
        panel.history_loading = Some(ticket);
        panel.history_next = None;
        panel.history_more = None;
        panel.history_more_failed = false;
        let issue = panel.issue.clone();
        vec![Command::LoadIssueHistory(
            ticket,
            organization,
            project,
            issue,
            None,
        )]
    }

    /// Asks for the page after the loaded history, once at a time (D50).
    pub(super) fn load_more_issue_history(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        if !matches!(panel.history, Loadable::Loaded(_))
            || panel.history_loading.is_some()
            || panel.history_more.is_some()
        {
            return Vec::new();
        }
        let Some(after) = panel.history_next.clone() else {
            return Vec::new();
        };
        panel.history_more = Some(ticket);
        panel.history_more_failed = false;
        let issue = panel.issue.clone();
        vec![Command::LoadIssueHistory(
            ticket,
            organization,
            project,
            issue,
            Some(after),
        )]
    }

    pub(super) fn issue_history_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<IssueHistoryPage, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        let first = panel.history_loading == Some(ticket);
        let more = panel.history_more == Some(ticket);
        if !first && !more {
            return Vec::new();
        }
        panel.history_loading = None;
        panel.history_more = None;
        match answer {
            Ok(history) => {
                panel.history_next = history.next;
                match &mut panel.history {
                    Loadable::Loaded(entries) if more => entries.extend(history.entries),
                    _ => panel.history = Loadable::Loaded(history.entries),
                }
            }
            Err(error) => match error.code() {
                Some("not_allowed") => {
                    page.board.panel = None;
                    return self.refresh_project();
                }
                Some("issue_not_found") => {
                    page.board.panel = None;
                    return self.load_issues();
                }
                Some("project_not_found") => {
                    self.screen = Screen::Project(ProjectView::NotFound);
                    return Vec::new();
                }
                // What was loaded stays; only the next page failed.
                _ if more => panel.history_more_failed = true,
                _ => panel.history = Loadable::Failed,
            },
        }
        Vec::new()
    }
}
