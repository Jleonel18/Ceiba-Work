//! The words of the interface, in Spanish (D32, D34) and in English (D35).
//!
//! Both languages fill the same [`Texts`], so a text without its translation
//! does not compile. The state of `ceiba-ui` never carries text: it only
//! knows which [`Language`] is chosen. A text around a value is a pair (or
//! a trio) of the words before and after it, so the views can put the value
//! in between, as it changes.

use ceiba_ui::Language;
use ceiba_ui::gateway::{Failure, OrganizationRole, ProjectRole, SessionStatus};
use ceiba_ui::screens::create::{KeyError, NAME_MAX_LENGTH, NameError};
use ceiba_ui::screens::join::JoinNotice;
use ceiba_ui::screens::login::LoginNotice;

/// A notice: the sentence in bold and its explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notice {
    pub title: &'static str,
    pub detail: &'static str,
}

/// The words before and after a value.
pub type Around = (&'static str, &'static str);

/// The notice of each kind of failure (E19-3, D64): whether the person can
/// fix it, or the system failed.
#[derive(Debug)]
pub struct FailureTexts {
    pub invalid: Notice,
    pub not_allowed: Notice,
    pub not_found: Notice,
    pub changed_meanwhile: Notice,
    pub busy: Notice,
    /// Shown without internal details; the code goes under it.
    pub system: Notice,
    /// The same, when the answer could not be read: what was asked may
    /// have been done, so it does not invite trying again blindly.
    pub system_unknown: Notice,
    /// No answer: not a failure of the system, and it may be the
    /// connection, so it never says the person is offline.
    pub unreachable: Notice,
    /// Before the code of a failure of the system.
    pub code: &'static str,
}

/// The questions of the first launch and the page «Plugins» (E11-4, D71).
#[derive(Debug)]
pub struct BellTexts {
    pub title: &'static str,
    /// After how many are unread, for screen readers.
    pub unread: &'static str,
    pub all_read: &'static str,
    pub empty: &'static str,
    // After who did it.
    pub assigned: &'static str,
    pub mentioned: &'static str,
    pub commented: &'static str,
    /// Around the name of the status.
    pub status_changed: Around,
}

/// The questions of the first launch and the page «Plugins» (E11-4, D71).
#[derive(Debug)]
pub struct PluginTexts {
    pub title: &'static str,
    pub lead: &'static str,
    pub back: &'static str,
    /// The first question, and the same one asked later in the page.
    pub use_title: &'static str,
    pub use_sub: &'static str,
    pub use_now: &'static str,
    /// Each answer, with what it means.
    pub personal: Notice,
    pub team: Notice,
    pub choose_title: &'static str,
    pub choose_sub: &'static str,
    pub choose: &'static str,
    /// Of a plugin this version does not have yet.
    pub coming: &'static str,
    pub coming_note: &'static str,
    pub go_on: &'static str,
    pub go_on_without: &'static str,
    pub save: &'static str,
    pub saving: &'static str,
    pub saved: Notice,
    pub changed_meanwhile: Notice,
    pub load_failed: Notice,
    pub answers_not_saved: Notice,
    /// On the desktop: a team needs a server.
    pub server_title: &'static str,
    pub server_sub: &'static str,
    pub server_guide: &'static str,
    pub stay_personal: &'static str,
    // The name of each plugin and what it does.
    pub notifications: Notice,
    pub email: Notice,
    pub github: Notice,
    pub mcp: Notice,
    pub ai: Notice,
}

/// Connecting an AI assistant, in «Mi cuenta» (E1-12, E14-7, D73).
#[derive(Debug)]
pub struct AssistantTexts {
    pub title: &'static str,
    pub help: &'static str,
    pub token: &'static str,
    pub name: &'static str,
    pub name_help: &'static str,
    pub name_missing: &'static str,
    pub name_invalid: &'static str,
    pub access: &'static str,
    pub can: &'static str,
    /// Each answer, with what it means.
    pub read: Notice,
    pub write: Notice,
    /// The same two, short, in the table.
    pub reads: &'static str,
    pub writes: &'static str,
    pub create: &'static str,
    pub creating: &'static str,
    pub created: Notice,
    pub command_help: &'static str,
    pub copy_command: &'static str,
    pub others: &'static str,
    pub address: &'static str,
    pub token_text: &'static str,
    pub active: &'static str,
    pub expired: &'static str,
    pub password_changed: &'static str,
    pub revoked: &'static str,
    pub revoke: &'static str,
    pub revoked_title: &'static str,
    /// Around the name of the token.
    pub revoked_detail: Around,
    pub load_failed: Notice,
}

impl PluginTexts {
    /// The words of a plugin; one the interface does not know goes by its
    /// identifier.
    pub fn plugin(&self, id: &str) -> Option<Notice> {
        match id {
            "notifications" => Some(self.notifications),
            "email" => Some(self.email),
            "github" => Some(self.github),
            "mcp" => Some(self.mcp),
            "ai" => Some(self.ai),
            _ => None,
        }
    }
}

/// Every word of the interface, in one language.
#[derive(Debug)]
pub struct Texts {
    /// The name of the language selector, for screen readers.
    pub language: &'static str,

    // Sign in (E1-3).
    pub ceiba_alt: &'static str,
    pub headline: &'static str,
    pub tagline: &'static str,
    pub first_time: &'static str,
    pub register: &'static str,
    pub sign_in_title: &'static str,
    /// Around the name of the server.
    pub sign_in_to: Around,
    pub username: &'static str,
    pub username_placeholder: &'static str,
    pub password: &'static str,
    pub password_placeholder: &'static str,
    pub show_password: &'static str,
    pub hide_password: &'static str,
    pub username_missing: &'static str,
    pub password_missing: &'static str,
    pub session_lasts: &'static str,
    pub enter: &'static str,
    pub entering: &'static str,
    pub forgot_password: &'static str,
    pub use_code: &'static str,
    pub login_generic: Notice,
    pub server_busy: Notice,
    pub session_ended: Notice,
    /// No answer, or one the interface did not expect.
    pub unexpected: Notice,
    /// What went wrong, by its kind, where the screen has no words of its
    /// own for the error (E19-3).
    pub failures: FailureTexts,
    pub bell: BellTexts,
    pub plugins: PluginTexts,
    pub assistant: AssistantTexts,

    /// Expelled from the only organization: around its name, and the rest.
    pub expelled: Around,
    pub expelled_detail: &'static str,

    // The bar.
    pub sections: &'static str,
    pub projects: &'static str,

    // My projects (E2-2).
    /// Around the name of the organization.
    pub projects_of: Around,
    pub join_with_code: &'static str,
    pub create_project: &'static str,
    pub loading_projects: &'static str,
    pub projects_failed: Notice,
    pub retry: &'static str,
    pub no_projects: Notice,
    pub no_projects_local: Notice,
    pub my_role: &'static str,
    pub all: &'static str,
    pub role_admin: &'static str,
    pub role_member: &'static str,
    pub role_read_only: &'static str,
    pub legend_admin: &'static str,
    pub legend_member: &'static str,
    pub legend_read_only: &'static str,
    /// Before the name of the organization, as the caption of the table.
    pub projects_in: &'static str,
    pub key: &'static str,
    pub name: &'static str,
    pub your_role: &'static str,
    pub actions: &'static str,
    pub open: &'static str,
    /// Before the name of the project, for screen readers.
    pub open_named: &'static str,
    pub last_opened: &'static str,
    pub back_to_it: &'static str,

    // Dialogs.
    pub close: &'static str,
    pub cancel: &'static str,

    // Join with a code (E3-5).
    pub join_title: &'static str,
    pub join_help: &'static str,
    pub project_code: &'static str,
    pub code_missing: &'static str,
    pub code_help: &'static str,
    pub join: &'static str,
    pub joining: &'static str,
    pub wrong_code: Notice,
    pub already_member: Notice,
    pub removed: Notice,

    // Create a project (E2-1).
    /// Around the name of the organization, then the words after the dot
    /// of the role.
    pub created_in: (&'static str, &'static str, &'static str),
    pub template: &'static str,
    pub scrum: &'static str,
    /// Around the name of the organization.
    pub key_help: Around,
    pub name_missing: &'static str,
    /// Around the longest name allowed.
    pub name_too_long: Around,
    pub key_missing: &'static str,
    pub key_too_short: &'static str,
    pub key_too_long: &'static str,
    pub key_invalid_character: &'static str,
    pub key_starts_with_digit: &'static str,
    /// Before the key, between it and the organization, and after it.
    pub key_taken: (&'static str, &'static str, &'static str),
    pub creating: &'static str,

    // A project.
    pub back_to_projects: &'static str,
    pub opening_project: &'static str,
    pub project_not_found: Notice,

    // Entry screens (E1-1, E1-2, E1-6; D36).
    pub setup_title: &'static str,
    pub workspace_title: &'static str,
    pub workspace_sub: &'static str,
    /// Around the name of the server.
    pub setup_sub: Around,
    pub organization_name: &'static str,
    pub organization_placeholder: &'static str,
    pub email: &'static str,
    pub email_placeholder: &'static str,
    pub choose_password: &'static str,
    pub owner_note: &'static str,
    pub create_organization: &'static str,
    pub start: &'static str,
    pub starting: &'static str,
    pub already_founded: Notice,
    pub have_account: &'static str,
    pub register_title: &'static str,
    /// Around the name of the server.
    pub register_sub: Around,
    pub team_code: &'static str,
    pub create_account: &'static str,
    pub creating_account: &'static str,
    pub wrong_team_code: Notice,
    pub back_to_sign_in: &'static str,
    pub reset_title: &'static str,
    pub reset_sub: &'static str,
    pub reset_code: &'static str,
    pub reset_code_placeholder: &'static str,
    pub reset_code_help: &'static str,
    pub new_password: &'static str,
    pub save_password: &'static str,
    pub saving: &'static str,
    pub invalid_reset_code: Notice,
    pub reset_done: Notice,
    pub organization_missing: &'static str,
    pub entry_username_missing: &'static str,
    pub email_missing: &'static str,
    pub entry_password_missing: &'static str,
    pub team_code_missing: &'static str,
    pub reset_code_missing: &'static str,
    pub username_help: &'static str,
    pub password_help: &'static str,
    pub organization_name_too_long: &'static str,
    pub username_length: &'static str,
    pub username_shape: &'static str,
    pub username_taken: &'static str,
    pub email_invalid: &'static str,
    pub email_taken: &'static str,
    pub password_too_short: &'static str,
    pub password_needs_uppercase: &'static str,
    pub password_needs_lowercase: &'static str,
    pub password_needs_symbol: &'static str,
    pub same_as_current: &'static str,
    pub wrong_current_password: &'static str,

    // The person's menu and «Mi cuenta» (E1-3, E1-4).
    pub my_account: &'static str,
    pub sign_out_failed: Notice,
    pub code_failed: &'static str,
    pub sign_out: &'static str,
    pub person_menu: &'static str,
    /// Between the role and the organization: «Owner de Taller Norte».
    pub of: &'static str,
    pub sessions: &'static str,
    pub sessions_help: &'static str,
    pub device: &'static str,
    pub started: &'static str,
    pub expires: &'static str,
    pub status: &'static str,
    pub this_session: &'static str,
    pub unnamed_device: &'static str,
    pub session_active: &'static str,
    pub session_closed: &'static str,
    pub session_expired: &'static str,
    pub close_session: &'static str,
    pub session_closed_title: &'static str,
    /// Around the name of the device.
    pub session_closed_detail: Around,
    pub sessions_failed: Notice,
    pub password_section: &'static str,
    pub password_section_help: &'static str,
    pub current_password: &'static str,
    pub change_password: &'static str,
    pub changing: &'static str,
    pub current_missing: &'static str,
    pub new_missing: &'static str,
    pub password_changed: Notice,
    pub password_too_many_attempts: Notice,

    // «Organización» (E1-5 to E1-8).
    pub organization: &'static str,
    pub organization_lead: &'static str,
    pub only_your_email: &'static str,
    pub you: &'static str,
    pub role_owner: &'static str,
    pub role_org_admin: &'static str,
    pub role_org_member: &'static str,
    pub state_active: &'static str,
    pub state_expelled: &'static str,
    pub filter_active: &'static str,
    pub filter_expelled: &'static str,
    pub team_code_help: Around,
    pub copy: &'static str,
    pub copied: &'static str,
    pub regenerate: &'static str,
    pub actions_of: &'static str,
    pub one_time_code: &'static str,
    pub expel_from: &'static str,
    pub readmit: &'static str,
    pub members_failed: Notice,
    pub expel_title: &'static str,
    /// Around the name of the organization.
    pub expel_help: Around,
    pub expel_lead: &'static str,
    pub expel: &'static str,
    /// Around the person and then the organization.
    pub readmitted: (&'static str, &'static str, &'static str),
    pub readmitted_detail: &'static str,
    pub reset_code_title: &'static str,
    /// Around the person.
    pub reset_code_dialog_help: Around,
    pub reset_code_lead: &'static str,
    pub generate_code: &'static str,
    pub reset_code_shown_help: &'static str,
    /// Before the date, between it and the time, and before the person.
    pub reset_code_expires: (&'static str, &'static str, &'static str),
    pub reset_code_where: &'static str,
    pub copy_code: &'static str,
    pub done: &'static str,
    /// Around the person.
    pub other_organization: Around,
    pub other_organization_detail: &'static str,
    pub regenerate_team_title: &'static str,
    pub code_stops: &'static str,
    /// Around the name of the organization.
    pub regenerate_team_lead: Around,
    pub changed_meanwhile: Notice,
    pub not_allowed: Notice,

    // The members of a project (E3-1, E3-2, E3-5).
    pub members: &'static str,
    /// Around the number of people.
    pub members_count: Around,
    pub add_member: &'static str,
    pub role_in_project: &'static str,
    /// Around the person.
    pub role_of: Around,
    pub remove: &'static str,
    pub leave: &'static str,
    /// Around the name of the organization.
    pub project_code_help: Around,
    pub roles: &'static str,
    pub legend_admin_short: &'static str,
    pub legend_member_short: &'static str,
    pub legend_read_only_short: &'static str,
    pub add_title: &'static str,
    /// Around the name of the organization.
    pub add_help: Around,
    pub person: &'static str,
    pub role: &'static str,
    pub admin_description: &'static str,
    pub member_description: &'static str,
    pub read_only_description: &'static str,
    pub add: &'static str,
    pub everyone_here: &'static str,
    /// Around the name of the organization.
    pub everyone_here_detail: Around,
    /// Before the person, between it and the project.
    pub remove_title: Around,
    pub remove_help: &'static str,
    /// Around the name of the organization.
    pub remove_lead: Around,
    /// Around the person.
    pub member_removed: Around,
    pub removed_detail: &'static str,
    pub last_admin: Notice,
    pub regenerate_project_title: &'static str,
    pub regenerate_project_lead: &'static str,
    pub project_members_failed: Notice,

    // Changing and deleting a project (E2-3, E2-4).
    pub edit_project: &'static str,
    pub edit_project_help: &'static str,
    pub project_description: &'static str,
    pub project_description_too_long: &'static str,
    pub project_description_invalid_character: &'static str,
    pub save_project: &'static str,
    pub project_changed_meanwhile: Notice,
    pub delete_project: &'static str,
    /// Before the name of the project.
    pub delete_project_title: Around,
    pub delete_project_help: &'static str,
    pub delete_project_lead: &'static str,
    /// Around the key of the project.
    pub delete_project_type: Around,
    pub delete_project_mismatch: &'static str,

    // The board of a project (E5-1, D39).
    pub board: BoardTexts,
    // Sprints of a project (E6-1).
    pub sprints: SprintsTexts,
    // The backlog view of a project (E6-4, D57).
    pub backlog: BacklogTexts,
}

/// The words of the board of a project (E5-1, D39).
#[derive(Debug)]
pub struct BoardTexts {
    pub tab_board: &'static str,
    pub tab_members: &'static str,
    pub tabs_label: &'static str,
    pub groups_label: &'static str,
    pub to_do: &'static str,
    pub in_progress: &'static str,
    pub done: &'static str,
    /// Before and after the word «sprints».
    pub mode: (&'static str, &'static str, &'static str),
    pub columns_label: &'static str,
    pub default_done: &'static str,
    pub no_issues: &'static str,
    /// Around the name of the status.
    pub move_column: Around,
    pub options_of: Around,
    pub group_of: Around,
    pub rename: &'static str,
    pub group: &'static str,
    pub move_left: &'static str,
    pub move_right: &'static str,
    pub make_default: &'static str,
    pub remove: &'static str,
    pub why_not_remove: &'static str,
    /// The label of a column being removed, and its only action (D42).
    pub retiring: &'static str,
    pub finish_removal: &'static str,
    /// Around the name of the status.
    pub new_name_of: Around,
    pub save: &'static str,
    pub add_status: &'static str,
    pub new_status: &'static str,
    pub add: &'static str,
    /// Around the name of the status.
    pub remove_title: Around,
    pub remove_help: &'static str,
    /// Before and after «todavía tiene tareas», and the bold words.
    pub remove_lead: (&'static str, &'static str, &'static str),
    pub name_missing: &'static str,
    pub name_taken: &'static str,
    pub name_too_long: &'static str,
    /// Around the group, and the detail.
    pub group_left_empty: (&'static str, &'static str, &'static str),
    /// Around the name of the status, and the detail.
    pub new_default_done: (&'static str, &'static str, &'static str),
    pub preparing: Notice,
    pub try_again: &'static str,
    pub changed_meanwhile: Notice,
    /// `status_has_issues` and `status_retiring` (D42).
    pub has_issues: Notice,
    pub retiring_notice: Notice,
    /// An issue in a column the board could not read yet (D44).
    pub unknown_column: Notice,
    // The issues on the board (E4-1, D44).
    pub new_issue: &'static str,
    pub new_issue_help: &'static str,
    pub issue_type: &'static str,
    /// Epic, story, task, bug and subtask.
    pub issue_types: [&'static str; 5],
    pub title: &'static str,
    pub description: &'static str,
    pub parent: &'static str,
    pub no_epic: &'static str,
    pub choose_parent: &'static str,
    pub create: &'static str,
    pub creating: &'static str,
    pub title_missing: &'static str,
    pub title_too_long: &'static str,
    pub parent_missing: &'static str,
    pub parent_no_longer_fits: &'static str,
    /// Around the key of the issue.
    pub issue_created: Around,
    pub issues_failed: Notice,
    pub form_changed_meanwhile: Notice,
    pub form_preparing: Notice,
    /// Around the key of the parent: of a subtask, and of an issue under
    /// an epic.
    pub parent_of: Around,
    pub in_epic: Around,
    /// Around the number of issues.
    pub issue_count: Around,
    // The panel of an issue (E4-2).
    pub edit: &'static str,
    pub assignee: &'static str,
    pub unassigned: &'static str,
    pub priority: &'static str,
    pub no_priority: &'static str,
    /// Lowest, low, medium, high and highest.
    pub priorities: [&'static str; 5],
    pub points: &'static str,
    pub labels: &'static str,
    pub labels_help: &'static str,
    pub epic: &'static str,
    pub start_date: &'static str,
    pub due_date: &'static str,
    pub save_changes: &'static str,
    pub points_invalid: &'static str,
    pub label_empty: &'static str,
    pub label_too_long: &'static str,
    pub too_many_labels: &'static str,
    pub label_repeated: &'static str,
    pub label_invalid_character: &'static str,
    pub start_after_due: &'static str,
    pub invalid_date: &'static str,
    pub assignee_not_allowed: &'static str,
    pub epic_with_points: &'static str,
    pub edit_changed_meanwhile: Notice,
    pub edit_unreachable: Notice,
    /// The status selector of the panel (E4-3).
    pub status: &'static str,
    pub moving: &'static str,
    pub move_changed_meanwhile: Notice,
    pub move_status_gone: Notice,
    pub move_unreachable: Notice,
    /// `rank_exhausted` after «Subir» or «Bajar» (E5-4, D54).
    pub move_rank_exhausted: Notice,
    /// «Subir» and «Bajar» in the panel: their words, their accessible
    /// names and the name of the pair (E5-4, D54).
    pub move_up: &'static str,
    pub move_down: &'static str,
    pub move_up_label: &'static str,
    pub move_down_label: &'static str,
    pub order_label: &'static str,
    /// Dragging the cards of the board (E5-4, D54): what a card is to a
    /// screen reader, how to move one without a pointer, and the notices
    /// about the last card dropped.
    pub card_role: &'static str,
    pub card_help: &'static str,
    pub card_changed_meanwhile: Notice,
    pub card_status_gone: Notice,
    pub card_rank_exhausted: Notice,
    pub card_unreachable: Notice,
    pub card_outcome_unknown: Notice,
    pub card_not_allowed: Notice,
    pub card_issue_gone: Notice,
    /// Deleting the issue from its panel (E4-8).
    pub delete: &'static str,
    pub deleting: &'static str,
    pub delete_confirm: Notice,
    pub delete_confirm_button: &'static str,
    pub delete_has_children: Notice,
    pub delete_unreachable: Notice,
    pub failed: Notice,
    pub loading: &'static str,
    pub adding: &'static str,
    pub saving: &'static str,
    // The comments of the issue (E4-4, D49).
    pub comments: &'static str,
    pub comments_loading: &'static str,
    pub no_comments: &'static str,
    pub comment_label: &'static str,
    pub comment_placeholder: &'static str,
    pub comment: &'static str,
    pub commenting: &'static str,
    pub comment_empty: &'static str,
    pub comment_too_long: &'static str,
    pub unknown_account: &'static str,
    pub comments_failed: Notice,
    pub comment_unreachable: Notice,
    /// Too many writes this minute (D51).
    pub too_fast: Notice,
    // Watchers and history of an issue (E4-7, D50).
    pub watching_count: &'static str,
    pub watchers_label: &'static str,
    pub watchers_loading: &'static str,
    pub watchers_failed: Notice,
    pub watch: &'static str,
    pub unwatch: &'static str,
    pub watch_saving: &'static str,
    pub watch_unreachable: Notice,
    pub issue_tabs_label: &'static str,
    pub history: &'static str,
    pub history_loading: &'static str,
    pub history_more: &'static str,
    pub no_history: &'static str,
    pub history_failed: Notice,
    pub history_created: &'static str,
    pub history_changed: &'static str,
    pub history_description: &'static str,
    pub history_transitioned: &'static str,
    pub history_transition_to: &'static str,
    pub history_commented: &'static str,
    pub history_empty: &'static str,
    pub history_unknown_parent: &'static str,
    /// The sprint of an issue (E6-2, D55).
    pub sprint: &'static str,
    pub backlog: &'static str,
    /// A sprint that is not listed: it was closed (D52).
    pub closed_sprint: &'static str,
    pub scope_label: &'static str,
    pub scope_active: &'static str,
    pub scope_all: &'static str,
    pub sprint_unavailable: &'static str,
    pub sprint_not_allowed: &'static str,
}

/// The words of the sprints tab and its create/edit dialog (E6-1).
#[derive(Debug)]
pub struct SprintsTexts {
    pub tab: &'static str,
    pub create: &'static str,
    pub start_action: &'static str,
    pub start_title: &'static str,
    pub start_sprint: &'static str,
    pub new_title: &'static str,
    pub edit_title: &'static str,
    pub goal: &'static str,
    pub start: &'static str,
    pub end: &'static str,
    pub no_dates: &'static str,
    /// Before the only date of a sprint that has a start but no end.
    pub from: &'static str,
    /// Before the only date of a sprint that has an end but no start.
    pub until: &'static str,
    pub planned: &'static str,
    pub active: &'static str,
    pub name_too_long: &'static str,
    pub goal_too_long: &'static str,
    pub dates_reversed: &'static str,
    pub date_malformed: &'static str,
    pub dates_required: Notice,
    pub another_sprint_active: Notice,
    pub already_active: Notice,
    pub start_closed: Notice,
    pub active_dates_required: &'static str,
    pub changed_meanwhile: Notice,
    pub unreachable: Notice,
    pub closed: Notice,
    /// Closing the active sprint (E6-3, D56).
    pub close_action: &'static str,
    pub close_title: &'static str,
    pub close_sprint: &'static str,
    pub close_help: &'static str,
    pub move_to: &'static str,
    pub backlog: &'static str,
    pub not_active: Notice,
    pub destination_not_planned: Notice,
}

/// The words of the backlog view of a project (E6-4, D57). The notices
/// after a row dropped are those of the cards of the board (E5-4).
#[derive(Debug)]
pub struct BacklogTexts {
    pub tab: &'static str,
    pub loading: &'static str,
    pub sections_label: &'static str,
    /// The heading of the section of the issues without a sprint.
    pub backlog: &'static str,
    pub active: &'static str,
    pub planned: &'static str,
    /// Around the number of issues of a section.
    pub count: Around,
    pub empty: &'static str,
    pub move_up: &'static str,
    pub move_down: &'static str,
    /// Around the key of the issue.
    pub move_up_of: Around,
    pub move_down_of: Around,
    /// Around the name of the status of a row.
    pub status_of: Around,
    pub row_role: &'static str,
    pub row_help: &'static str,
    pub sprints_failed: Notice,
    /// What a row dropped, or moved with «Subir» or «Bajar», answered.
    pub row_changed_meanwhile: Notice,
    pub row_rank_exhausted: Notice,
    pub row_unreachable: Notice,
    pub row_outcome_unknown: Notice,
    pub row_not_allowed: Notice,
    pub row_issue_gone: Notice,
}

/// The words of `language`.
pub fn of(language: Language) -> &'static Texts {
    match language {
        Language::Spanish => &SPANISH,
        Language::English => &ENGLISH,
    }
}

/// The languages of the selector, each named in itself (D35).
pub const LANGUAGES: [(Language, &str, &str); 2] = [
    (Language::Spanish, "ES", "Español"),
    (Language::English, "EN", "English"),
];

impl Texts {
    /// The words of a failure the screen has no words of its own for.
    pub fn failure(&self, failure: Failure) -> Notice {
        let words = &self.failures;
        match failure {
            Failure::Invalid => words.invalid,
            Failure::NotAllowed => words.not_allowed,
            Failure::NotFound => words.not_found,
            Failure::ChangedMeanwhile => words.changed_meanwhile,
            Failure::Busy => words.busy,
            Failure::System {
                outcome_unknown: false,
                ..
            } => words.system,
            Failure::System {
                outcome_unknown: true,
                ..
            } => words.system_unknown,
            Failure::Unreachable => words.unreachable,
        }
    }

    pub fn login_notice(&self, notice: LoginNotice) -> Notice {
        match notice {
            LoginNotice::Generic => self.login_generic,
            LoginNotice::ServerBusy => self.server_busy,
            LoginNotice::SessionEnded => self.session_ended,
            LoginNotice::Failed(failure) => self.failure(failure),
        }
    }

    pub fn join_notice(&self, notice: JoinNotice) -> Notice {
        match notice {
            JoinNotice::WrongCode => self.wrong_code,
            JoinNotice::AlreadyMember => self.already_member,
            JoinNotice::Removed => self.removed,
            JoinNotice::Failed(failure) => self.failure(failure),
        }
    }

    pub fn name_error(&self, error: NameError) -> String {
        match error {
            NameError::Missing => self.name_missing.to_owned(),
            NameError::TooLong => {
                let (before, after) = self.name_too_long;
                format!("{before}{NAME_MAX_LENGTH}{after}")
            }
        }
    }

    pub fn key_error(&self, error: &KeyError, organization: &str) -> String {
        match error {
            KeyError::Missing => self.key_missing.to_owned(),
            KeyError::TooShort => self.key_too_short.to_owned(),
            KeyError::TooLong => self.key_too_long.to_owned(),
            KeyError::InvalidCharacter => self.key_invalid_character.to_owned(),
            KeyError::StartsWithDigit => self.key_starts_with_digit.to_owned(),
            KeyError::Taken(key) => {
                let (before, between, after) = self.key_taken;
                format!("{before}{key}{between}{organization}{after}")
            }
        }
    }

    pub fn role(&self, role: ProjectRole) -> &'static str {
        match role {
            ProjectRole::Admin => self.role_admin,
            ProjectRole::Member => self.role_member,
            ProjectRole::ReadOnly => self.role_read_only,
        }
    }

    /// What a person with each role can do, for the legend of the rail.
    pub fn role_legend(&self, role: ProjectRole) -> &'static str {
        match role {
            ProjectRole::Admin => self.legend_admin,
            ProjectRole::Member => self.legend_member,
            ProjectRole::ReadOnly => self.legend_read_only,
        }
    }
}

impl Texts {
    /// The words of an error code of the API about a field (D36).
    pub fn field_error(&self, code: &str) -> &'static str {
        match code {
            "organization_name_too_long" => self.organization_name_too_long,
            "username_too_short" | "username_too_long" => self.username_length,
            "username_invalid_character"
            | "username_invalid_start"
            | "username_invalid_end"
            | "username_consecutive_separators" => self.username_shape,
            "username_taken" => self.username_taken,
            "email_malformed" | "email_too_long" => self.email_invalid,
            "email_taken" => self.email_taken,
            "password_too_short" => self.password_too_short,
            "password_missing_uppercase" => self.password_needs_uppercase,
            "password_missing_lowercase" => self.password_needs_lowercase,
            "password_missing_symbol" => self.password_needs_symbol,
            "same_as_current_password" => self.same_as_current,
            "wrong_current_password" => self.wrong_current_password,
            _ => self.unexpected.title,
        }
    }

    pub fn organization_role(&self, role: OrganizationRole) -> &'static str {
        match role {
            OrganizationRole::Owner => self.role_owner,
            OrganizationRole::Admin => self.role_org_admin,
            OrganizationRole::Member => self.role_org_member,
        }
    }

    pub fn session_status(&self, status: SessionStatus) -> &'static str {
        match status {
            SessionStatus::Active => self.session_active,
            SessionStatus::Revoked => self.session_closed,
            SessionStatus::Expired => self.session_expired,
        }
    }
}

impl BoardTexts {
    pub fn group(&self, group: ceiba_ui::gateway::StatusGroup) -> &'static str {
        match group {
            ceiba_ui::gateway::StatusGroup::ToDo => self.to_do,
            ceiba_ui::gateway::StatusGroup::InProgress => self.in_progress,
            ceiba_ui::gateway::StatusGroup::Done => self.done,
        }
    }
}

/// The class of the mark of each group (D39): empty, half, full.
pub fn group_mark(group: ceiba_ui::gateway::StatusGroup) -> &'static str {
    match group {
        ceiba_ui::gateway::StatusGroup::ToDo => "grp",
        ceiba_ui::gateway::StatusGroup::InProgress => "grp doing",
        ceiba_ui::gateway::StatusGroup::Done => "grp done",
    }
}

/// The class of the dot of each role (DESIGN.md, «La Regla del Indicador»).
pub fn role_dot(role: ProjectRole) -> &'static str {
    match role {
        ProjectRole::Admin => "dot admin",
        ProjectRole::Member => "dot member",
        ProjectRole::ReadOnly => "dot ro",
    }
}

/// Approved by the product owner (D32, D34).
static SPANISH: Texts = Texts {
    language: "Idioma",

    ceiba_alt: "Ilustración de una ceiba hecha de puntos",
    headline: "Menos menús. Más trabajo hecho.",
    tagline: "El gestor de proyectos de tu equipo, en tu propio servidor.",
    first_time: "¿Primera vez aquí?",
    register: "Registrarme con el código del equipo",
    sign_in_title: "Iniciar sesión",
    sign_in_to: ("Entra en ", " con tu nombre de usuario."),
    username: "Nombre de usuario",
    username_placeholder: "por ejemplo, lucia.m",
    password: "Contraseña",
    password_placeholder: "Tu contraseña",
    show_password: "Mostrar contraseña",
    hide_password: "Ocultar contraseña",
    username_missing: "Escribe tu nombre de usuario.",
    password_missing: "Escribe tu contraseña.",
    session_lasts: "La sesión dura 30 días en este dispositivo.",
    enter: "Entrar",
    entering: "Entrando…",
    forgot_password: "¿Olvidaste tu contraseña? Pide a un admin un código de un solo uso. ",
    use_code: "Usar un código",
    login_generic: Notice {
        title: "No pudimos iniciar tu sesión.",
        detail: "Revisa tu nombre de usuario y tu contraseña. Si lo intentaste varias veces, espera unos minutos antes de volver a probar.",
    },
    server_busy: Notice {
        title: "El servidor está ocupado.",
        detail: "No es por lo que escribiste: vuelve a intentarlo en unos segundos.",
    },
    session_ended: Notice {
        title: "Tu sesión terminó.",
        detail: "Vuelve a entrar para seguir.",
    },
    unexpected: Notice {
        title: "No pudimos hablar con el servidor.",
        detail: "Vuelve a intentarlo en unos segundos.",
    },
    bell: BellTexts {
        title: "Avisos",
        unread: "sin leer",
        all_read: "Marcar todos como leídos",
        empty: "Aquí verás cuando te asignen o te mencionen, y lo que pase en las tareas que sigues.",
        assigned: "te asignó una tarea",
        mentioned: "te mencionó",
        commented: "comentó",
        status_changed: ("la pasó a «", "»"),
    },
    plugins: PluginTexts {
        title: "Plugins",
        lead: "Ceiba funciona completa sin ninguno. Añade solo lo que vayas a usar.",
        back: "← Atrás",
        use_title: "¿Cómo vas a usar Ceiba?",
        use_sub: "Dos preguntas y listo. Podrás cambiarlo cuando quieras.",
        use_now: "¿Cómo usas Ceiba?",
        personal: Notice {
            title: "Solo para mí",
            detail: "Tus proyectos y tareas, sin nada de más.",
        },
        team: Notice {
            title: "En equipo",
            detail: "Varias personas en un servidor tuyo.",
        },
        choose_title: "¿Qué quieres añadir?",
        choose_sub: "Los proyectos, el tablero y los sprints ya vienen incluidos. Marca solo lo que te haga falta.",
        choose: "Qué quieres añadir",
        coming: "En camino",
        coming_note: "Los que dicen «En camino» todavía no están hechos. Si los marcas, se activarán solos cuando lleguen.",
        go_on: "Continuar",
        go_on_without: "Continuar sin plugins",
        save: "Guardar",
        saving: "Guardando…",
        saved: Notice {
            title: "Guardado.",
            detail: "Los que ya están hechos funcionan desde ahora; los que dicen «En camino», en cuanto lleguen.",
        },
        changed_meanwhile: Notice {
            title: "Alguien cambió los plugins mientras tanto.",
            detail: "Volvimos a cargarlos; revisa tu elección y guárdala otra vez.",
        },
        load_failed: Notice {
            title: "No pudimos leer la lista de plugins.",
            detail: "Inténtalo otra vez; también puedes elegirlos más tarde.",
        },
        answers_not_saved: Notice {
            title: "No pudimos guardar los plugins que elegiste.",
            detail: "Todo lo demás está listo. Elígelos otra vez en la pestaña «Plugins».",
        },
        server_title: "Un equipo necesita un servidor",
        server_sub: "Esta aplicación guarda todo en tu computadora y es para una sola persona. Para trabajar con más gente, instala Ceiba en un servidor tuyo: cada quien entrará desde su navegador.",
        server_guide: "La guía de despliegue está en:",
        stay_personal: "Seguir solo para mí",
        notifications: Notice {
            title: "Avisos",
            detail: "Una campana que te dice cuando te asignan, te mencionan o cambia algo que sigues.",
        },
        email: Notice {
            title: "Correo",
            detail: "Los mismos avisos, también por correo. Necesita los avisos.",
        },
        github: Notice {
            title: "GitHub",
            detail: "Las ramas, commits y pull requests de cada tarea, a la vista en ella.",
        },
        mcp: Notice {
            title: "Conectar con IA",
            detail: "Tu asistente, como Claude Code, lee y mueve tus tareas con tus mismos permisos.",
        },
        ai: Notice {
            title: "Asistente de IA",
            detail: "Resume tareas y sprints, y responde preguntas sobre tus proyectos.",
        },
    },
    assistant: AssistantTexts {
        title: "Conectar con IA",
        help: "Crea un token para que un asistente, como Claude Code, trabaje con tus tareas. Puede ver y hacer lo mismo que tú, nunca más, y no puede borrar nada.",
        token: "Token",
        name: "Nombre",
        name_help: "Para reconocerlo después; por ejemplo, «Claude Code en la portátil».",
        name_missing: "Ponle un nombre.",
        name_invalid: "Usa un nombre de hasta 60 caracteres, en una sola línea.",
        access: "Qué podrá hacer",
        can: "Puede",
        read: Notice {
            title: "Solo ver",
            detail: "Leer los proyectos y las tareas que tú ves.",
        },
        write: Notice {
            title: "Ver y cambiar",
            detail: "También crear, editar, mover y comentar tareas, en tu nombre.",
        },
        reads: "Solo ver",
        writes: "Ver y cambiar",
        create: "Crear token",
        creating: "Creando…",
        created: Notice {
            title: "Token creado.",
            detail: "Cópialo ahora: no se volverá a mostrar. Quien lo tenga entra como tú; no lo compartas.",
        },
        command_help: "En Claude Code, ejecuta esto en la terminal:",
        copy_command: "Copiar comando",
        others: "En otro asistente, añade un servidor MCP por HTTP con estos datos:",
        address: "Dirección",
        token_text: "Token (cabecera «Authorization: Bearer»)",
        active: "Activo",
        expired: "Vencido",
        password_changed: "Cambió tu contraseña",
        revoked: "Revocado",
        revoke: "Revocar",
        revoked_title: "Token revocado.",
        revoked_detail: ("«", "» ya no puede entrar."),
        load_failed: Notice {
            title: "No pudimos cargar tus tokens.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
        },
    },
    failures: FailureTexts {
        invalid: Notice {
            title: "Hay un dato que no es válido.",
            detail: "Revisa lo que escribiste y vuelve a intentarlo.",
        },
        not_allowed: Notice {
            title: "No tienes permiso para hacer esto.",
            detail: "Si lo necesitas, pídeselo a un admin.",
        },
        not_found: Notice {
            title: "Eso ya no existe.",
            detail: "Puede que alguien lo haya eliminado mientras tanto.",
        },
        changed_meanwhile: Notice {
            title: "Alguien lo cambió antes que tú.",
            detail: "Comprueba cómo quedó e inténtalo otra vez.",
        },
        busy: Notice {
            title: "El servidor está ocupado.",
            detail: "No es por lo que hiciste: vuelve a intentarlo en unos segundos.",
        },
        system: Notice {
            title: "Algo falló en el sistema.",
            detail: "No es por lo que hiciste. Vuelve a intentarlo; si se repite, comparte el código con quien administra el servidor.",
        },
        system_unknown: Notice {
            title: "No pudimos leer la respuesta del servidor.",
            detail: "Puede que se haya hecho: compruébalo antes de volver a intentarlo. Si se repite, comparte el código con quien administra el servidor.",
        },
        unreachable: Notice {
            title: "No pudimos llegar al servidor.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
        },
        code: "Código",
    },

    expelled: ("Ya no perteneces a ", "."),
    expelled_detail: "Si crees que es un error, habla con un admin de la organización.",

    sections: "Secciones",
    projects: "Proyectos",

    projects_of: ("Los proyectos de ", " en los que participas."),
    join_with_code: "Unirme con un código",
    create_project: "Crear proyecto",
    loading_projects: "Cargando tus proyectos…",
    projects_failed: Notice {
        title: "No pudimos cargar tus proyectos.",
        detail: "Revisa tu conexión y vuelve a intentarlo.",
    },
    retry: "Reintentar",
    no_projects: Notice {
        title: "Todavía no estás en ningún proyecto.",
        detail: "Crea uno o únete a uno con el código que te dio su admin.",
    },
    no_projects_local: Notice {
        title: "Todavía no tienes proyectos.",
        detail: "Crea el primero para empezar.",
    },
    my_role: "Mi papel",
    all: "Todos",
    role_admin: "Admin del proyecto",
    role_member: "Miembro",
    role_read_only: "Solo lectura",
    legend_admin: "Puedes gestionar miembros",
    legend_member: "Puedes trabajar en él",
    legend_read_only: "Solo puedes mirar",
    projects_in: "Tus proyectos en ",
    key: "Clave",
    name: "Nombre",
    your_role: "Tu papel",
    actions: "Acciones",
    open: "Abrir",
    open_named: "Abrir ",
    last_opened: "Último abierto: ",
    back_to_it: "Volver a él",

    close: "Cerrar",
    cancel: "Cancelar",

    join_title: "Unirme a un proyecto",
    join_help: "Escribe el código del proyecto. Te lo da un admin del proyecto.",
    project_code: "Código del proyecto",
    code_missing: "Escribe el código del proyecto.",
    code_help: "Da igual en mayúsculas o minúsculas, con guiones o sin ellos.",
    join: "Unirme",
    joining: "Uniendo…",
    wrong_code: Notice {
        title: "El código no es correcto.",
        detail: "Revísalo o pide el código actual a un admin del proyecto: puede haberlo cambiado.",
    },
    already_member: Notice {
        title: "Ya eres miembro de este proyecto.",
        detail: "Lo encontrarás en tu lista.",
    },
    removed: Notice {
        title: "Un admin te quitó de este proyecto.",
        detail: "El código no te deja volver; pide a un admin que te añada otra vez.",
    },

    created_in: ("Se crea en ", " y quedas como su ", "admin del proyecto."),
    template: "Plantilla",
    scrum: "Sprints, backlog y tablero.",
    key_help: (
        "De 2 a 10 letras o cifras, empezando por una letra. No puede repetirse en ",
        ".",
    ),
    name_missing: "Escribe el nombre del proyecto.",
    name_too_long: ("El nombre no puede pasar de ", " caracteres."),
    key_missing: "Escribe la clave del proyecto.",
    key_too_short: "La clave necesita al menos 2 caracteres.",
    key_too_long: "La clave no puede pasar de 10 caracteres.",
    key_invalid_character: "La clave solo admite letras sin tilde y cifras.",
    key_starts_with_digit: "La clave tiene que empezar por una letra.",
    key_taken: ("Ya hay un proyecto con la clave ", " en ", "."),
    creating: "Creando…",

    back_to_projects: "← Mis proyectos",
    opening_project: "Abriendo el proyecto…",
    project_not_found: Notice {
        title: "No encontramos este proyecto.",
        detail: "Puede que no exista o que ya no seas miembro.",
    },
    setup_title: "Poner en marcha Ceiba",
    workspace_title: "Empieza a trabajar en esta computadora",
    workspace_sub: "Tus proyectos se guardan solo en esta computadora. No hace falta cuenta ni contraseña.",
    setup_sub: (
        "Este servidor, ",
        ", todavía no tiene organización. Ponle nombre a la tuya y crea tu cuenta.",
    ),
    organization_name: "Nombre de la organización",
    organization_placeholder: "por ejemplo, Taller Norte",
    email: "Correo",
    email_placeholder: "lucia@tallernorte.mx",
    choose_password: "Elige una contraseña",
    owner_note: "Quedarás como owner de la organización. Después, tu equipo se registra con el código del equipo.",
    create_organization: "Crear la organización",
    start: "Empezar",
    starting: "Empezando…",
    already_founded: Notice {
        title: "Este servidor ya tiene organización.",
        detail: "Entra con tu cuenta o regístrate con el código del equipo.",
    },
    have_account: "¿Ya tienes cuenta?",
    register_title: "Registrarme",
    register_sub: (
        "Entra en la organización de tu equipo en ",
        " con el código que te dio el owner o un admin.",
    ),
    team_code: "Código del equipo",
    create_account: "Crear mi cuenta",
    creating_account: "Creando tu cuenta…",
    wrong_team_code: Notice {
        title: "El código del equipo no es correcto.",
        detail: "Revísalo o pide el código actual al owner o a un admin: pueden haberlo cambiado.",
    },
    back_to_sign_in: "← Volver a iniciar sesión",
    reset_title: "Elegir una contraseña nueva",
    reset_sub: "Usa el código de un solo uso que te dio un admin de tu organización. Nadie más conocerá tu contraseña.",
    reset_code: "Código de un solo uso",
    reset_code_placeholder: "Pega aquí el código",
    reset_code_help: "Son 64 letras y cifras. Pégalo tal como te lo dieron: los espacios dan igual.",
    new_password: "Contraseña nueva",
    save_password: "Guardar la contraseña",
    saving: "Guardando…",
    invalid_reset_code: Notice {
        title: "El código no vale.",
        detail: "Puede que esté mal copiado, que ya se usara o que pasaran más de 24 horas. Pide uno nuevo a un admin.",
    },
    reset_done: Notice {
        title: "Contraseña cambiada",
        detail: "Ya puedes entrar con tu contraseña nueva. Cerramos las sesiones que tenías abiertas en otros dispositivos.",
    },
    organization_missing: "Escribe el nombre de la organización.",
    entry_username_missing: "Escribe un nombre de usuario.",
    email_missing: "Escribe tu correo.",
    entry_password_missing: "Escribe una contraseña.",
    team_code_missing: "Escribe el código del equipo.",
    reset_code_missing: "Pega el código de un solo uso.",
    username_help: "De 3 a 32: minúsculas, cifras y . _ -",
    password_help: "Al menos 8 caracteres, con una mayúscula, una minúscula y un símbolo.",
    organization_name_too_long: "El nombre no puede pasar de 80 caracteres.",
    username_length: "El nombre de usuario debe tener de 3 a 32 caracteres.",
    username_shape: "Empieza por una letra, termina en letra o cifra y usa solo minúsculas, cifras y . _ - sin repetir los separadores.",
    username_taken: "Ya hay una cuenta con ese nombre de usuario en este servidor.",
    email_invalid: "Ese correo no parece válido.",
    email_taken: "Ya hay una cuenta con ese correo en este servidor.",
    password_too_short: "La contraseña necesita al menos 8 caracteres.",
    password_needs_uppercase: "La contraseña necesita al menos una mayúscula.",
    password_needs_lowercase: "La contraseña necesita al menos una minúscula.",
    password_needs_symbol: "La contraseña necesita al menos un símbolo.",
    same_as_current: "La contraseña nueva tiene que ser distinta de la actual.",
    wrong_current_password: "La contraseña actual no es correcta.",

    my_account: "Mi cuenta",
    sign_out_failed: Notice {
        title: "No pudimos cerrar tu sesión.",
        detail: "Sigue abierta en este navegador. Revisa tu conexión y vuelve a intentarlo.",
    },
    code_failed: "No pudimos cargar el código.",
    sign_out: "Cerrar sesión",
    person_menu: "Menú de la persona",
    of: " de ",
    sessions: "Sesiones",
    sessions_help: "Dónde tienes la sesión abierta. Cierra la de un dispositivo que ya no uses o que no reconozcas.",
    device: "Dispositivo",
    started: "Empezó",
    expires: "Vence",
    status: "Estado",
    this_session: "Esta sesión",
    unnamed_device: "Dispositivo sin nombre",
    session_active: "Activa",
    session_closed: "Cerrada",
    session_expired: "Vencida",
    close_session: "Cerrar",
    session_closed_title: "Sesión cerrada.",
    session_closed_detail: ("", " ya no puede entrar sin tu contraseña."),
    sessions_failed: Notice {
        title: "No pudimos cargar tus sesiones.",
        detail: "Revisa tu conexión y vuelve a intentarlo.",
    },
    password_section: "Contraseña",
    password_section_help: "Al cambiarla se cierran tus sesiones en los demás dispositivos; esta sigue abierta.",
    current_password: "Contraseña actual",
    change_password: "Cambiar la contraseña",
    changing: "Cambiando…",
    current_missing: "Escribe tu contraseña actual.",
    new_missing: "Escribe la contraseña nueva.",
    password_changed: Notice {
        title: "Contraseña cambiada.",
        detail: "Cerramos tus sesiones en los demás dispositivos.",
    },
    password_too_many_attempts: Notice {
        title: "Demasiados intentos seguidos.",
        detail: "Espera unos minutos antes de volver a intentarlo. Tu contraseña no cambió.",
    },

    organization: "Organización",
    organization_lead: "Las personas de la organización y su papel en ella.",
    only_your_email: " Solo ves tu propio correo.",
    you: "Tú",
    role_owner: "Owner",
    role_org_admin: "Admin",
    role_org_member: "Miembro",
    state_active: "Activo",
    state_expelled: "Expulsado",
    filter_active: "Activos",
    filter_expelled: "Expulsados",
    team_code_help: (
        "Con él, cualquiera puede registrarse en ",
        " como miembro. Compártelo solo con tu equipo.",
    ),
    copy: "Copiar",
    copied: "Copiado",
    regenerate: "Regenerar",
    actions_of: "Acciones de ",
    one_time_code: "Código de un solo uso",
    expel_from: "Expulsar de ",
    readmit: "Readmitir",
    members_failed: Notice {
        title: "No pudimos cargar los miembros.",
        detail: "Revisa tu conexión y vuelve a intentarlo.",
    },
    expel_title: "Expulsar a ",
    expel_help: (
        "Deja de poder entrar en ",
        " y sale de todos sus proyectos.",
    ),
    expel_lead: "Su historial se conserva y puedes readmitirlo cuando quieras desde «Expulsados».",
    expel: "Expulsar",
    readmitted: ("", " vuelve a ser miembro de ", "."),
    readmitted_detail: "Entra con su cuenta de siempre. Los admins de cada proyecto deciden si vuelve a sus proyectos.",
    reset_code_title: "Código de un solo uso para ",
    reset_code_dialog_help: (
        "Con él, ",
        " elige una contraseña nueva sin que tú la conozcas.",
    ),
    reset_code_lead: "El código vale una sola vez durante 24 horas. Solo lo verás ahora: dáselo en persona o por un canal de confianza.",
    generate_code: "Generar código",
    reset_code_shown_help: "Cópialo ahora: cuando cierres esta ventana no podrás volver a verlo.",
    reset_code_expires: ("Vence el ", " a las ", ". "),
    reset_code_where: " lo usa en «¿Olvidaste tu contraseña? Usar un código».",
    copy_code: "Copiar código",
    done: "Listo",
    other_organization: ("No se puede generar un código para ", "."),
    other_organization_detail: "También pertenece a otra organización, así que debe cambiar su contraseña desde «Mi cuenta».",
    regenerate_team_title: "Regenerar el código del equipo",
    code_stops: "El código actual deja de valer al momento.",
    regenerate_team_lead: (
        "Quien ya está en ",
        " no sale. Las personas que aún no se hayan registrado necesitarán el código nuevo.",
    ),
    changed_meanwhile: Notice {
        title: "Alguien lo cambió mientras tanto.",
        detail: "Volvimos a cargar la lista; inténtalo otra vez.",
    },
    not_allowed: Notice {
        title: "Tu papel ya no te deja hacer esto.",
        detail: "Puede que te lo hayan cambiado; volvimos a cargar la página.",
    },

    members: "Miembros",
    members_count: ("", " personas en el proyecto."),
    add_member: "Añadir miembro",
    role_in_project: "Papel en el proyecto",
    role_of: ("Papel de ", " en el proyecto"),
    remove: "Quitar",
    leave: "Salir",
    project_code_help: (
        "Quien sea de ",
        " y lo tenga entra como miembro. A quien quitaste no le deja volver.",
    ),
    roles: "Papeles",
    legend_admin_short: "Admin: gestiona miembros",
    legend_member_short: "Miembro: trabaja en él",
    legend_read_only_short: "Solo lectura: solo mira",
    add_title: "Añadir a ",
    add_help: ("Elige a alguien de ", " y su papel en el proyecto."),
    person: "Persona",
    role: "Papel",
    admin_description: "Gestiona miembros y el código del proyecto.",
    member_description: "Trabaja en el proyecto.",
    read_only_description: "Puede mirarlo, sin cambiar nada.",
    add: "Añadir",
    everyone_here: "Ya están todos.",
    everyone_here_detail: (
        "Todas las personas activas de ",
        " están en este proyecto. Quien se registre con el código del equipo podrá añadirse aquí.",
    ),
    remove_title: ("Quitar a ", " de "),
    remove_help: "Deja de ver y de trabajar en el proyecto.",
    remove_lead: (
        "El código del proyecto no le deja volver: solo un admin del proyecto puede añadirlo otra vez. Sigue en ",
        ".",
    ),
    member_removed: ("Quitaste a ", " del proyecto."),
    removed_detail: "El código del proyecto no le deja volver; solo un admin puede añadirlo otra vez.",
    last_admin: Notice {
        title: "El proyecto necesita al menos un admin.",
        detail: "Antes de dejar de ser admin o de salir, da el papel de admin a otra persona.",
    },
    regenerate_project_title: "Regenerar el código del proyecto",
    regenerate_project_lead: "Nadie sale del proyecto. Quien aún no haya entrado necesitará el código nuevo.",
    project_members_failed: Notice {
        title: "No pudimos cargar los miembros.",
        detail: "Revisa tu conexión y vuelve a intentarlo.",
    },

    edit_project: "Editar proyecto",
    edit_project_help: "Si cambias la clave, las tareas toman la nueva. Los enlaces con la anterior siguen abriendo el proyecto.",
    project_description: "Descripción (opcional)",
    project_description_too_long: "La descripción tiene como máximo 2000 caracteres.",
    project_description_invalid_character: "La descripción tiene un carácter que no se puede guardar.",
    save_project: "Guardar",
    project_changed_meanwhile: Notice {
        title: "Alguien cambió el proyecto mientras tanto.",
        detail: "Estos son sus datos de ahora. Haz tu cambio otra vez y guarda.",
    },
    delete_project: "Eliminar proyecto",
    delete_project_title: ("Eliminar ", ""),
    delete_project_help: "No se puede deshacer.",
    delete_project_lead: "Nadie podrá volver a abrir el proyecto, sus tareas ni sus sprints.",
    delete_project_type: ("Escribe ", " para confirmarlo"),
    delete_project_mismatch: "Esa no es la clave del proyecto.",
    board: BoardTexts {
        tab_board: "Tablero",
        tab_members: "Miembros",
        tabs_label: "Partes del proyecto",
        groups_label: "Grupos",
        to_do: "Por hacer",
        in_progress: "En curso",
        done: "Hecho",
        mode: (
            "Tablero por ",
            "sprints",
            " · cada columna es un estado del flujo",
        ),
        columns_label: "Estados del flujo, en orden",
        default_done: "Hecho por defecto",
        no_issues: "Sin tareas",
        move_column: ("Mover ", ""),
        options_of: ("Opciones de ", ""),
        group_of: ("Grupo ", ""),
        rename: "Renombrar",
        group: "Grupo",
        move_left: "Mover a la izquierda",
        move_right: "Mover a la derecha",
        make_default: "Marcar como hecho por defecto",
        remove: "Quitar",
        why_not_remove: "Es el estado hecho por defecto: antes marca otro.",
        retiring: "Retirándose",
        finish_removal: "Terminar de quitar",
        new_name_of: ("Nuevo nombre de ", ""),
        save: "Guardar",
        add_status: "Añadir estado",
        new_status: "Nuevo estado",
        add: "Añadir",
        remove_title: ("Quitar la columna «", "»"),
        remove_help: "El estado deja de estar en el flujo.",
        remove_lead: (
            "Si la columna ",
            "todavía tiene tareas",
            ", antes hay que moverlas a otra.",
        ),
        name_missing: "Escribe un nombre.",
        name_taken: "Ya hay un estado con ese nombre.",
        name_too_long: "El nombre es demasiado largo: como mucho 40 caracteres.",
        group_left_empty: (
            "El grupo «",
            "» necesita al menos un estado.",
            "Añade antes otra columna a ese grupo o pasa otra a él.",
        ),
        new_default_done: (
            "«",
            "» es ahora el estado hecho por defecto.",
            "Ahí llegan las tareas cuando algo las da por terminadas, como una regla o un commit con #done.",
        ),
        preparing: Notice {
            title: "Estamos preparando el tablero de este proyecto.",
            detail: "Sus columnas salen de la plantilla Scrum. Tarda solo un momento; lo volvemos a pedir por ti.",
        },
        try_again: "Volver a intentar",
        changed_meanwhile: Notice {
            title: "Alguien cambió el tablero mientras tanto.",
            detail: "Volvimos a cargarlo; inténtalo otra vez.",
        },
        has_issues: Notice {
            title: "La columna todavía tiene tareas.",
            detail: "Sigue en el tablero; muévelas antes a otra columna.",
        },
        retiring_notice: Notice {
            title: "Este estado se está quitando.",
            detail: "Volvimos a cargar el tablero; en un momento deja de estar.",
        },
        unknown_column: Notice {
            title: "Hay tareas en una columna que todavía no vemos.",
            detail: "Alguien cambió el tablero; vuelve a intentarlo para verla.",
        },
        new_issue: "Nueva tarea",
        new_issue_help: "Nace en el primer estado por hacer del flujo.",
        issue_type: "Tipo",
        issue_types: ["Épica", "Historia", "Tarea", "Error", "Subtarea"],
        title: "Título",
        description: "Descripción (opcional, admite Markdown)",
        parent: "Padre",
        no_epic: "Sin épica",
        choose_parent: "Elige la tarea padre",
        create: "Crear",
        creating: "Creando…",
        title_missing: "Escribe un título.",
        title_too_long: "El título es demasiado largo: como mucho 255 caracteres.",
        parent_missing: "Elige la tarea padre.",
        parent_no_longer_fits: "Esa tarea padre ya no vale; elige otra.",
        issue_created: ("Se creó la tarea ", "."),
        issues_failed: Notice {
            title: "No pudimos cargar las tareas.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
        },
        form_changed_meanwhile: Notice {
            title: "Alguien cambió el tablero mientras tanto.",
            detail: "Volvimos a cargarlo; inténtalo otra vez.",
        },
        form_preparing: Notice {
            title: "Estamos preparando el tablero.",
            detail: "Vuelve a intentarlo en un momento.",
        },
        parent_of: ("Subtarea de ", ""),
        in_epic: ("En la épica ", ""),
        issue_count: ("", " tareas"),
        edit: "Editar",
        assignee: "Asignado",
        unassigned: "Sin asignar",
        priority: "Prioridad",
        no_priority: "Sin prioridad",
        priorities: ["Más baja", "Baja", "Media", "Alta", "Más alta"],
        points: "Puntos",
        labels: "Etiquetas",
        labels_help: "Separadas por comas.",
        epic: "Épica",
        start_date: "Inicio",
        due_date: "Vencimiento",
        save_changes: "Guardar",
        points_invalid: "Escribe un número entero.",
        label_empty: "Una etiqueta no puede estar vacía.",
        label_too_long: "Cada etiqueta puede tener 32 caracteres como mucho.",
        too_many_labels: "Como mucho 10 etiquetas.",
        label_repeated: "Esa etiqueta está repetida; no distingue mayúsculas.",
        label_invalid_character: "Una etiqueta no puede llevar comas.",
        start_after_due: "El inicio no puede ser posterior al vencimiento.",
        invalid_date: "Escribe la fecha como AAAA-MM-DD.",
        assignee_not_allowed: "Esa persona solo puede leer el proyecto.",
        epic_with_points: "Una épica no lleva puntos.",
        edit_changed_meanwhile: Notice {
            title: "Alguien cambió la tarea mientras tanto.",
            detail: "Volvimos a cargarla; revisa lo que escribiste e inténtalo otra vez.",
        },
        edit_unreachable: Notice {
            title: "No sabemos si se guardó.",
            detail: "Revisa la tarea antes de volver a guardar: el servidor pudo haberla guardado.",
        },
        delete: "Eliminar",
        deleting: "Eliminando…",
        delete_confirm: Notice {
            title: "¿Eliminar esta tarea?",
            detail: "Dejará de verse en el tablero y su clave no volverá a usarse.",
        },
        delete_confirm_button: "Sí, eliminar",
        delete_has_children: Notice {
            title: "Esta tarea tiene hijas.",
            detail: "Elimina o cambia de padre sus historias o subtareas antes de eliminarla.",
        },
        delete_unreachable: Notice {
            title: "No sabemos si se eliminó.",
            detail: "Volvimos a cargar las tareas; revisa el tablero antes de intentarlo otra vez.",
        },
        status: "Estado",
        moving: "Moviendo…",
        move_changed_meanwhile: Notice {
            title: "Alguien movió la tarea mientras tanto.",
            detail: "Volvimos a cargarla; el selector muestra dónde está ahora.",
        },
        move_status_gone: Notice {
            title: "Ese estado ya no está disponible.",
            detail: "Se está quitando del flujo; volvimos a cargar el tablero.",
        },
        move_unreachable: Notice {
            title: "No sabemos si se movió.",
            detail: "Volvimos a cargar las tareas; revisa dónde está antes de moverla otra vez.",
        },
        move_rank_exhausted: Notice {
            title: "No queda sitio entre esas dos tarjetas.",
            detail: "Volvimos a cargar las tareas; muévela a otro lugar.",
        },
        move_up: "Subir",
        move_down: "Bajar",
        move_up_label: "Subir una posición en su columna",
        move_down_label: "Bajar una posición en su columna",
        order_label: "Orden en su columna",
        card_role: "tarjeta arrastrable",
        card_help: "Para mover una tarjeta con el teclado, ábrela: el panel tiene el selector de estado, «Subir» y «Bajar».",
        card_changed_meanwhile: Notice {
            title: "Alguien movió esta tarjeta mientras tanto.",
            detail: "El tablero muestra dónde está ahora.",
        },
        card_status_gone: Notice {
            title: "Esa columna ya no está disponible.",
            detail: "Se está quitando del flujo; la tarjeta volvió a su sitio y el tablero se ha vuelto a leer.",
        },
        card_rank_exhausted: Notice {
            title: "No queda sitio entre esas dos tarjetas.",
            detail: "Suéltala en otro lugar.",
        },
        card_unreachable: Notice {
            title: "No sabemos si la tarjeta se movió: no hubo respuesta.",
            detail: "El tablero se ha vuelto a leer; revisa dónde está antes de moverla otra vez.",
        },
        card_outcome_unknown: Notice {
            title: "No sabemos si la tarjeta se movió: no pudimos leer la respuesta.",
            detail: "El tablero se ha vuelto a leer; revisa dónde está antes de moverla otra vez.",
        },
        card_not_allowed: Notice {
            title: "Tu papel ya no te deja mover tarjetas.",
            detail: "La tarjeta volvió a su sitio. Puede que te lo hayan cambiado; volvimos a cargar el proyecto.",
        },
        card_issue_gone: Notice {
            title: "Esa tarea ya no existe.",
            detail: "Alguien la eliminó mientras tanto; el tablero se ha vuelto a leer.",
        },
        failed: Notice {
            title: "No pudimos cargar el tablero.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
        },
        loading: "Cargando el tablero…",
        adding: "Añadiendo…",
        saving: "Guardando…",
        comments: "Comentarios",
        comments_loading: "Cargando comentarios…",
        no_comments: "Todavía no hay comentarios.",
        comment_label: "Comentario (admite Markdown)",
        comment_placeholder: "Escribe un comentario",
        comment: "Comentar",
        commenting: "Comentando…",
        comment_empty: "El comentario está vacío.",
        comment_too_long: "El comentario no puede pasar de 10 000 caracteres.",
        unknown_account: "Cuenta desconocida",
        comments_failed: Notice {
            title: "No pudimos cargar los comentarios.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
        },
        too_fast: Notice {
            title: "Vas muy rápido.",
            detail: "Espera unos segundos y vuelve a intentarlo.",
        },
        comment_unreachable: Notice {
            title: "No sabemos si se guardó el comentario.",
            detail: "Revisa la lista antes de volver a escribirlo: el servidor pudo haberlo guardado.",
        },
        watching_count: "observando",
        watchers_label: "Observan:",
        watchers_loading: "Cargando observadores…",
        watchers_failed: Notice {
            title: "No pudimos cargar quién observa la tarea.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
        },
        watch: "Observar",
        unwatch: "Dejar de observar",
        watch_saving: "Guardando…",
        watch_unreachable: Notice {
            title: "No sabemos si se guardó.",
            detail: "Volvimos a leer quién observa la tarea.",
        },
        issue_tabs_label: "Comentarios e historial",
        history: "Historial",
        history_loading: "Cargando historial…",
        history_more: "Cargar más",
        no_history: "Todavía no hay cambios.",
        history_failed: Notice {
            title: "No pudimos cargar el historial.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
        },
        history_created: "creó la tarea",
        history_changed: "cambió",
        history_description: "la descripción",
        history_transitioned: "movió la tarea de",
        history_transition_to: "a",
        history_commented: "comentó",
        history_empty: "(vacío)",
        history_unknown_parent: "una tarea que ya no se ve",
        sprint: "Sprint",
        backlog: "Backlog",
        closed_sprint: "Sprint cerrado",
        scope_label: "Qué tareas muestra el tablero",
        scope_active: "Sprint activo",
        scope_all: "Todas",
        sprint_unavailable: "Ese sprint ya no admite tareas. Volvimos a cargar los sprints.",
        sprint_not_allowed: "Una épica o una subtarea no tienen sprint propio.",
    },
    sprints: SprintsTexts {
        tab: "Sprints",
        create: "Crear sprint",
        start_action: "Iniciar",
        start_title: "Iniciar sprint",
        start_sprint: "Iniciar sprint",
        new_title: "Nuevo sprint",
        edit_title: "Editar sprint",
        goal: "Objetivo",
        start: "Inicio",
        end: "Fin",
        no_dates: "Sin fechas",
        from: "Desde",
        until: "Hasta",
        planned: "Planificado",
        active: "Activo",
        name_too_long: "El nombre no puede pasar de 64 caracteres.",
        goal_too_long: "El objetivo no puede pasar de 1000 caracteres.",
        dates_reversed: "La fecha de inicio no puede ser posterior a la fecha de fin.",
        date_malformed: "Escribe una fecha válida en formato AAAA-MM-DD.",
        dates_required: Notice {
            title: "Ponle fecha de inicio y de fin antes de iniciarlo.",
            detail: "",
        },
        another_sprint_active: Notice {
            title: "Ya hay un sprint activo en este proyecto. Ciérralo antes de iniciar otro. Volvimos a cargar la lista.",
            detail: "",
        },
        already_active: Notice {
            title: "Este sprint ya está activo. Volvimos a cargar la lista.",
            detail: "",
        },
        start_closed: Notice {
            title: "Este sprint ya está cerrado. Volvimos a cargar la lista.",
            detail: "",
        },
        active_dates_required: "Un sprint activo necesita fecha de inicio y de fin.",
        changed_meanwhile: Notice {
            title: "Alguien cambió el sprint mientras tanto.",
            detail: "Volvimos a cargar la lista; inténtalo otra vez.",
        },
        unreachable: Notice {
            title: "No sabemos si se guardó.",
            detail: "",
        },
        closed: Notice {
            title: "Este sprint ya está cerrado.",
            detail: "Ya no se puede editar. Volvimos a cargar la lista.",
        },
        close_action: "Cerrar",
        close_title: "Cerrar sprint",
        close_sprint: "Cerrar sprint",
        close_help: "Las tareas terminadas se quedan en este sprint.",
        move_to: "Lo que no se terminó va a",
        backlog: "Backlog",
        not_active: Notice {
            title: "Este sprint ya no está activo. Volvimos a cargar la lista.",
            detail: "",
        },
        destination_not_planned: Notice {
            title: "El sprint elegido para lo pendiente ya no está planificado.",
            detail: "Volvimos a cargar la lista; elige otro.",
        },
    },
    backlog: BacklogTexts {
        tab: "Backlog",
        loading: "Cargando el backlog…",
        sections_label: "Sprints y backlog del proyecto",
        backlog: "Backlog",
        active: "Sprint activo",
        planned: "Planificado",
        count: ("", " tareas"),
        empty: "No hay tareas.",
        move_up: "Subir",
        move_down: "Bajar",
        move_up_of: ("Subir ", " una posición en su sección"),
        move_down_of: ("Bajar ", " una posición en su sección"),
        status_of: ("Estado: ", ""),
        row_role: "fila arrastrable",
        row_help: "Para ordenar una fila con el teclado, usa sus botones «Subir» y «Bajar».",
        sprints_failed: Notice {
            title: "No pudimos cargar los sprints.",
            detail: "Sin ellos no sabemos en qué sección va cada tarea.",
        },
        row_changed_meanwhile: Notice {
            title: "Esa tarea o su vecina cambiaron mientras tanto.",
            detail: "Puede que una de las dos haya cambiado de sprint; la fila volvió a su sitio y el backlog se ha vuelto a leer.",
        },
        row_rank_exhausted: Notice {
            title: "No queda sitio entre esas dos filas.",
            detail: "Suéltala en otro lugar.",
        },
        row_unreachable: Notice {
            title: "No sabemos si la fila se movió: no hubo respuesta.",
            detail: "El backlog se ha vuelto a leer; revisa dónde está antes de moverla otra vez.",
        },
        row_outcome_unknown: Notice {
            title: "No sabemos si la fila se movió: no pudimos leer la respuesta.",
            detail: "El backlog se ha vuelto a leer; revisa dónde está antes de moverla otra vez.",
        },
        row_not_allowed: Notice {
            title: "Tu papel ya no te deja ordenar el backlog.",
            detail: "La fila volvió a su sitio. Puede que te lo hayan cambiado; volvimos a cargar el proyecto.",
        },
        row_issue_gone: Notice {
            title: "Esa tarea ya no existe.",
            detail: "Alguien la eliminó mientras tanto; el backlog se ha vuelto a leer.",
        },
    },
};

/// Approved by the product owner with D35.
static ENGLISH: Texts = Texts {
    language: "Language",

    ceiba_alt: "A ceiba tree drawn as a grid of dots",
    headline: "Fewer menus. More work done.",
    tagline: "Your team's project manager, on your own server.",
    first_time: "New here?",
    register: "Sign up with the team code",
    sign_in_title: "Sign in",
    sign_in_to: ("Sign in to ", " with your username."),
    username: "Username",
    username_placeholder: "for example, lucia.m",
    password: "Password",
    password_placeholder: "Your password",
    show_password: "Show password",
    hide_password: "Hide password",
    username_missing: "Enter your username.",
    password_missing: "Enter your password.",
    session_lasts: "Your session lasts 30 days on this device.",
    enter: "Sign in",
    entering: "Signing in…",
    forgot_password: "Forgot your password? Ask an admin for a one-time code. ",
    use_code: "Use a code",
    login_generic: Notice {
        title: "We couldn't sign you in.",
        detail: "Check your username and password. If you tried several times, wait a few minutes before trying again.",
    },
    server_busy: Notice {
        title: "The server is busy.",
        detail: "It's not because of what you typed: try again in a few seconds.",
    },
    session_ended: Notice {
        title: "Your session ended.",
        detail: "Sign in again to continue.",
    },
    unexpected: Notice {
        title: "We couldn't reach the server.",
        detail: "Try again in a few seconds.",
    },
    bell: BellTexts {
        title: "Notifications",
        unread: "unread",
        all_read: "Mark all as read",
        empty: "You will see here when you are assigned or mentioned, and what happens in the issues you watch.",
        assigned: "assigned you an issue",
        mentioned: "mentioned you",
        commented: "commented",
        status_changed: ("moved it to “", "”"),
    },
    plugins: PluginTexts {
        title: "Plugins",
        lead: "Ceiba works in full without any of them. Add only what you will use.",
        back: "← Back",
        use_title: "How will you use Ceiba?",
        use_sub: "Two questions and you are set. You can change this whenever you want.",
        use_now: "How do you use Ceiba?",
        personal: Notice {
            title: "Just me",
            detail: "Your projects and issues, with nothing extra.",
        },
        team: Notice {
            title: "With a team",
            detail: "Several people on a server of yours.",
        },
        choose_title: "What do you want to add?",
        choose_sub: "Projects, the board and sprints are already included. Tick only what you need.",
        choose: "What you want to add",
        coming: "On its way",
        coming_note: "The ones marked “On its way” are not built yet. If you tick them, they will turn on by themselves when they arrive.",
        go_on: "Continue",
        go_on_without: "Continue without plugins",
        save: "Save",
        saving: "Saving…",
        saved: Notice {
            title: "Saved.",
            detail: "The ones already built work from now on; the ones “On its way”, as soon as they arrive.",
        },
        changed_meanwhile: Notice {
            title: "Someone changed the plugins meanwhile.",
            detail: "We loaded them again; check your choice and save it once more.",
        },
        load_failed: Notice {
            title: "We could not read the list of plugins.",
            detail: "Try again; you can also choose them later.",
        },
        answers_not_saved: Notice {
            title: "We could not save the plugins you chose.",
            detail: "Everything else is ready. Choose them again in the “Plugins” tab.",
        },
        server_title: "A team needs a server",
        server_sub: "This app keeps everything on this computer and is for one person. To work with more people, install Ceiba on a server of yours and everyone signs in from the browser.",
        server_guide: "The deployment guide is at:",
        stay_personal: "Continue just for me",
        notifications: Notice {
            title: "Notifications",
            detail: "A bell that tells you when you are assigned, mentioned, or something you watch changes.",
        },
        email: Notice {
            title: "Email",
            detail: "The same notifications, also by email. Needs notifications.",
        },
        github: Notice {
            title: "GitHub",
            detail: "The branches, commits and pull requests of each issue, shown on it.",
        },
        mcp: Notice {
            title: "Connect to AI",
            detail: "Your assistant, such as Claude Code, reads and moves your issues with your same permissions.",
        },
        ai: Notice {
            title: "AI assistant",
            detail: "Sums up issues and sprints, and answers questions about your projects.",
        },
    },
    assistant: AssistantTexts {
        title: "Connect to AI",
        help: "Create a token so an assistant, such as Claude Code, can work with your issues. It can see and do what you can, never more, and it can't delete anything.",
        token: "Token",
        name: "Name",
        name_help: "To recognize it later; for example, “Claude Code on my laptop”.",
        name_missing: "Give it a name.",
        name_invalid: "Use a name of up to 60 characters, on one line.",
        access: "What it can do",
        can: "Can",
        read: Notice {
            title: "View only",
            detail: "Read the projects and issues you can see.",
        },
        write: Notice {
            title: "View and change",
            detail: "Also create, edit, move and comment on issues, in your name.",
        },
        reads: "View only",
        writes: "View and change",
        create: "Create token",
        creating: "Creating…",
        created: Notice {
            title: "Token created.",
            detail: "Copy it now: it won't be shown again. Whoever has it gets in as you, so don't share it.",
        },
        command_help: "In Claude Code, run this in the terminal:",
        copy_command: "Copy command",
        others: "In another assistant, add an MCP server over HTTP with these details:",
        address: "Address",
        token_text: "Token (“Authorization: Bearer” header)",
        active: "Active",
        expired: "Expired",
        password_changed: "Your password changed",
        revoked: "Revoked",
        revoke: "Revoke",
        revoked_title: "Token revoked.",
        revoked_detail: ("“", "” can't get in anymore."),
        load_failed: Notice {
            title: "We couldn't load your tokens.",
            detail: "Check your connection and try again.",
        },
    },
    failures: FailureTexts {
        invalid: Notice {
            title: "Something you entered isn't valid.",
            detail: "Check what you entered and try again.",
        },
        not_allowed: Notice {
            title: "You don't have permission to do this.",
            detail: "If you need to, ask an admin.",
        },
        not_found: Notice {
            title: "That no longer exists.",
            detail: "Someone may have deleted it meanwhile.",
        },
        changed_meanwhile: Notice {
            title: "Someone changed it before you.",
            detail: "Check how it is now and try again.",
        },
        busy: Notice {
            title: "The server is busy.",
            detail: "It's not something you did: try again in a few seconds.",
        },
        system: Notice {
            title: "Something went wrong in the system.",
            detail: "It's not something you did. Try again; if it happens again, share the code with whoever runs the server.",
        },
        system_unknown: Notice {
            title: "We couldn't read the server's answer.",
            detail: "It may have been done: check before you try again. If it happens again, share the code with whoever runs the server.",
        },
        unreachable: Notice {
            title: "We couldn't reach the server.",
            detail: "Check your connection and try again.",
        },
        code: "Code",
    },

    expelled: ("You no longer belong to ", "."),
    expelled_detail: "If you think this is a mistake, talk to an admin of the organization.",

    sections: "Sections",
    projects: "Projects",

    projects_of: ("The projects of ", " you take part in."),
    join_with_code: "Join with a code",
    create_project: "Create project",
    loading_projects: "Loading your projects…",
    projects_failed: Notice {
        title: "We couldn't load your projects.",
        detail: "Check your connection and try again.",
    },
    retry: "Retry",
    no_projects: Notice {
        title: "You're not in any project yet.",
        detail: "Create one, or join one with the code its admin gave you.",
    },
    no_projects_local: Notice {
        title: "You don't have any projects yet.",
        detail: "Create the first one to begin.",
    },
    my_role: "My role",
    all: "All",
    role_admin: "Project admin",
    role_member: "Member",
    role_read_only: "Read only",
    legend_admin: "You can manage members",
    legend_member: "You can work in it",
    legend_read_only: "You can only look",
    projects_in: "Your projects in ",
    key: "Key",
    name: "Name",
    your_role: "Your role",
    actions: "Actions",
    open: "Open",
    open_named: "Open ",
    last_opened: "Last opened: ",
    back_to_it: "Go back to it",

    close: "Close",
    cancel: "Cancel",

    join_title: "Join a project",
    join_help: "Enter the project code. A project admin gives it to you.",
    project_code: "Project code",
    code_missing: "Enter the project code.",
    code_help: "Upper or lower case, with or without dashes: either works.",
    join: "Join",
    joining: "Joining…",
    wrong_code: Notice {
        title: "That code isn't right.",
        detail: "Check it, or ask a project admin for the current code: they may have changed it.",
    },
    already_member: Notice {
        title: "You're already a member of this project.",
        detail: "You'll find it in your list.",
    },
    removed: Notice {
        title: "An admin removed you from this project.",
        detail: "The code won't let you back in; ask an admin to add you again.",
    },

    created_in: ("It's created in ", ", with you as its ", "project admin."),
    template: "Template",
    scrum: "Sprints, backlog and board.",
    key_help: (
        "2 to 10 letters or digits, starting with a letter. It can't repeat in ",
        ".",
    ),
    name_missing: "Enter the project name.",
    name_too_long: ("The name can't be longer than ", " characters."),
    key_missing: "Enter the project key.",
    key_too_short: "The key needs at least 2 characters.",
    key_too_long: "The key can't be longer than 10 characters.",
    key_invalid_character: "The key only allows letters A to Z and digits.",
    key_starts_with_digit: "The key must start with a letter.",
    key_taken: ("There's already a project with the key ", " in ", "."),
    creating: "Creating…",

    back_to_projects: "← My projects",
    opening_project: "Opening the project…",
    project_not_found: Notice {
        title: "We couldn't find this project.",
        detail: "It may not exist, or you may no longer be a member.",
    },
    setup_title: "Set up Ceiba",
    workspace_title: "Start working on this computer",
    workspace_sub: "Your projects are kept only on this computer. No account or password needed.",
    setup_sub: (
        "This server, ",
        ", has no organization yet. Create your team's and your account.",
    ),
    organization_name: "Organization name",
    organization_placeholder: "for example, North Workshop",
    email: "Email",
    email_placeholder: "lucia@example.com",
    choose_password: "Choose a password",
    owner_note: "You'll be the owner of the organization. Then your team signs up with the team code.",
    create_organization: "Create the organization",
    start: "Start",
    starting: "Starting…",
    already_founded: Notice {
        title: "This server already has an organization.",
        detail: "Sign in with your account or sign up with the team code.",
    },
    have_account: "Already have an account?",
    register_title: "Sign up",
    register_sub: (
        "Join your team's organization on ",
        " with the code the owner or an admin gave you.",
    ),
    team_code: "Team code",
    create_account: "Create my account",
    creating_account: "Creating your account…",
    wrong_team_code: Notice {
        title: "That team code isn't right.",
        detail: "Check it, or ask the owner or an admin for the current code: they may have changed it.",
    },
    back_to_sign_in: "← Back to sign in",
    reset_title: "Choose a new password",
    reset_sub: "Use the one-time code an admin of your organization gave you. Nobody else will know your password.",
    reset_code: "One-time code",
    reset_code_placeholder: "Paste the code here",
    reset_code_help: "It's 64 letters and digits. Paste it as you got it: spaces don't matter.",
    new_password: "New password",
    save_password: "Save the password",
    saving: "Saving…",
    invalid_reset_code: Notice {
        title: "That code doesn't work.",
        detail: "It may be miscopied, already used, or more than 24 hours old. Ask an admin for a new one.",
    },
    reset_done: Notice {
        title: "Password changed",
        detail: "You can sign in with your new password. We closed the sessions you had open on other devices.",
    },
    organization_missing: "Enter the organization name.",
    entry_username_missing: "Enter a username.",
    email_missing: "Enter your email.",
    entry_password_missing: "Enter a password.",
    team_code_missing: "Enter the team code.",
    reset_code_missing: "Paste the one-time code.",
    username_help: "3 to 32: lowercase letters, digits and . _ -",
    password_help: "At least 8 characters, with an uppercase letter, a lowercase letter and a symbol.",
    organization_name_too_long: "The name can't be longer than 80 characters.",
    username_length: "The username must have 3 to 32 characters.",
    username_shape: "Start with a letter, end with a letter or digit, and use only lowercase letters, digits and . _ - without repeating separators.",
    username_taken: "There's already an account with that username on this server.",
    email_invalid: "That email doesn't look valid.",
    email_taken: "There's already an account with that email on this server.",
    password_too_short: "The password needs at least 8 characters.",
    password_needs_uppercase: "The password needs at least one uppercase letter.",
    password_needs_lowercase: "The password needs at least one lowercase letter.",
    password_needs_symbol: "The password needs at least one symbol.",
    same_as_current: "The new password must be different from the current one.",
    wrong_current_password: "The current password isn't right.",

    my_account: "My account",
    sign_out_failed: Notice {
        title: "We couldn't sign you out.",
        detail: "It's still open in this browser. Check your connection and try again.",
    },
    code_failed: "We couldn't load the code.",
    sign_out: "Sign out",
    person_menu: "Person menu",
    of: " of ",
    sessions: "Sessions",
    sessions_help: "Where you're signed in. Close the one on a device you no longer use or don't recognize.",
    device: "Device",
    started: "Started",
    expires: "Expires",
    status: "Status",
    this_session: "This session",
    unnamed_device: "Unnamed device",
    session_active: "Active",
    session_closed: "Closed",
    session_expired: "Expired",
    close_session: "Close",
    session_closed_title: "Session closed.",
    session_closed_detail: ("", " can't get in anymore without your password."),
    sessions_failed: Notice {
        title: "We couldn't load your sessions.",
        detail: "Check your connection and try again.",
    },
    password_section: "Password",
    password_section_help: "Changing it closes your sessions on other devices; this one stays open.",
    current_password: "Current password",
    change_password: "Change the password",
    changing: "Changing…",
    current_missing: "Enter your current password.",
    new_missing: "Enter the new password.",
    password_changed: Notice {
        title: "Password changed.",
        detail: "We closed your sessions on other devices.",
    },
    password_too_many_attempts: Notice {
        title: "Too many attempts in a row.",
        detail: "Wait a few minutes before trying again. Your password didn't change.",
    },

    organization: "Organization",
    organization_lead: "The people of the organization and their role in it.",
    only_your_email: " You only see your own email.",
    you: "You",
    role_owner: "Owner",
    role_org_admin: "Admin",
    role_org_member: "Member",
    state_active: "Active",
    state_expelled: "Expelled",
    filter_active: "Active",
    filter_expelled: "Expelled",
    team_code_help: (
        "With it, anyone can sign up to ",
        " as a member. Share it only with your team.",
    ),
    copy: "Copy",
    copied: "Copied",
    regenerate: "Regenerate",
    actions_of: "Actions for ",
    one_time_code: "One-time code",
    expel_from: "Expel from ",
    readmit: "Readmit",
    members_failed: Notice {
        title: "We couldn't load the members.",
        detail: "Check your connection and try again.",
    },
    expel_title: "Expel ",
    expel_help: (
        "They can no longer get into ",
        " and leave all its projects.",
    ),
    expel_lead: "Their history is kept, and you can readmit them any time from «Expelled».",
    expel: "Expel",
    readmitted: ("", " is a member of ", " again."),
    readmitted_detail: "They sign in with their usual account. Each project's admins decide whether they rejoin their projects.",
    reset_code_title: "One-time code for ",
    reset_code_dialog_help: (
        "With it, ",
        " chooses a new password without you knowing it.",
    ),
    reset_code_lead: "The code works once, for 24 hours. You'll only see it now: give it in person or through a channel you trust.",
    generate_code: "Generate code",
    reset_code_shown_help: "Copy it now: once you close this window you can't see it again.",
    reset_code_expires: ("Expires on ", " at ", ". "),
    reset_code_where: " uses it in «Forgot your password? Use a code».",
    copy_code: "Copy code",
    done: "Done",
    other_organization: ("A code can't be generated for ", "."),
    other_organization_detail: "They also belong to another organization, so they must change their password from «My account».",
    regenerate_team_title: "Regenerate the team code",
    code_stops: "The current code stops working right away.",
    regenerate_team_lead: (
        "Nobody already in ",
        " leaves. People who haven't signed up yet will need the new code.",
    ),
    changed_meanwhile: Notice {
        title: "Someone changed it meanwhile.",
        detail: "We reloaded the list; try again.",
    },
    not_allowed: Notice {
        title: "Your role no longer lets you do this.",
        detail: "It may have changed; we reloaded the page.",
    },

    members: "Members",
    members_count: ("", " people in the project."),
    add_member: "Add member",
    role_in_project: "Role in the project",
    role_of: ("", "'s role in the project"),
    remove: "Remove",
    leave: "Leave",
    project_code_help: (
        "Anyone in ",
        " who has it joins as a member. It won't let back in someone you removed.",
    ),
    roles: "Roles",
    legend_admin_short: "Admin: manages members",
    legend_member_short: "Member: works in it",
    legend_read_only_short: "Read only: only looks",
    add_title: "Add to ",
    add_help: ("Choose someone from ", " and their role in the project."),
    person: "Person",
    role: "Role",
    admin_description: "Manages members and the project code.",
    member_description: "Works in the project.",
    read_only_description: "Can look at it without changing anything.",
    add: "Add",
    everyone_here: "Everyone's already here.",
    everyone_here_detail: (
        "All active people of ",
        " are in this project. Whoever signs up with the team code can be added here.",
    ),
    remove_title: ("Remove ", " from "),
    remove_help: "They stop seeing and working in the project.",
    remove_lead: (
        "The project code won't let them back in: only a project admin can add them again. They stay in ",
        ".",
    ),
    member_removed: ("You removed ", " from the project."),
    removed_detail: "The project code won't let them back in; only an admin can add them again.",
    last_admin: Notice {
        title: "The project needs at least one admin.",
        detail: "Before you stop being admin or leave, give the admin role to someone else.",
    },
    regenerate_project_title: "Regenerate the project code",
    regenerate_project_lead: "Nobody leaves the project. Whoever hasn't joined yet will need the new code.",
    project_members_failed: Notice {
        title: "We couldn't load the members.",
        detail: "Check your connection and try again.",
    },

    edit_project: "Edit project",
    edit_project_help: "If you change the key, the issues take the new one. Links with the old one still open the project.",
    project_description: "Description (optional)",
    project_description_too_long: "The description has 2000 characters at most.",
    project_description_invalid_character: "The description has a character that can't be stored.",
    save_project: "Save",
    project_changed_meanwhile: Notice {
        title: "Someone changed the project meanwhile.",
        detail: "This is what it has now. Make your change again and save.",
    },
    delete_project: "Delete project",
    delete_project_title: ("Delete ", ""),
    delete_project_help: "This can't be undone.",
    delete_project_lead: "Nobody will be able to open the project, its issues or its sprints again.",
    delete_project_type: ("Type ", " to confirm"),
    delete_project_mismatch: "That isn't the key of the project.",
    board: BoardTexts {
        tab_board: "Board",
        tab_members: "Members",
        tabs_label: "Parts of the project",
        groups_label: "Groups",
        to_do: "To do",
        in_progress: "In progress",
        done: "Done",
        mode: (
            "",
            "Sprint",
            " board · each column is a status of the workflow",
        ),
        columns_label: "Statuses of the workflow, in order",
        default_done: "Default done",
        no_issues: "No issues",
        move_column: ("Move ", ""),
        options_of: ("Options for ", ""),
        group_of: ("Group ", ""),
        rename: "Rename",
        group: "Group",
        move_left: "Move left",
        move_right: "Move right",
        make_default: "Make default done",
        remove: "Remove",
        why_not_remove: "It is the default done status: make another one default first.",
        retiring: "Retiring",
        finish_removal: "Finish removing",
        new_name_of: ("New name for ", ""),
        save: "Save",
        add_status: "Add status",
        new_status: "New status",
        add: "Add",
        remove_title: ("Remove the column «", "»"),
        remove_help: "The status leaves the workflow.",
        remove_lead: (
            "If the column ",
            "still has issues",
            ", move them to another one first.",
        ),
        name_missing: "Enter a name.",
        name_taken: "There is already a status with that name.",
        name_too_long: "The name is too long: 40 characters at most.",
        group_left_empty: (
            "The group «",
            "» needs at least one status.",
            "Add another column to that group first, or move one into it.",
        ),
        new_default_done: (
            "«",
            "» is now the default done status.",
            "Issues land there when something marks them finished, such as a rule or a commit with #done.",
        ),
        preparing: Notice {
            title: "We are preparing this project's board.",
            detail: "Its columns come from the Scrum template. It only takes a moment; we will ask again for you.",
        },
        try_again: "Try again",
        changed_meanwhile: Notice {
            title: "Someone changed the board meanwhile.",
            detail: "We reloaded it; try again.",
        },
        has_issues: Notice {
            title: "The column still has issues.",
            detail: "It stays on the board; move them to another column first.",
        },
        retiring_notice: Notice {
            title: "This status is being removed.",
            detail: "We reloaded the board; it will be gone in a moment.",
        },
        unknown_column: Notice {
            title: "Some issues are in a column we can't see yet.",
            detail: "Someone changed the board; try again to see it.",
        },
        new_issue: "New issue",
        new_issue_help: "It starts in the first to-do status of the workflow.",
        issue_type: "Type",
        issue_types: ["Epic", "Story", "Task", "Bug", "Subtask"],
        title: "Title",
        description: "Description (optional, Markdown)",
        parent: "Parent",
        no_epic: "No epic",
        choose_parent: "Choose the parent issue",
        create: "Create",
        creating: "Creating…",
        title_missing: "Enter a title.",
        title_too_long: "The title is too long: 255 characters at most.",
        parent_missing: "Choose the parent issue.",
        parent_no_longer_fits: "That parent no longer fits; choose another.",
        issue_created: ("", " was created."),
        issues_failed: Notice {
            title: "We could not load the issues.",
            detail: "Check your connection and try again.",
        },
        form_changed_meanwhile: Notice {
            title: "Someone changed the board meanwhile.",
            detail: "We reloaded it; try again.",
        },
        form_preparing: Notice {
            title: "We are preparing the board.",
            detail: "Try again in a moment.",
        },
        parent_of: ("Subtask of ", ""),
        in_epic: ("In epic ", ""),
        issue_count: ("", " issues"),
        edit: "Edit",
        assignee: "Assignee",
        unassigned: "Unassigned",
        priority: "Priority",
        no_priority: "No priority",
        priorities: ["Lowest", "Low", "Medium", "High", "Highest"],
        points: "Points",
        labels: "Labels",
        labels_help: "Separated by commas.",
        epic: "Epic",
        start_date: "Start",
        due_date: "Due",
        save_changes: "Save",
        points_invalid: "Enter a whole number.",
        label_empty: "A label cannot be empty.",
        label_too_long: "Each label can have 32 characters at most.",
        too_many_labels: "10 labels at most.",
        label_repeated: "That label repeats; case doesn't matter.",
        label_invalid_character: "A label can't contain commas.",
        start_after_due: "The start can't be after the due date.",
        invalid_date: "Write the date as YYYY-MM-DD.",
        assignee_not_allowed: "That person can only read the project.",
        epic_with_points: "An epic has no points.",
        edit_changed_meanwhile: Notice {
            title: "Someone changed the issue meanwhile.",
            detail: "We reloaded it; check what you wrote and try again.",
        },
        edit_unreachable: Notice {
            title: "We don't know whether it was saved.",
            detail: "Check the issue before saving again: the server may have saved it.",
        },
        delete: "Delete",
        deleting: "Deleting…",
        delete_confirm: Notice {
            title: "Delete this issue?",
            detail: "It will no longer be seen on the board, and its key won't be used again.",
        },
        delete_confirm_button: "Yes, delete",
        delete_has_children: Notice {
            title: "This issue has children.",
            detail: "Delete its stories or subtasks, or give them another parent, before deleting it.",
        },
        delete_unreachable: Notice {
            title: "We don't know whether it was deleted.",
            detail: "We reloaded the issues; check the board before trying again.",
        },
        status: "Status",
        moving: "Moving…",
        move_changed_meanwhile: Notice {
            title: "Someone moved the issue meanwhile.",
            detail: "We reloaded it; the selector shows where it is now.",
        },
        move_status_gone: Notice {
            title: "That status is no longer available.",
            detail: "It is being removed from the workflow; we reloaded the board.",
        },
        move_unreachable: Notice {
            title: "We don't know whether it moved.",
            detail: "We reloaded the issues; check where it is before moving it again.",
        },
        move_rank_exhausted: Notice {
            title: "There is no room left between those two cards.",
            detail: "We reloaded the issues; move it somewhere else.",
        },
        move_up: "Move up",
        move_down: "Move down",
        move_up_label: "Move up one place in its column",
        move_down_label: "Move down one place in its column",
        order_label: "Order in its column",
        card_role: "draggable card",
        card_help: "To move a card with the keyboard, open it: its panel has the status selector, «Move up» and «Move down».",
        card_changed_meanwhile: Notice {
            title: "Someone moved this card meanwhile.",
            detail: "The board shows where it is now.",
        },
        card_status_gone: Notice {
            title: "That column is no longer available.",
            detail: "It is being removed from the workflow; the card went back and we reloaded the board.",
        },
        card_rank_exhausted: Notice {
            title: "There is no room left between those two cards.",
            detail: "Drop it somewhere else.",
        },
        card_unreachable: Notice {
            title: "We don't know whether the card moved: there was no answer.",
            detail: "We reloaded the board; check where it is before moving it again.",
        },
        card_outcome_unknown: Notice {
            title: "We don't know whether the card moved: we couldn't read the answer.",
            detail: "We reloaded the board; check where it is before moving it again.",
        },
        card_not_allowed: Notice {
            title: "Your role no longer lets you move cards.",
            detail: "The card went back. It may have been changed; we reloaded the project.",
        },
        card_issue_gone: Notice {
            title: "That issue no longer exists.",
            detail: "Someone deleted it meanwhile; we reloaded the board.",
        },
        failed: Notice {
            title: "We could not load the board.",
            detail: "Check your connection and try again.",
        },
        loading: "Loading the board…",
        adding: "Adding…",
        saving: "Saving…",
        comments: "Comments",
        comments_loading: "Loading comments…",
        no_comments: "No comments yet.",
        comment_label: "Comment (Markdown)",
        comment_placeholder: "Write a comment",
        comment: "Comment",
        commenting: "Commenting…",
        comment_empty: "Enter a comment.",
        comment_too_long: "The comment can't be longer than 10,000 characters.",
        unknown_account: "Unknown account",
        comments_failed: Notice {
            title: "We couldn't load the comments.",
            detail: "Check your connection and try again.",
        },
        too_fast: Notice {
            title: "You're going too fast.",
            detail: "Wait a few seconds and try again.",
        },
        comment_unreachable: Notice {
            title: "We don't know whether the comment was saved.",
            detail: "Check the list before writing it again: the server may have saved it.",
        },
        watching_count: "watching",
        watchers_label: "Watching:",
        watchers_loading: "Loading watchers…",
        watchers_failed: Notice {
            title: "We couldn't load who is watching the issue.",
            detail: "Check your connection and try again.",
        },
        watch: "Watch",
        unwatch: "Stop watching",
        watch_saving: "Saving…",
        watch_unreachable: Notice {
            title: "We don't know whether it was saved.",
            detail: "We read again who is watching the issue.",
        },
        issue_tabs_label: "Comments and history",
        history: "History",
        history_loading: "Loading history…",
        history_more: "Load more",
        no_history: "No changes yet.",
        history_failed: Notice {
            title: "We couldn't load the history.",
            detail: "Check your connection and try again.",
        },
        history_created: "created the issue",
        history_changed: "changed",
        history_description: "the description",
        history_transitioned: "moved the issue from",
        history_transition_to: "to",
        history_commented: "commented",
        history_empty: "(empty)",
        history_unknown_parent: "an issue no longer shown",
        sprint: "Sprint",
        backlog: "Backlog",
        closed_sprint: "Closed sprint",
        scope_label: "Which issues the board shows",
        scope_active: "Active sprint",
        scope_all: "All",
        sprint_unavailable: "That sprint no longer takes issues. We reloaded the sprints.",
        sprint_not_allowed: "An epic or a subtask has no sprint of its own.",
    },
    sprints: SprintsTexts {
        tab: "Sprints",
        create: "Create sprint",
        start_action: "Start",
        start_title: "Start sprint",
        start_sprint: "Start sprint",
        new_title: "New sprint",
        edit_title: "Edit sprint",
        goal: "Goal",
        start: "Start",
        end: "End",
        no_dates: "No dates",
        from: "From",
        until: "Until",
        planned: "Planned",
        active: "Active",
        name_too_long: "The name can't be longer than 64 characters.",
        goal_too_long: "The goal can't be longer than 1,000 characters.",
        dates_reversed: "The start date can't be after the end date.",
        date_malformed: "Enter a valid date in YYYY-MM-DD format.",
        dates_required: Notice {
            title: "Give it a start and end date before starting it.",
            detail: "",
        },
        another_sprint_active: Notice {
            title: "There's already an active sprint in this project. Close it before starting another. We reloaded the list.",
            detail: "",
        },
        already_active: Notice {
            title: "This sprint is already active. We reloaded the list.",
            detail: "",
        },
        start_closed: Notice {
            title: "This sprint is already closed. We reloaded the list.",
            detail: "",
        },
        active_dates_required: "An active sprint needs a start and end date.",
        changed_meanwhile: Notice {
            title: "Someone changed the sprint meanwhile.",
            detail: "We reloaded the list; try again.",
        },
        unreachable: Notice {
            title: "We don't know whether it was saved.",
            detail: "",
        },
        closed: Notice {
            title: "This sprint is already closed.",
            detail: "It can't be edited anymore. We reloaded the list.",
        },
        close_action: "Close",
        close_title: "Close sprint",
        close_sprint: "Close sprint",
        close_help: "Finished issues stay in this sprint.",
        move_to: "Unfinished issues go to",
        backlog: "Backlog",
        not_active: Notice {
            title: "This sprint is no longer active. We reloaded the list.",
            detail: "",
        },
        destination_not_planned: Notice {
            title: "The sprint chosen for unfinished issues is no longer planned.",
            detail: "We reloaded the list; choose another.",
        },
    },
    backlog: BacklogTexts {
        tab: "Backlog",
        loading: "Loading the backlog…",
        sections_label: "Sprints and backlog of the project",
        backlog: "Backlog",
        active: "Active sprint",
        planned: "Planned",
        count: ("", " issues"),
        empty: "No issues.",
        move_up: "Move up",
        move_down: "Move down",
        move_up_of: ("Move ", " up one place in its section"),
        move_down_of: ("Move ", " down one place in its section"),
        status_of: ("Status: ", ""),
        row_role: "draggable row",
        row_help: "To order a row with the keyboard, use its «Move up» and «Move down» buttons.",
        sprints_failed: Notice {
            title: "We could not load the sprints.",
            detail: "Without them we cannot tell which section each issue goes in.",
        },
        row_changed_meanwhile: Notice {
            title: "That issue or its neighbour changed meanwhile.",
            detail: "One of them may have changed sprint; the row went back to its place and the backlog was read again.",
        },
        row_rank_exhausted: Notice {
            title: "There is no room left between those two rows.",
            detail: "Drop it somewhere else.",
        },
        row_unreachable: Notice {
            title: "We do not know whether the row moved: there was no answer.",
            detail: "The backlog was read again; check where it is before moving it again.",
        },
        row_outcome_unknown: Notice {
            title: "We do not know whether the row moved: we could not read the answer.",
            detail: "The backlog was read again; check where it is before moving it again.",
        },
        row_not_allowed: Notice {
            title: "Your role no longer lets you order the backlog.",
            detail: "The row went back to its place. It may have been changed; we reloaded the project.",
        },
        row_issue_gone: Notice {
            title: "That issue no longer exists.",
            detail: "Someone deleted it meanwhile; the backlog was read again.",
        },
    },
};
