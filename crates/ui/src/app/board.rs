//! The board of a project, where its admin configures the workflow (E5-1,
//! D39), and the tabs of the project page.

use super::{App, Command, Route, Screen, Ticket};
use crate::gateway::{GatewayError, ProjectId, StatusGroup, StatusId, Workflow, WorkflowChange};
use crate::screens::account::Loadable;
use crate::screens::board::{
    Arranging, Board, BoardNotice, ChangingMode, ColumnNameError, NewStatus, PREPARING_ATTEMPTS,
    PREPARING_WAIT_MS, Removing, Renaming, Shown, StatusNameError,
};
use crate::screens::project::{ProjectTab, ProjectView};

impl App {
    pub(super) fn board_mut(&mut self) -> Option<&mut Board> {
        self.project_page_mut().map(|page| &mut page.board)
    }

    /// The tab the current route asks for.
    pub(super) fn route_tab(&self) -> ProjectTab {
        match self.route {
            Route::ProjectMembers(_) => ProjectTab::Members,
            Route::ProjectSprints(_) => ProjectTab::Sprints,
            Route::ProjectVersions(_) => ProjectTab::Versions,
            Route::ProjectBacklog(_) => ProjectTab::Backlog,
            Route::ProjectListView(_) => ProjectTab::List,
            Route::ProjectTimeline(_) => ProjectTab::Timeline,
            Route::ProjectActivity(_) => ProjectTab::Activity,
            Route::ProjectReports(_) => ProjectTab::Reports,
            Route::ProjectGitHub(_) => ProjectTab::GitHub,
            Route::ProjectAi(_) => ProjectTab::Ai,
            Route::ProjectPlugins(_) => ProjectTab::Plugins,
            _ => ProjectTab::Board,
        }
    }

    /// Going to the other tab of the project on screen changes the tab, not
    /// the page: nothing is asked again but what the tab still lacks.
    pub(super) fn switch_tab(&mut self, route: &Route) -> Option<Vec<Command>> {
        let (project, tab) = match route {
            Route::Project(project) => (project, ProjectTab::Board),
            Route::ProjectMembers(project) => (project, ProjectTab::Members),
            Route::ProjectSprints(project) => (project, ProjectTab::Sprints),
            Route::ProjectVersions(project) => (project, ProjectTab::Versions),
            Route::ProjectBacklog(project) => (project, ProjectTab::Backlog),
            Route::ProjectListView(project) => (project, ProjectTab::List),
            Route::ProjectTimeline(project) => (project, ProjectTab::Timeline),
            Route::ProjectActivity(project) => (project, ProjectTab::Activity),
            Route::ProjectReports(project) => (project, ProjectTab::Reports),
            Route::ProjectGitHub(project) => (project, ProjectTab::GitHub),
            Route::ProjectAi(project) => (project, ProjectTab::Ai),
            Route::ProjectPlugins(project) => (project, ProjectTab::Plugins),
            _ => return None,
        };
        let page = self.project_page_mut()?;
        if page.project.id != *project {
            return None;
        }
        if page.tab == tab {
            return Some(Vec::new());
        }
        page.tab = tab;
        page.board.menu = None;
        if !page
            .board
            .arranging
            .as_ref()
            .is_some_and(Arranging::is_sending)
        {
            page.board.arranging = None;
        }
        page.board.leave_mode_dialog();
        // The selection of the list is of what is on screen (E8-4).
        if tab != ProjectTab::List {
            page.list.bulk.leave();
            page.list.csv.leave();
        }
        // A confirmation not sent yet belongs to the tab left behind: it
        // must not answer the next «Confirmar» of the other tab.
        if !page
            .board
            .removing
            .as_ref()
            .is_some_and(Removing::is_sending)
        {
            page.board.removing = None;
        }
        let needs = match tab {
            ProjectTab::Board => matches!(page.board.workflow, Loadable::Failed),
            // The backlog view and the timeline read what the board reads
            // (E6-4, D57; E7-3, D77).
            ProjectTab::Backlog | ProjectTab::Timeline => {
                matches!(page.board.workflow, Loadable::Failed)
                    || page.board.issues_failed()
                    || (matches!(page.sprints, Loadable::Failed) && page.sprints_loading.is_none())
            }
            ProjectTab::Sprints => {
                matches!(page.sprints, Loadable::Loading | Loadable::Failed)
                    && page.sprints_loading.is_none()
            }
            ProjectTab::List => {
                matches!(page.board.workflow, Loadable::Failed)
                    || page.board.issues_failed()
                    || (matches!(page.sprints, Loadable::Failed) && page.sprints_loading.is_none())
            }
            ProjectTab::Versions => {
                page.versions.loading.is_none() && page.versions.list.loaded().is_none()
            }
            // More may have happened since it was read (E10-2).
            ProjectTab::Activity => page.activity.loading.is_none(),
            // The numbers may be others by now (E10-1).
            ProjectTab::Reports => page.reports.loading.is_none(),
            ProjectTab::Members => {
                matches!(page.members, Loadable::Loading | Loadable::Failed)
                    && page.loading.is_none()
            }
            // What the task that asks GitHub did meanwhile, too.
            ProjectTab::GitHub => page.github.loading.is_none(),
            // Someone may have connected it meanwhile.
            ProjectTab::Ai => page.ai.loading.is_none(),
            // The organization may have chosen others meanwhile.
            ProjectTab::Plugins => page.plugins.loading.is_none() && !page.plugins.is_saving(),
        };
        let never_loaded = match tab {
            ProjectTab::Board | ProjectTab::Backlog | ProjectTab::Timeline | ProjectTab::List => {
                page.board.loading.is_none()
                    && page.board.waiting.is_none()
                    && matches!(page.board.workflow, Loadable::Loading)
            }
            ProjectTab::Sprints => {
                page.sprints_loading.is_none() && matches!(page.sprints, Loadable::Loading)
            }
            ProjectTab::Versions
            | ProjectTab::Members
            | ProjectTab::Activity
            | ProjectTab::Reports
            | ProjectTab::GitHub
            | ProjectTab::Ai
            | ProjectTab::Plugins => false,
        };
        Some(if needs || never_loaded {
            self.load_tab()
        } else if tab == ProjectTab::List {
            // Others may have changed issues and filters since it was left.
            self.open_list()
        } else {
            Vec::new()
        })
    }

    /// Opens the project of the route again, from the server: after a
    /// change of one's own role, the page is built again for the new one.
    pub(super) fn reopen_project(&mut self) -> Vec<Command> {
        self.enter()
    }

    /// Loads what the tab on screen shows.
    pub(super) fn load_tab(&mut self) -> Vec<Command> {
        match self.project_page_mut().map(|page| page.tab) {
            Some(ProjectTab::Board | ProjectTab::Backlog | ProjectTab::Timeline) => {
                self.load_board()
            }
            Some(ProjectTab::Sprints) => self.load_sprints(),
            // The list reads what the board reads, and searches (E8-1, E8-3).
            Some(ProjectTab::List) => {
                let mut commands = self.load_board();
                commands.extend(self.open_list());
                commands
            }
            Some(ProjectTab::Versions) => self.load_versions(),
            Some(ProjectTab::Members) => self.load_project_members(),
            Some(ProjectTab::Activity) => self.open_activity(),
            Some(ProjectTab::Reports) => self.open_reports(),
            Some(ProjectTab::GitHub) => self.load_github(),
            Some(ProjectTab::Ai) => self.load_ai(),
            Some(ProjectTab::Plugins) => self.load_project_plugins(),
            None => Vec::new(),
        }
    }

    pub(super) fn load_board(&mut self) -> Vec<Command> {
        let mut commands = self.load_workflow();
        // The issues come with the board (D44), and the sprints, for the
        // active sprint and the sprint of each card (E6-2, D55).
        commands.extend(self.load_issues());
        if self
            .project_page_mut()
            .is_some_and(|page| page.sprints_loading.is_none())
        {
            commands.extend(self.load_sprints());
        }
        // And the versions, for the one of each issue (E7-1, D84).
        if self
            .project_page_mut()
            .is_some_and(|page| page.versions.loading.is_none())
        {
            commands.extend(self.load_versions());
        }
        commands
    }

    /// Asks for the workflow of the project open, without its issues.
    pub(super) fn load_workflow(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let board = &mut page.board;
        board.loading = Some(ticket);
        board.waiting = None;
        if board.workflow == Loadable::Failed {
            board.workflow = Loadable::Loading;
        }
        vec![Command::LoadWorkflow(ticket, organization, project)]
    }

    /// Opened on a tab that does not read the board: its workflow is read
    /// once, only to know whether there are sprints to show (E5-3, D100).
    pub(super) fn learn_board_mode(&mut self) -> Vec<Command> {
        if self
            .project_page_mut()
            .is_none_or(|page| page.board.loading.is_some())
        {
            return Vec::new();
        }
        self.read_board_mode()
    }

    /// Asks only how the board works, leaving the board as it is: no
    /// notice, no wait and no second try of its own.
    fn read_board_mode(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        page.mode_read = Some(ticket);
        vec![Command::LoadWorkflow(
            ticket,
            organization,
            page.project.id.clone(),
        )]
    }

    /// Reads how the board works again, after the server said it is not as
    /// shown. A board never loaded stays so: loading it whole is left to
    /// its tab.
    pub(super) fn read_board_mode_again(&mut self) -> Vec<Command> {
        if self
            .board_mut()
            .is_some_and(|board| matches!(board.workflow, Loadable::Loaded(_)))
        {
            self.load_workflow()
        } else {
            self.read_board_mode()
        }
    }

    pub(super) fn workflow_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Workflow, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let wait = self.ticket();
        if let Some(page) = self.project_page_mut()
            && page.mode_read == Some(ticket)
        {
            // Failed, the sprints stay as shown, and nothing is said.
            page.mode_read = None;
            if let Ok(workflow) = answer {
                page.mode = Some(workflow.mode);
            }
            return Vec::new();
        }
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        if board.loading != Some(ticket) {
            return Vec::new();
        }
        board.loading = None;
        match answer {
            Ok(workflow) => {
                // After a change without an answer: if the read shows that
                // change done, the server saved it and «no answer» is no
                // longer news. If not, the notice stays to say why the board
                // went back, even if someone else changed something else.
                // A change made by someone else always stays told.
                // Kept until a read shows it or another change replaces it.
                let saved = board
                    .unanswered
                    .as_ref()
                    .is_some_and(|change| change.shows_in(&workflow));
                if saved {
                    board.unanswered = None;
                }
                let answered = match board.notice {
                    Some(BoardNotice::Preparing { .. }) => true,
                    Some(BoardNotice::Unreachable | BoardNotice::Failed(_)) => saved,
                    _ => false,
                };
                if answered {
                    board.notice = None;
                }
                board.workflow = Loadable::Loaded(workflow);
                board.out_of_date = false;
                board.attempts = 0;
                board.drop_stale_editors();
                let mut commands: Vec<Command> = board
                    .poll_retiring(wait)
                    .map(|(wait, millis)| Command::Wait(wait, millis))
                    .into_iter()
                    .collect();
                // It may have been read before a status an issue is in.
                commands.extend(self.read_unknown_statuses());
                commands
            }
            Err(error) if error.code() == Some("workflow_not_prepared") => {
                // The reaction to `ProjectCreated` has not run yet (D37):
                // asked again by itself, a few times (D39).
                board.attempts += 1;
                let gave_up = board.attempts >= PREPARING_ATTEMPTS;
                board.notice = Some(BoardNotice::Preparing { gave_up });
                if gave_up {
                    return Vec::new();
                }
                board.waiting = Some(wait);
                vec![Command::Wait(wait, PREPARING_WAIT_MS)]
            }
            Err(error) if error.code() == Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Err(_) => {
                // A board already shown stays, with the notice that asked
                // for it again; while a column is being removed it is read
                // again, within the same reads (D42).
                if !matches!(board.workflow, Loadable::Loaded(_)) {
                    board.workflow = Loadable::Failed;
                    return Vec::new();
                }
                // An issue still has no column: said, with «Reintentar» (D44).
                if board.has_unknown_statuses() {
                    board.mark_unknown_column();
                }
                board
                    .poll_retiring(wait)
                    .map(|(wait, millis)| Command::Wait(wait, millis))
                    .into_iter()
                    .collect()
            }
        }
    }

    /// After a change that did not read the board: while a column is being
    /// removed, it is asked for again (D42).
    fn keep_polling(&mut self) -> Vec<Command> {
        let wait = self.ticket();
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        if board.waiting.is_some() || board.is_busy() {
            return Vec::new();
        }
        // An issue that arrived in an unknown status while the change was
        // on its way is checked now (D44).
        let reading = self.read_unknown_statuses();
        if !reading.is_empty() {
            return reading;
        }
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        board
            .poll_retiring(wait)
            .map(|(wait, millis)| Command::Wait(wait, millis))
            .into_iter()
            .collect()
    }

    pub(super) fn waited(&mut self, ticket: Ticket) -> Vec<Command> {
        if self.bell.waiting == Some(ticket) {
            self.bell.waiting = None;
            return self.load_bell();
        }
        if self.unread.waiting == Some(ticket) {
            self.unread.waiting = None;
            return self.load_unread();
        }
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        // The wait for the issues of a sprint just closed (E6-3, D56).
        if board.release_wait == Some(ticket) {
            board.release_wait = None;
            return self.load_issues();
        }
        if board.waiting != Some(ticket) {
            return Vec::new();
        }
        board.waiting = None;
        // A change on its way answers with the workflow, and asks again
        // from there if a column is still being removed: a read now could
        // arrive after it and bring back what it changed (D42).
        if board.is_busy() {
            return Vec::new();
        }
        self.load_board()
    }

    /// «Volver a intentar» after giving up on a board being prepared, on a
    /// board that could not be loaded, or on a board shown that could not be
    /// asked for again after a change (it only asks, never sends it again).
    /// Only the board on screen: on «Miembros» the page retries its own.
    pub(super) fn retry_board(&mut self) -> Option<Vec<Command>> {
        let page = self.project_page_mut()?;
        if !matches!(
            page.tab,
            ProjectTab::Board | ProjectTab::Backlog | ProjectTab::Timeline | ProjectTab::List
        ) {
            return None;
        }
        let board = &mut page.board;
        let gave_up = board.notice == Some(BoardNotice::Preparing { gave_up: true });
        if !board.can_retry() {
            return None;
        }
        board.attempts = 0;
        board.unknown_reads = 0;
        if gave_up {
            board.notice = Some(BoardNotice::Preparing { gave_up: false });
        }
        Some(self.load_board())
    }

    /// The board, while its admin may change it and no change is on its way.
    fn configurable_board(&mut self) -> Option<&mut Board> {
        let page = self.project_page_mut()?;
        if !page.configures() || page.board.is_saving() {
            return None;
        }
        Some(&mut page.board)
    }

    pub(super) fn open_column_menu(&mut self, status: StatusId) -> Vec<Command> {
        if let Some(board) = self.configurable_board()
            && board.status(&status).is_some()
        {
            board.menu = Some(status);
            board.status_menu = None;
        }
        Vec::new()
    }

    /// A status chosen in the menu of a column of several: its own menu.
    pub(super) fn open_status_menu(&mut self, status: StatusId) -> Vec<Command> {
        if let Some(board) = self.configurable_board()
            && board
                .menu
                .as_ref()
                .and_then(|menu| board.column(menu))
                .is_some_and(|column| column.holds(&status))
        {
            board.status_menu = Some(status);
        }
        Vec::new()
    }

    // The «Board columns» window (E5-5, D98)

    pub(super) fn open_board_columns(&mut self) -> Vec<Command> {
        if let Some(board) = self.configurable_board()
            && matches!(board.workflow, Loadable::Loaded(_))
            && board.arranging.is_none()
        {
            board.menu = None;
            let draft = Arranging::of(&board.columns());
            board.arranging = Some(draft);
        }
        Vec::new()
    }

    /// A change of the draft; none while it is being saved.
    pub(super) fn edit_board_columns(&mut self, edit: impl FnOnce(&mut Arranging)) -> Vec<Command> {
        if let Some(draft) = self.board_mut().and_then(|board| board.arranging.as_mut())
            && !draft.is_sending()
        {
            edit(draft);
        }
        Vec::new()
    }

    /// Saves the draft whole, unless a name or a limit is wrong or nothing
    /// changed.
    pub(super) fn save_board_columns(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(board) = self.configurable_board() else {
            return Vec::new();
        };
        // The columns as the board has them now, in the shape of a draft.
        let current = Arranging::of(&board.columns()).opened;
        let Some(draft) = &mut board.arranging else {
            return Vec::new();
        };
        // Both, so that every wrong field is flagged at once.
        if draft.flag_names() | draft.flag_limits() {
            return Vec::new();
        }
        let layout = draft.layout();
        if layout == draft.opened || layout == current {
            board.arranging = None;
            return Vec::new();
        }
        draft.pending = Some(ticket);
        let change = WorkflowChange::ConfigureColumns {
            from: draft.opened.clone(),
            columns: layout,
        };
        self.send_change(ticket, change)
    }

    // The dialog that changes how the board works (E5-3, D100)

    pub(super) fn open_board_mode(&mut self) -> Vec<Command> {
        if let Some(board) = self.configurable_board()
            && let Some(mode) = board.mode()
        {
            board.menu = None;
            board.changing_mode = Some(ChangingMode::to_other_than(mode));
        }
        Vec::new()
    }

    pub(super) fn change_board_mode(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(board) = self.configurable_board() else {
            return Vec::new();
        };
        // With active sprints there is nothing to confirm.
        if board.blocking_sprints().is_some() {
            return Vec::new();
        }
        let Some(changing) = &mut board.changing_mode else {
            return Vec::new();
        };
        changing.pending = Some(ticket);
        let change = WorkflowChange::SetMode(changing.to);
        self.send_change(ticket, change)
    }

    pub(super) fn open_new_status(&mut self) -> Vec<Command> {
        if let Some(board) = self.configurable_board()
            && matches!(board.workflow, Loadable::Loaded(_))
        {
            board.menu = None;
            if board.adding.is_none() {
                board.adding = Some(NewStatus::new());
            }
        }
        Vec::new()
    }

    /// Sends a change of the workflow, answered by `Msg::WorkflowChanged`.
    fn send_change(&mut self, ticket: Ticket, change: WorkflowChange) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        page.board.notice = None;
        page.board.menu = None;
        page.board.unanswered = None;
        // Remembered with its project: if the page is left before the
        // answer, the page of the same project that is open then asks again.
        let project = page.project.id.clone();
        self.sent_changes
            .retain(|(sent, _, _)| sent.0 > self.session_began);
        self.sent_changes
            .push((ticket, project.clone(), change.clone()));
        vec![Command::ChangeWorkflow(
            ticket,
            organization,
            project,
            change,
        )]
    }

    pub(super) fn add_status(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(board) = self.configurable_board() else {
            return Vec::new();
        };
        let Some(form) = &mut board.adding else {
            return Vec::new();
        };
        // The interface only checks that the name is not missing (D34).
        if form.name.trim().is_empty() {
            form.error = Some(StatusNameError::Missing);
            return Vec::new();
        }
        form.pending = Some(ticket);
        let change = WorkflowChange::Add {
            name: form.name.clone(),
            group: form.group,
        };
        self.send_change(ticket, change)
    }

    pub(super) fn start_renaming(&mut self, status: StatusId) -> Vec<Command> {
        if let Some(board) = self.configurable_board()
            && board.can_rename(&status)
            && let Some(column) = board.status(&status)
        {
            let name = column.name.clone();
            board.menu = None;
            board.renaming = Some(Renaming {
                status,
                name,
                error: None,
                pending: None,
            });
        }
        Vec::new()
    }

    pub(super) fn save_name(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(board) = self.configurable_board() else {
            return Vec::new();
        };
        let Some(renaming) = &board.renaming else {
            return Vec::new();
        };
        let current = board
            .status(&renaming.status)
            .map(|column| column.name.clone());
        let Some(renaming) = &mut board.renaming else {
            return Vec::new();
        };
        if renaming.name.trim().is_empty() {
            renaming.error = Some(StatusNameError::Missing);
            return Vec::new();
        }
        // The same name: nothing to ask.
        if current.as_deref() == Some(renaming.name.trim()) {
            board.renaming = None;
            return Vec::new();
        }
        renaming.pending = Some(ticket);
        let change = WorkflowChange::Rename {
            status: renaming.status.clone(),
            name: renaming.name.clone(),
        };
        self.send_change(ticket, change)
    }

    /// Shows a change at once and sends it; it goes back if refused.
    fn show_change(
        &mut self,
        change: WorkflowChange,
        apply: impl FnOnce(&mut Workflow),
        left: Option<StatusGroup>,
    ) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(board) = self.configurable_board() else {
            return Vec::new();
        };
        let Loadable::Loaded(workflow) = &mut board.workflow else {
            return Vec::new();
        };
        let before = workflow.clone();
        apply(workflow);
        board.shown = Some(Shown {
            ticket,
            before,
            left,
            default_done: matches!(change, WorkflowChange::MakeDefaultDone(_)),
        });
        self.send_change(ticket, change)
    }

    /// Puts the column of `status` before the one of `before` (or at the
    /// end), and asks for that order of every status, unless it is the order
    /// already.
    fn reorder(&mut self, status: StatusId, before: Option<StatusId>) -> Vec<Command> {
        let Some(board) = self.configurable_board() else {
            return Vec::new();
        };
        // A column being removed keeps its place (D42).
        if !board.can_drag(&status) {
            return Vec::new();
        }
        let mut columns: Vec<Vec<StatusId>> = board
            .columns()
            .iter()
            .map(|column| column.statuses().iter().map(|s| s.id.clone()).collect())
            .collect();
        let current: Vec<StatusId> = columns.concat();
        let Some(from) = columns.iter().position(|column| column.contains(&status)) else {
            return Vec::new();
        };
        let moved = columns.remove(from);
        let to = match &before {
            Some(target) => match columns.iter().position(|column| column.contains(target)) {
                Some(index) => index,
                None => return Vec::new(),
            },
            None => columns.len(),
        };
        columns.insert(to, moved);
        let order = columns.concat();
        if order == current {
            board.menu = None;
            return Vec::new();
        }
        let wanted = order.clone();
        self.show_change(
            WorkflowChange::Reorder(order),
            move |workflow| {
                let place = |status: &StatusId| {
                    wanted
                        .iter()
                        .position(|id| id == status)
                        .unwrap_or(usize::MAX)
                };
                workflow.statuses.sort_by_key(|status| place(&status.id));
                workflow
                    .columns
                    .sort_by_key(|column| column.statuses.first().map(place));
            },
            None,
        )
    }

    pub(super) fn drop_column(
        &mut self,
        status: StatusId,
        before: Option<StatusId>,
    ) -> Vec<Command> {
        self.reorder(status, before)
    }

    /// «Mover a la izquierda / a la derecha» from the menu of a column.
    pub(super) fn move_column(&mut self, status: StatusId, right: bool) -> Vec<Command> {
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        let columns = board.columns();
        let ids: Vec<&StatusId> = columns.iter().map(|column| column.id()).collect();
        let Some(index) = columns.iter().position(|column| column.holds(&status)) else {
            return Vec::new();
        };
        let before = if right {
            match ids.get(index + 2) {
                Some(after_next) => Some((*after_next).clone()),
                None if index + 1 < ids.len() => None,
                None => return Vec::new(),
            }
        } else {
            match index.checked_sub(1) {
                Some(previous) => Some(ids[previous].clone()),
                None => return Vec::new(),
            }
        };
        self.reorder(status, before)
    }

    pub(super) fn regroup(&mut self, status: StatusId, group: StatusGroup) -> Vec<Command> {
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        if !board.can_regroup(&status) {
            return Vec::new();
        }
        let Some(column) = board.status(&status) else {
            return Vec::new();
        };
        let left = column.group;
        if left == group {
            board.menu = None;
            return Vec::new();
        }
        let id = status.clone();
        self.show_change(
            WorkflowChange::Regroup { status, group },
            move |workflow| {
                if let Some(column) = workflow.statuses.iter_mut().find(|column| column.id == id) {
                    column.group = group;
                }
            },
            Some(left),
        )
    }

    pub(super) fn make_default_done(&mut self, status: StatusId) -> Vec<Command> {
        let offered = self
            .board_mut()
            .is_some_and(|board| board.offers_default_done(&status));
        if !offered {
            return Vec::new();
        }
        let id = status.clone();
        self.show_change(
            WorkflowChange::MakeDefaultDone(status),
            move |workflow| workflow.default_done = id,
            None,
        )
    }

    pub(super) fn open_remove_column(&mut self, status: StatusId) -> Vec<Command> {
        if let Some(board) = self.configurable_board()
            && board.can_remove(&status)
            && let Some(column) = board.status(&status)
        {
            let name = column.name.clone();
            board.menu = None;
            board.removing = Some(Removing {
                status,
                name,
                pending: None,
                finishing: false,
            });
        }
        Vec::new()
    }

    /// «Terminar de quitar» on a column being removed: sent at once, since
    /// removing it was already confirmed (D42).
    pub(super) fn finish_removal(&mut self, status: StatusId) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(board) = self.configurable_board() else {
            return Vec::new();
        };
        if !board.can_finish_removal(&status) {
            return Vec::new();
        }
        let Some(name) = board.status(&status).map(|column| column.name.clone()) else {
            return Vec::new();
        };
        board.menu = None;
        board.removing = Some(Removing {
            status: status.clone(),
            name,
            pending: Some(ticket),
            finishing: true,
        });
        self.send_change(ticket, WorkflowChange::Remove(status))
    }

    pub(super) fn remove_column(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        // Blocked while saving, reading again, or after a failed read again.
        if board.is_saving() {
            return Vec::new();
        }
        let Some(removing) = &mut board.removing else {
            return Vec::new();
        };
        removing.pending = Some(ticket);
        let change = WorkflowChange::Remove(removing.status.clone());
        self.send_change(ticket, change)
    }

    pub(super) fn workflow_changed(
        &mut self,
        ticket: Ticket,
        answer: Result<Workflow, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let sent = self
            .sent_changes
            .iter()
            .position(|(sent, _, _)| *sent == ticket)
            .map(|index| {
                let (_, project, change) = self.sent_changes.remove(index);
                (project, change)
            });
        let reached_server = !matches!(&answer, Err(error) if error.code().is_some());
        let wait = self.ticket();
        let Some(board) = self.board_mut() else {
            return Vec::new();
        };
        let adding = board
            .adding
            .as_ref()
            .is_some_and(|form| form.pending == Some(ticket));
        let renaming = board
            .renaming
            .as_ref()
            .is_some_and(|renaming| renaming.pending == Some(ticket));
        let removing = board
            .removing
            .as_ref()
            .is_some_and(|removing| removing.pending == Some(ticket));
        let arranging = board
            .arranging
            .as_ref()
            .is_some_and(|draft| draft.pending == Some(ticket));
        let moding = board
            .changing_mode
            .as_ref()
            .is_some_and(|changing| changing.pending == Some(ticket));
        let shown = board
            .shown
            .as_ref()
            .filter(|shown| shown.ticket == ticket)
            .cloned();
        if !adding && !renaming && !removing && !arranging && !moding && shown.is_none() {
            // Sent from a page that is gone: the one of the same project
            // that is open now may have read the board before it was saved.
            return match sent {
                Some((project, _)) if reached_server => self.reload_if_open(&project, ticket),
                _ => Vec::new(),
            };
        }
        if adding && let Some(form) = &mut board.adding {
            form.pending = None;
        }
        if renaming && let Some(renaming) = &mut board.renaming {
            renaming.pending = None;
        }
        if arranging && let Some(draft) = &mut board.arranging {
            draft.pending = None;
        }
        if moding && let Some(changing) = &mut board.changing_mode {
            changing.pending = None;
        }
        // The group a removed column leaves, for `status_group_left_empty`.
        let removed_from = if removing {
            let removed = board.removing.take();
            removed
                .and_then(|removing| board.status(&removing.status))
                .map(|column| column.group)
        } else {
            None
        };
        board.shown = None;
        // A read started before this answer would bring back what it changed.
        board.loading = None;
        let error = match answer {
            Ok(workflow) => {
                board.workflow = Loadable::Loaded(workflow);
                board.drop_stale_editors();
                let polling = board.poll_retiring(wait);
                if adding {
                    // Open and empty, to add another one (D39).
                    board.adding = Some(NewStatus {
                        group: board
                            .adding
                            .as_ref()
                            .map_or(StatusGroup::InProgress, NewStatus::group),
                        ..NewStatus::new()
                    });
                }
                if renaming {
                    board.renaming = None;
                }
                if arranging {
                    board.arranging = None;
                }
                if moding {
                    board.changing_mode = None;
                }
                if shown.as_ref().is_some_and(|shown| shown.default_done) {
                    board.notice = Some(BoardNotice::NewDefaultDone);
                }
                let mut commands: Vec<Command> = polling
                    .map(|(wait, millis)| Command::Wait(wait, millis))
                    .into_iter()
                    .collect();
                commands.extend(self.read_unknown_statuses());
                return commands;
            }
            Err(error) => error,
        };
        // A refused name stays in its field, with why.
        if let Some(name_error) = StatusNameError::of(error.code()) {
            if adding && let Some(form) = &mut board.adding {
                form.error = Some(name_error);
                return self.keep_polling();
            }
            if renaming && let Some(renaming) = &mut board.renaming {
                renaming.error = Some(name_error);
                return self.keep_polling();
            }
        }
        if arranging {
            // A refused name stays under its field; anything else closes the
            // window and is said on the board.
            if let Some(name_error) = ColumnNameError::of(error.code())
                && let Some(draft) = &mut board.arranging
            {
                draft.refuse_names(name_error);
                return self.keep_polling();
            }
            if error.code() == Some("column_limit_out_of_range")
                && let Some(draft) = &mut board.arranging
            {
                draft.refuse_limits();
                return self.keep_polling();
            }
            board.arranging = None;
        }
        if moding {
            match error.code() {
                // The dialog stays, to say which sprints to close first.
                Some("sprint_active") => {
                    if let Some(changing) = &mut board.changing_mode {
                        changing.refused = true;
                    }
                    let mut commands = self.load_sprints();
                    commands.extend(self.keep_polling());
                    return commands;
                }
                // Someone else changed it already: nothing to tell.
                Some("board_mode_unchanged") => {
                    board.changing_mode = None;
                    return self.load_board();
                }
                _ => board.changing_mode = None,
            }
        }
        // Kept to tell, when the board is read again, whether it was saved.
        board.unanswered = sent.map(|(_, change)| change);
        // A change shown before the answer goes back.
        let mut left = removed_from;
        if let Some(shown) = shown {
            board.workflow = Loadable::Loaded(shown.before);
            left = shown.left;
        }
        self.board_refused(&error, left)
    }

    /// Asks again for the board of `project`, if its page is open and no
    /// change of its own is on its way. A change sent before the current
    /// session began belongs to another one.
    fn reload_if_open(&mut self, project: &ProjectId, ticket: Ticket) -> Vec<Command> {
        if ticket.0 <= self.session_began {
            return Vec::new();
        }
        match self.project_page_mut() {
            Some(page) if page.project.id == *project && !page.board.is_saving() => {
                self.load_board()
            }
            _ => Vec::new(),
        }
    }

    /// Says why a change was refused and asks again for what may have
    /// changed meanwhile.
    fn board_refused(&mut self, error: &GatewayError, left: Option<StatusGroup>) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let notice = match error.code() {
            Some("status_group_left_empty") => {
                BoardNotice::GroupLeftEmpty(left.unwrap_or(StatusGroup::ToDo))
            }
            // The statuses or the columns are not the ones we sent (D98).
            Some(
                "changed_meanwhile"
                | "status_not_found"
                | "incomplete_status_order"
                | "column_split",
            ) => BoardNotice::ChangedMeanwhile,
            Some("not_allowed") => BoardNotice::NotAllowed,
            Some("status_has_issues") => BoardNotice::HasIssues,
            Some("status_retiring") => BoardNotice::Retiring,
            Some(_) => BoardNotice::Failed(error.failure()),
            None => BoardNotice::Unreachable,
        };
        page.board.notice = Some(notice);
        match notice {
            // The role changed: the project is asked for again, and the
            // page is built again for the new role.
            BoardNotice::NotAllowed => {
                page.board.arranging = None;
                page.board.changing_mode = None;
                page.board.adding = None;
                page.board.renaming = None;
                self.refresh_project()
            }
            // What may have been saved with the answer lost is read, never
            // sent again.
            // The column came back, or someone started removing it: the
            // board is read again to show it (D42).
            BoardNotice::ChangedMeanwhile
            | BoardNotice::HasIssues
            | BoardNotice::Retiring
            | BoardNotice::Failed(_)
            | BoardNotice::Unreachable => {
                page.board.out_of_date = true;
                self.load_board()
            }
            _ => self.keep_polling(),
        }
    }
}
