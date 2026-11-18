//! The words of the interface, in Spanish (D32). The English ones come with
//! E13-5; the state of `ceiba-ui` never carries text.

use ceiba_ui::gateway::ProjectRole;
use ceiba_ui::screens::create::{KeyError, NAME_MAX_LENGTH, NameError};
use ceiba_ui::screens::join::JoinNotice;
use ceiba_ui::screens::login::LoginNotice;

/// A notice: the sentence in bold and its explanation.
pub struct Notice {
    pub title: String,
    pub detail: &'static str,
}

pub fn login_notice(notice: LoginNotice) -> Notice {
    let (title, detail) = match notice {
        LoginNotice::Generic => (
            "No pudimos iniciar tu sesión.",
            "Revisa tu nombre de usuario y tu contraseña. Si lo intentaste varias veces, espera unos minutos antes de volver a probar.",
        ),
        LoginNotice::ServerBusy => (
            "El servidor está ocupado.",
            "No es por lo que escribiste: vuelve a intentarlo en unos segundos.",
        ),
        LoginNotice::SessionEnded => ("Tu sesión terminó.", "Vuelve a entrar para seguir."),
        LoginNotice::Unexpected => UNEXPECTED,
    };
    Notice {
        title: title.to_owned(),
        detail,
    }
}

/// No answer, or one the interface did not expect.
const UNEXPECTED: (&str, &str) = (
    "No pudimos hablar con el servidor.",
    "Vuelve a intentarlo en unos segundos.",
);

pub fn unexpected() -> Notice {
    Notice {
        title: UNEXPECTED.0.to_owned(),
        detail: UNEXPECTED.1,
    }
}

pub fn join_notice(notice: JoinNotice) -> Notice {
    let (title, detail) = match notice {
        JoinNotice::WrongCode => (
            "El código no es correcto.",
            "Revísalo o pide el código actual a un admin del proyecto: puede haberlo cambiado.",
        ),
        JoinNotice::AlreadyMember => (
            "Ya eres miembro de este proyecto.",
            "Lo encontrarás en tu lista.",
        ),
        JoinNotice::Removed => (
            "Un admin te quitó de este proyecto.",
            "El código no te deja volver; pide a un admin que te añada otra vez.",
        ),
        JoinNotice::Unexpected => UNEXPECTED,
    };
    Notice {
        title: title.to_owned(),
        detail,
    }
}

pub fn name_error(error: NameError) -> String {
    match error {
        NameError::Missing => "Escribe el nombre del proyecto.".to_owned(),
        NameError::TooLong => {
            format!("El nombre no puede pasar de {NAME_MAX_LENGTH} caracteres.")
        }
    }
}

pub fn key_error(error: &KeyError, organization: &str) -> String {
    match error {
        KeyError::Missing => "Escribe la clave del proyecto.".to_owned(),
        KeyError::TooShort => "La clave necesita al menos 2 caracteres.".to_owned(),
        KeyError::TooLong => "La clave no puede pasar de 10 caracteres.".to_owned(),
        KeyError::InvalidCharacter => "La clave solo admite letras sin tilde y cifras.".to_owned(),
        KeyError::StartsWithDigit => "La clave tiene que empezar por una letra.".to_owned(),
        KeyError::Taken(key) => {
            format!("Ya hay un proyecto con la clave {key} en {organization}.")
        }
    }
}

pub fn role(role: ProjectRole) -> &'static str {
    match role {
        ProjectRole::Admin => "Admin del proyecto",
        ProjectRole::Member => "Miembro",
        ProjectRole::ReadOnly => "Solo lectura",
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

/// What a person with each role can do, for the legend of the rail.
pub fn role_legend(role: ProjectRole) -> &'static str {
    match role {
        ProjectRole::Admin => "Puedes gestionar miembros",
        ProjectRole::Member => "Puedes trabajar en él",
        ProjectRole::ReadOnly => "Solo puedes mirar",
    }
}
