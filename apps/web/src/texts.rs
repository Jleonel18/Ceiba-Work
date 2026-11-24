//! The words of the interface, in Spanish (D32, D34) and in English (D35).
//!
//! Both languages fill the same [`Texts`], so a text without its translation
//! does not compile. The state of `ceiba-ui` never carries text: it only
//! knows which [`Language`] is chosen. A text around a value is a pair (or
//! a trio) of the words before and after it, so the views can put the value
//! in between, as it changes.

use ceiba_ui::Language;
use ceiba_ui::gateway::{OrganizationRole, ProjectRole, SessionStatus};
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
    /// Around the name of the server.
    pub setup_sub: Around,
    pub organization_name: &'static str,
    pub organization_placeholder: &'static str,
    pub email: &'static str,
    pub email_placeholder: &'static str,
    pub choose_password: &'static str,
    pub owner_note: &'static str,
    pub create_organization: &'static str,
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

    // The board of a project (E5-1, D39).
    pub board: BoardTexts,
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
    pub edit_unexpected: Notice,
    /// The status selector of the panel (E4-3).
    pub status: &'static str,
    pub moving: &'static str,
    pub move_changed_meanwhile: Notice,
    pub move_status_gone: Notice,
    pub move_unreachable: Notice,
    pub move_unexpected: Notice,
    /// Deleting the issue from its panel (E4-8).
    pub delete: &'static str,
    pub deleting: &'static str,
    pub delete_confirm: Notice,
    pub delete_confirm_button: &'static str,
    pub delete_has_children: Notice,
    pub delete_unreachable: Notice,
    pub delete_unexpected: Notice,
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
    pub fn login_notice(&self, notice: LoginNotice) -> Notice {
        match notice {
            LoginNotice::Generic => self.login_generic,
            LoginNotice::ServerBusy => self.server_busy,
            LoginNotice::SessionEnded => self.session_ended,
            LoginNotice::Unexpected => self.unexpected,
        }
    }

    pub fn join_notice(&self, notice: JoinNotice) -> Notice {
        match notice {
            JoinNotice::WrongCode => self.wrong_code,
            JoinNotice::AlreadyMember => self.already_member,
            JoinNotice::Removed => self.removed,
            JoinNotice::Unexpected => self.unexpected,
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
    setup_sub: (
        "Este servidor, ",
        ", todavía no tiene organización. Crea la de tu equipo y tu cuenta.",
    ),
    organization_name: "Nombre de la organización",
    organization_placeholder: "por ejemplo, Taller Norte",
    email: "Correo",
    email_placeholder: "lucia@tallernorte.mx",
    choose_password: "Elige una contraseña",
    owner_note: "Quedarás como owner de la organización. Después, tu equipo se registra con el código del equipo.",
    create_organization: "Crear la organización",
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
        edit_unexpected: Notice {
            title: "No pudimos guardar la tarea.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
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
        delete_unexpected: Notice {
            title: "No pudimos eliminar la tarea.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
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
        move_unexpected: Notice {
            title: "No pudimos mover la tarea.",
            detail: "Revisa tu conexión y vuelve a intentarlo.",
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
        comment_unreachable: Notice {
            title: "No sabemos si se guardó el comentario.",
            detail: "Revisa la lista antes de volver a escribirlo: el servidor pudo haberlo guardado.",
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
        edit_unexpected: Notice {
            title: "We couldn't save the issue.",
            detail: "Check your connection and try again.",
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
        delete_unexpected: Notice {
            title: "We couldn't delete the issue.",
            detail: "Check your connection and try again.",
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
        move_unexpected: Notice {
            title: "We couldn't move the issue.",
            detail: "Check your connection and try again.",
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
        comment_unreachable: Notice {
            title: "We don't know whether the comment was saved.",
            detail: "Check the list before writing it again: the server may have saved it.",
        },
    },
};
