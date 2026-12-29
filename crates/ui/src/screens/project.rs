//! The page of one project: its header and two tabs (D39). «Tablero» is
//! its board, where the admin configures the workflow (E5-1,
//! `docs/mockups/proyecto-flujo.html`); «Miembros», its members (E3-1,
//! E3-2) with the project code for its admin (E3-5), as approved in
//! `docs/mockups/proyecto-miembros.html` (D36).

use crate::app::Ticket;
use crate::gateway::{
    AccountId, BoardIssue, BoardMode, Failure, GitHubRepository, IssueId, OpenedProject,
    ProjectEdit, ProjectId, ProjectRole, ProjectRules, Sprint, SprintState, Version,
};
use crate::screens::account::Loadable;
use crate::screens::activity::ActivityTab;
use crate::screens::ai::AiTab;
use crate::screens::board::{Board, EpicSummary};
use crate::screens::bulk::DrawnSelection;
use crate::screens::create::{KeyError, NameError};
use crate::screens::github::GitHubTab;
use crate::screens::list::ListTab;
use crate::screens::organization::CopyTarget;
use crate::screens::project_plugins::ProjectPluginsTab;
use crate::screens::release_notes::{NotesView, ReleaseNotes};
use crate::screens::reports::ReportsTab;
use crate::screens::sprints::{
    SprintCloseConfirmation, SprintForm, SprintStartConfirmation, SprintStartNotice,
};
use crate::screens::timeline::{Day, Plan, Timeline, TimelineLink, TimelineRow};
use crate::screens::versions::Versions;

/// A section of the backlog view (E6-4, D57): a sprint, active or planned,
/// or the backlog, with its rows in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BacklogSection<'a> {
    /// `None` is the backlog: the issues without a sprint.
    pub sprint: Option<&'a Sprint>,
    pub issues: Vec<&'a BoardIssue>,
}

/// How a sprint an issue is in is named (E6-2, D55).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintLabel<'a> {
    /// A planned or active sprint of the list, by its name.
    Listed(&'a str),
    /// Not in the list that was read: it was closed.
    Closed,
    /// The list has not been read yet: nothing is said about it.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectView {
    Loading(ProjectId),
    Loaded(Box<ProjectPage>),
    /// It does not exist, or the person is not a member (D24).
    NotFound,
    /// No answer; it can be retried.
    Failed(ProjectId),
}

/// A person of the project, with the name the organization gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMember {
    pub account_id: AccountId,
    pub username: String,
    pub role: ProjectRole,
}

/// A person of the organization who can be added (E3-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub account_id: AccountId,
    pub username: String,
}

/// A notice above the members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectNotice {
    /// Removed by the admin looking: the person's name.
    Removed(String),
    /// `last_project_admin`.
    LastAdmin,
    /// `changed_meanwhile`: the members were loaded again.
    ChangedMeanwhile,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// The dialog open on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectDialog {
    /// Choose someone of the organization and their role.
    Add {
        candidates: Vec<Candidate>,
        chosen: Option<AccountId>,
        role: ProjectRole,
        pending: Option<Ticket>,
    },
    /// Confirm removing someone, maybe oneself.
    Remove {
        account_id: AccountId,
        username: String,
        pending: Option<Ticket>,
    },
    RegenerateCode {
        pending: Option<Ticket>,
    },
    /// Change its name, its key and its description (E2-4).
    Edit(ProjectForm),
    /// Decide its rules (E2-6).
    Rules(RulesForm),
    /// Delete the project, after typing its key (E2-3).
    Delete {
        typed: String,
        /// What was typed is not the key: nothing was sent.
        mismatch: bool,
        failure: Option<Failure>,
        pending: Option<Ticket>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptionError {
    /// `project_description_too_long`.
    TooLong,
    /// `project_description_invalid_character`.
    InvalidCharacter,
}

/// An answer to a change of the project that belongs to no field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailsNotice {
    /// `changed_meanwhile`: the form shows the project as it is now.
    ChangedMeanwhile,
    Failed(Failure),
}

/// The form that changes the project (E2-4, D68). As in the dialog to
/// create it, the rules live in the domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectForm {
    pub(crate) name: String,
    pub(crate) key: String,
    pub(crate) description: String,
    pub(crate) revision: u32,
    pub(crate) pending: Option<Ticket>,
    pub(crate) name_error: Option<NameError>,
    pub(crate) key_error: Option<KeyError>,
    pub(crate) description_error: Option<DescriptionError>,
    pub(crate) notice: Option<DetailsNotice>,
}

impl ProjectForm {
    pub(crate) fn of(project: &OpenedProject) -> Self {
        Self {
            name: project.name.clone(),
            key: project.key.clone(),
            description: project.description.clone().unwrap_or_default(),
            revision: project.revision,
            pending: None,
            name_error: None,
            key_error: None,
            description_error: None,
            notice: None,
        }
    }

    pub(crate) fn edit(&self) -> ProjectEdit {
        ProjectEdit {
            name: self.name.clone(),
            key: self.key.clone(),
            description: self.description.clone(),
            revision: self.revision,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Always in upper case, as the domain keeps it.
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn name_error(&self) -> Option<NameError> {
        self.name_error
    }

    pub fn key_error(&self) -> Option<&KeyError> {
        self.key_error.as_ref()
    }

    pub fn description_error(&self) -> Option<DescriptionError> {
        self.description_error
    }

    pub fn notice(&self) -> Option<DetailsNotice> {
        self.notice
    }
}

/// One of the rules of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectRule {
    ParallelSprints,
    DeleteWithSubtasks,
    ReleaseWithOpenIssues,
}

/// The rules of the project as the admin is leaving them (E2-6, D86).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulesForm {
    pub(crate) rules: ProjectRules,
    pub(crate) revision: u32,
    pub(crate) pending: Option<Ticket>,
    pub(crate) notice: Option<DetailsNotice>,
}

impl RulesForm {
    pub(crate) fn of(project: &OpenedProject) -> Self {
        Self {
            rules: project.rules,
            revision: project.revision,
            pending: None,
            notice: None,
        }
    }

    pub(crate) fn toggle(&mut self, rule: ProjectRule) {
        let value = match rule {
            ProjectRule::ParallelSprints => &mut self.rules.parallel_sprints,
            ProjectRule::DeleteWithSubtasks => &mut self.rules.delete_with_subtasks,
            ProjectRule::ReleaseWithOpenIssues => &mut self.rules.release_with_open_issues,
        };
        *value = !*value;
    }

    pub fn rules(&self) -> ProjectRules {
        self.rules
    }

    pub fn notice(&self) -> Option<DetailsNotice> {
        self.notice
    }
}

impl ProjectDialog {
    /// A form that waits for the project as it is now, after someone else
    /// changed it, filled again with it; any other dialog as it is.
    pub(crate) fn refilled(self, project: &OpenedProject) -> Self {
        let changed = Some(DetailsNotice::ChangedMeanwhile);
        match self {
            Self::Edit(form) if form.notice == changed => Self::Edit(ProjectForm {
                notice: form.notice,
                ..ProjectForm::of(project)
            }),
            Self::Rules(form) if form.notice == changed => Self::Rules(RulesForm {
                notice: form.notice,
                ..RulesForm::of(project)
            }),
            other => other,
        }
    }

    pub fn is_sending(&self) -> bool {
        match self {
            Self::Add { pending, .. }
            | Self::Remove { pending, .. }
            | Self::RegenerateCode { pending }
            | Self::Edit(ProjectForm { pending, .. })
            | Self::Rules(RulesForm { pending, .. })
            | Self::Delete { pending, .. } => pending.is_some(),
        }
    }
}

/// The tab of the project on screen (D39).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTab {
    Board,
    /// The backlog view (E6-4, D57).
    Backlog,
    /// The list of its issues, searched with queries (E8-1, E8-3).
    List,
    /// The issues in time (E7-3, D77).
    Timeline,
    Sprints,
    /// Its versions (E7-1, D84).
    Versions,
    Members,
    /// What happened in it (E10-2, D96).
    Activity,
    /// How it is going (E10-1, D97).
    Reports,
    /// Its repositories of GitHub (E12-1), only for its admins.
    GitHub,
    /// The conversation with the AI (E14-4).
    Ai,
    /// The plugins it uses (E11-3), only for its admins.
    Plugins,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPage {
    pub(crate) project: OpenedProject,
    pub(crate) tab: ProjectTab,
    pub(crate) board: Board,
    /// How the board works, asked for on a tab that does not read it, and
    /// the ticket of that read (E5-3).
    pub(crate) mode: Option<BoardMode>,
    pub(crate) mode_read: Option<Ticket>,
    pub(crate) sprints: Loadable<Vec<Sprint>>,
    pub(crate) sprints_loading: Option<Ticket>,
    pub(crate) sprint_form: Option<SprintForm>,
    pub(crate) sprint_start: Option<SprintStartConfirmation>,
    /// The confirmation of closing the active sprint (E6-3, D56).
    pub(crate) sprint_close: Option<SprintCloseConfirmation>,
    pub(crate) sprint_notice: Option<SprintStartNotice>,
    /// The versions (E7-1, D84).
    pub(crate) versions: Versions,
    pub(crate) members: Loadable<Vec<ProjectMember>>,
    pub(crate) loading: Option<Ticket>,
    /// The active people of the organization not in the project.
    pub(crate) candidates: Vec<Candidate>,
    /// Everyone the organization names, in the project or not: whoever left
    /// it is still in its activity (E10-2).
    pub(crate) people: Vec<(AccountId, String)>,
    pub(crate) code: Option<String>,
    pub(crate) code_loading: Option<Ticket>,
    /// The project code could not be loaded; it can be retried.
    pub(crate) code_failed: bool,
    pub(crate) copied: Option<CopyTarget>,
    pub(crate) dialog: Option<ProjectDialog>,
    pub(crate) notice: Option<ProjectNotice>,
    /// A change of role on its way: whose, and the role they had.
    pub(crate) saving: Option<(Ticket, AccountId, ProjectRole)>,
    /// The project asked for again, to learn one's own role after a change
    /// of it whose answer did not come.
    pub(crate) refreshing: Option<Ticket>,
    pub(crate) github: GitHubTab,
    pub(crate) ai: AiTab,
    pub(crate) plugins: ProjectPluginsTab,
    pub(crate) timeline: Timeline,
    pub(crate) list: ListTab,
    pub(crate) activity: ActivityTab,
    pub(crate) reports: ReportsTab,
}

impl ProjectPage {
    pub(crate) fn new(project: OpenedProject, tab: ProjectTab) -> Self {
        Self {
            project,
            tab,
            board: Board::new(),
            mode: None,
            mode_read: None,
            sprints: Loadable::Loading,
            sprints_loading: None,
            sprint_form: None,
            sprint_start: None,
            sprint_close: None,
            sprint_notice: None,
            versions: Versions::default(),
            members: Loadable::Loading,
            loading: None,
            candidates: Vec::new(),
            people: Vec::new(),
            code: None,
            code_loading: None,
            code_failed: false,
            copied: None,
            dialog: None,
            notice: None,
            saving: None,
            refreshing: None,
            github: GitHubTab::default(),
            ai: AiTab::default(),
            plugins: ProjectPluginsTab::default(),
            timeline: Timeline::default(),
            list: ListTab::default(),
            activity: ActivityTab::default(),
            reports: ReportsTab::default(),
        }
    }

    pub fn project(&self) -> &OpenedProject {
        &self.project
    }

    /// Whether releasing a version asks where its open issues go (E7-1): if
    /// the rules prevent releasing with any, there is nothing to ask (E2-6).
    pub fn asks_release_destination(&self) -> bool {
        self.project.rules.release_with_open_issues
    }

    pub fn tab(&self) -> ProjectTab {
        self.tab
    }

    pub fn github(&self) -> &GitHubTab {
        &self.github
    }

    /// Whether there is a tab «GitHub»: for who manages the project, if the
    /// project uses the plugin or it is the one on screen.
    pub fn shows_github(&self) -> bool {
        self.manages() && (self.github.is_on() || self.tab == ProjectTab::GitHub)
    }

    pub fn ai(&self) -> &AiTab {
        &self.ai
    }

    /// Whether there is a tab «Asistente»: for whoever sees the project, if
    /// the project uses the plugin or it is the one on screen.
    pub fn shows_ai(&self) -> bool {
        self.ai.is_on() || self.tab == ProjectTab::Ai
    }

    pub fn plugins(&self) -> &ProjectPluginsTab {
        &self.plugins
    }

    /// Whether there is a tab «Plugins»: for who manages the project, if the
    /// organization uses any, it is the one on screen, or they could not be
    /// loaded: it is where to try again.
    pub fn shows_plugins(&self) -> bool {
        self.manages()
            && (!self.plugins.list().is_empty()
                || self.plugins.state == Loadable::Failed
                || self.tab == ProjectTab::Plugins)
    }

    /// The repositories left connected in a project that turned GitHub off:
    /// from the tab «Plugins» they can still be disconnected (D80). None
    /// while GitHub is on there, or is not known to be off.
    pub fn kept_repositories(&self) -> Option<&[GitHubRepository]> {
        let listed = self.plugins.list().iter().any(|one| one.id == "github");
        let off = listed
            && !self.plugins.is_on("github")
            && self.github.state.loaded().is_some_and(|github| !github.on);
        off.then(|| self.github.repositories())
    }

    /// Whether there is somewhere to go from here to set a plugin up: a tab
    /// of the project or, for MCP, «Mi cuenta», where each person connects
    /// their own assistant. The AI is connected for the whole organization.
    pub fn is_configurable(&self, id: &str) -> bool {
        match id {
            "github" | "mcp" => self.plugins.is_saved_on(id),
            "ai" => self.plugins.is_saved_on(id) && self.ai.may_configure(),
            _ => false,
        }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// How the board works, if it is known: what the board read, or else
    /// what was asked only for this (E5-3, D100).
    pub fn board_mode(&self) -> Option<BoardMode> {
        self.board.mode().or(self.mode)
    }

    /// Whether the sprints are part of the project's pages: not in a
    /// continuous board. While the mode is unknown, they are (E5-3, D100).
    pub fn shows_sprints(&self) -> bool {
        self.board_mode() != Some(BoardMode::Kanban)
    }

    /// The sprint a card or the panel says an issue is in (E6-2, D55; E5-3).
    pub fn shown_sprint_of<'a>(&'a self, issue: &'a BoardIssue) -> Option<&'a str> {
        self.board.sprint_of(issue).filter(|_| self.shows_sprints())
    }

    /// Whether the edit form of the issue offers a sprint (E6-2, D55). Where
    /// it does not, the issue keeps the one it has (E5-3).
    pub fn offers_sprint(&self, issue: &BoardIssue) -> bool {
        self.shows_sprints() && Board::takes_sprint(issue)
    }

    /// The sprints drawn in the timeline, whose days their issues take: not
    /// the planned ones of a continuous board (E5-3, D100).
    pub fn timeline_sprints(&self) -> Vec<&Sprint> {
        self.sprints
            .loaded()
            .into_iter()
            .flatten()
            .filter(|sprint| self.shows_sprints() || sprint.state != SprintState::Planned)
            .collect()
    }

    /// The sprints an issue may go to (E6-2, D55): the planned and the
    /// active ones, as the list read them. None until they are read.
    pub fn sprint_options(&self) -> Vec<&Sprint> {
        match &self.sprints {
            Loadable::Loaded(sprints) => sprints
                .iter()
                .filter(|sprint| sprint.state != SprintState::Closed)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// How the interface names a sprint an issue is in (E6-2, D55): by its
    /// name if the list has it, as closed if the list was read and does not
    /// have it (D52 lists only planned and active sprints), and not at all
    /// while the list is unknown, so an open sprint is never called closed
    /// just because the list has not arrived.
    pub fn sprint_label(&self, id: &str) -> SprintLabel<'_> {
        match &self.sprints {
            Loadable::Loaded(sprints) => sprints
                .iter()
                .find(|sprint| sprint.id == id)
                .map_or(SprintLabel::Closed, |sprint| {
                    SprintLabel::Listed(sprint.name.as_str())
                }),
            _ => SprintLabel::Unknown,
        }
    }

    /// The versions (E7-1, D84).
    pub fn versions(&self) -> &Versions {
        &self.versions
    }

    /// The release notes open (E7-2, D85), with the issues read last.
    pub fn release_notes(&self) -> Option<NotesView> {
        let open = self.versions.notes.as_ref()?;
        let version = self.versions.find(&open.version)?;
        let board = &self.board;
        if board.gave_up_reading() {
            return Some(NotesView::Failed);
        }
        if board.workflow().loaded().is_none() || !board.has_issues_read() {
            return Some(NotesView::Loading);
        }
        let moving = board
            .released
            .as_ref()
            .is_some_and(|(left, _)| *left == version.id);
        Some(NotesView::Ready(Box::new(ReleaseNotes::of(
            version, board, moving,
        ))))
    }

    /// The versions an issue may go to (E7-1, D84): the unreleased ones,
    /// and the one it has, which it keeps even once released.
    pub fn version_options(&self, issue: &BoardIssue) -> Vec<&Version> {
        let mut options = self.versions.unreleased();
        if let Some(kept) = issue.version.as_deref()
            && !options.iter().any(|version| version.id == kept)
        {
            options.extend(self.versions.find(kept));
        }
        options
    }

    pub fn sprints(&self) -> &Loadable<Vec<Sprint>> {
        &self.sprints
    }

    pub fn sprint_form(&self) -> Option<&SprintForm> {
        self.sprint_form.as_ref()
    }

    pub fn sprint_start(&self) -> Option<&SprintStartConfirmation> {
        self.sprint_start.as_ref()
    }

    pub fn sprint_close(&self) -> Option<&SprintCloseConfirmation> {
        self.sprint_close.as_ref()
    }

    /// Whether «Cerrar» is offered on that sprint (E6-3, D56): it is the
    /// active one, and the person manages the planning.
    pub fn can_close_sprint(&self, id: &str) -> bool {
        self.manages_planning()
            && self.sprints.loaded().is_some_and(|sprints| {
                sprints.iter().any(|sprint| {
                    sprint.id == id && sprint.state == crate::gateway::SprintState::Active
                })
            })
    }

    /// The sprints the unfinished issues of a closed sprint may go to: the
    /// planned ones (E6-3, D56).
    pub fn close_destinations(&self) -> Vec<&Sprint> {
        self.sprints
            .loaded()
            .map(|sprints| {
                sprints
                    .iter()
                    .filter(|sprint| sprint.state == crate::gateway::SprintState::Planned)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn sprint_notice(&self) -> Option<SprintStartNotice> {
        self.sprint_notice
    }

    pub fn can_start_sprint(&self, id: &str) -> bool {
        self.manages_planning()
            && self.sprints.loaded().is_some_and(|sprints| {
                sprints.iter().any(|sprint| {
                    sprint.id == id && sprint.state == crate::gateway::SprintState::Planned
                })
            })
    }

    /// The admin of the project configures its workflow; the rule lives in
    /// the domain (`ProjectAction::ConfigureProject`, D26).
    pub fn configures(&self) -> bool {
        self.project.role == ProjectRole::Admin
    }

    /// The admins and the members of the project create issues; whoever
    /// only reads does not (`ProjectAction::WriteIssues`, D44).
    pub fn writes(&self) -> bool {
        self.project.role != ProjectRole::ReadOnly
    }

    /// Every member takes the issues out to a file (`ProjectAction::ExportData`).
    pub fn exports_data(&self) -> bool {
        true
    }

    /// Whoever writes brings issues from a file (`ProjectAction::ImportData`).
    pub fn imports_data(&self) -> bool {
        self.project.role != ProjectRole::ReadOnly
    }

    /// Whether a card of the board may be dragged (E5-4, D54): whoever may
    /// write in the project, one move at a time.
    pub fn can_drag_cards(&self) -> bool {
        self.writes() && self.board.may_move_cards()
    }

    /// «Subir» in the panel of the issue (E5-4, D54): not on the first card
    /// of its column.
    pub fn can_move_up(&self) -> bool {
        self.can_reorder_panel_issue(false)
    }

    /// «Bajar» in the panel of the issue (E5-4, D54): not on the last card
    /// of its column.
    pub fn can_move_down(&self) -> bool {
        self.can_reorder_panel_issue(true)
    }

    /// Like the status selector (E4-3): whoever may write, while nothing
    /// else of the issue is on its way, it is not being edited nor its
    /// deletion confirmed, and no other move is on its way. Only on the
    /// board: they order within a column, with the board's own filter,
    /// which the backlog view neither shows nor uses; there each row has
    /// its own «Subir» and «Bajar» (E6-4, D57).
    fn can_reorder_panel_issue(&self, below: bool) -> bool {
        let Some(panel) = self.board.panel() else {
            return false;
        };
        self.panel_orders_in_column()
            && self.writes()
            && self.board.may_move_cards()
            && !panel.is_busy()
            && !panel.is_editing()
            && !panel.is_confirming_delete()
            && self.board.neighbour(panel.issue(), below).is_some()
    }

    /// The sections of the backlog view (E6-4, D57), from top to bottom:
    /// the active sprint, the planned ones in the order of their list
    /// (D52) and the backlog. `None` until both the issues and the sprints
    /// are read: without the sprints, which issues are in a closed one
    /// cannot be told.
    pub fn backlog_sections(&self) -> Option<Vec<BacklogSection<'_>>> {
        let Loadable::Loaded(sprints) = &self.sprints else {
            return None;
        };
        if !matches!(self.board.issues, Loadable::Loaded(_)) {
            return None;
        }
        // A continuous board has only the backlog (E5-3, D100).
        let sprints = sprints.iter().filter(|_| !self.board.is_continuous());
        let active = sprints
            .clone()
            .filter(|sprint| sprint.state == SprintState::Active);
        let planned = sprints.filter(|sprint| sprint.state == SprintState::Planned);
        let mut sections: Vec<BacklogSection<'_>> = active
            .chain(planned)
            .map(|sprint| BacklogSection {
                sprint: Some(sprint),
                issues: self.board.backlog_issues(Some(&sprint.id)),
            })
            .collect();
        sections.push(BacklogSection {
            sprint: None,
            issues: self.board.backlog_issues(None),
        });
        Some(sections)
    }

    /// The epics of the panel of the backlog view (E6-4, D95); none until
    /// its sections are read.
    pub fn backlog_epics(&self) -> Vec<EpicSummary<'_>> {
        if self.backlog_sections().is_none() {
            return Vec::new();
        }
        self.board.epics()
    }

    /// Whether a row of the backlog view may be dragged (E6-4, D57): as a
    /// card of the board, one move at a time in the project.
    pub fn can_drag_backlog(&self) -> bool {
        self.can_drag_cards()
    }

    /// «Subir» of a row of the backlog view: not on the first one of its
    /// section.
    pub fn can_move_up_in_backlog(&self, issue: &IssueId) -> bool {
        self.can_drag_cards() && self.board.backlog_neighbour(issue, false).is_some()
    }

    /// «Bajar» of a row of the backlog view: not on the last one of its
    /// section.
    pub fn can_move_down_in_backlog(&self, issue: &IssueId) -> bool {
        self.can_drag_cards() && self.board.backlog_neighbour(issue, true).is_some()
    }

    /// Whether the panel offers «Subir» and «Bajar» in its column: on the
    /// board, not in the backlog view (E6-4, D57) nor in the timeline.
    pub fn panel_orders_in_column(&self) -> bool {
        self.tab == ProjectTab::Board
    }

    pub fn list(&self) -> &ListTab {
        &self.list
    }

    /// The rows of the list: the issues of the page the search found, in its
    /// order, up to the rows drawn. An identifier the page does not have is
    /// left out: no row is made up.
    pub fn list_rows(&self) -> Vec<&BoardIssue> {
        let Some(found) = self.list.result() else {
            return Vec::new();
        };
        found
            .iter()
            .filter_map(|id| self.board.issue(id))
            .take(self.list.row_limit())
            .collect()
    }

    /// What the checkbox of the header of the list shows (E8-4).
    pub fn drawn_selection(&self) -> DrawnSelection {
        let drawn = self.list_rows();
        DrawnSelection::of(
            drawn.iter().map(|issue| &issue.id),
            self.list.bulk().selected(),
        )
    }

    /// Who issues may be assigned to: whoever may write in the project.
    pub fn assignable(&self) -> Vec<&ProjectMember> {
        self.members
            .loaded()
            .into_iter()
            .flatten()
            .filter(|member| member.role != ProjectRole::ReadOnly)
            .collect()
    }

    pub fn activity(&self) -> &ActivityTab {
        &self.activity
    }

    pub fn reports(&self) -> &ReportsTab {
        &self.reports
    }

    /// The name of a person, in the project or not, once they are read. None
    /// for one the organization no longer names.
    pub fn person_name(&self, account: &AccountId) -> Option<&str> {
        let member = || {
            let members = self.members.loaded()?;
            let member = members.iter().find(|one| one.account_id == *account)?;
            Some(member.username.as_str())
        };
        self.people
            .iter()
            .find(|(id, _)| id == account)
            .map(|(_, username)| username.as_str())
            .or_else(member)
    }

    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// The issues in time (E7-3, D77). `None` until both the issues and
    /// the sprints are read: a sprint gives dates to its issues.
    fn plan(&self) -> Option<Plan<'_>> {
        self.sprints.loaded()?;
        matches!(self.board.issues, Loadable::Loaded(_))
            .then(|| Plan::new(&self.board, self.timeline_sprints(), &self.timeline))
    }

    /// The rows of the timeline, from top to bottom.
    pub fn timeline_rows(&self) -> Option<Vec<TimelineRow>> {
        self.plan().map(|plan| plan.rows())
    }

    /// What must be done before what, among the bars shown (E4-9, D78).
    pub fn timeline_links(&self) -> Option<Vec<TimelineLink>> {
        self.plan().map(|plan| plan.links())
    }

    /// The first and last day the timeline shows, if today is `today`.
    pub fn timeline_days(&self, today: Day) -> Option<(Day, Day)> {
        self.plan().map(|plan| plan.days(today))
    }

    /// Whether a bar of the timeline may be moved: whoever writes, one
    /// change at a time and not while an issue is being moved, which would
    /// change the revision the dates are saved from.
    pub fn can_move_bars(&self) -> bool {
        self.writes() && self.timeline.change.is_none() && !self.board.is_moving_an_issue()
    }

    /// Members and admins manage planning; read-only members only view it.
    pub fn manages_planning(&self) -> bool {
        self.writes()
    }

    /// The admin of the project manages its members and its code; the rule
    /// lives in the domain (`ProjectAction::ManageMembers`).
    pub fn manages(&self) -> bool {
        self.project.role == ProjectRole::Admin
    }

    pub fn members(&self) -> &Loadable<Vec<ProjectMember>> {
        &self.members
    }

    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    /// The project code could not be loaded: «Reintentar» asks for it again.
    pub fn code_failed(&self) -> bool {
        self.code_failed
    }

    /// A change of role is on its way: the others wait for its answer.
    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn copied(&self) -> Option<CopyTarget> {
        self.copied
    }

    pub fn dialog(&self) -> Option<&ProjectDialog> {
        self.dialog.as_ref()
    }

    pub fn notice(&self) -> Option<&ProjectNotice> {
        self.notice.as_ref()
    }

    /// Whose role is being saved.
    pub fn saving(&self) -> Option<&AccountId> {
        self.saving.as_ref().map(|(_, account, _)| account)
    }
}
