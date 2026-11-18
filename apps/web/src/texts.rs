//! The words of the interface, in Spanish (D32, D34) and in English (D35).
//!
//! Both languages fill the same [`Texts`], so a text without its translation
//! does not compile. The state of `ceiba-ui` never carries text: it only
//! knows which [`Language`] is chosen. A text around a value is a pair (or
//! a trio) of the words before and after it, so the views can put the value
//! in between, as it changes.

use ceiba_ui::Language;
use ceiba_ui::gateway::ProjectRole;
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
};
