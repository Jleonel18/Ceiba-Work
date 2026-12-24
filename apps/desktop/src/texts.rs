//! What the desktop itself says, outside the web interface: its menu and
//! its dialogs (E13-5). They follow the language of the system, because
//! they exist before the page and its choice do.

use ceiba_kernel::Language;
use ceiba_storage_sql::sqlite::SqliteBackupError;

pub struct Texts {
    pub menu: &'static str,
    pub save: &'static str,
    pub restore: &'static str,
    pub show_folder: &'static str,
    pub file_kind: &'static str,
    pub saved: &'static str,
    pub save_failed: &'static str,
    pub confirm_restore: &'static str,
    pub confirm: &'static str,
    pub cancel: &'static str,
    pub restore_failed: &'static str,
    pub daily_failed: &'static str,
    pub open_failed: &'static str,
    pub offer_restore: &'static str,
    pub choose: &'static str,
    pub quit: &'static str,
    /// A file attached to an issue (E4-6).
    pub file_not_saved: &'static str,
    pub file_not_read: &'static str,
    damaged: &'static str,
    newer: &'static str,
    in_use: &'static str,
}

const SPANISH: Texts = Texts {
    menu: "Copias de seguridad",
    save: "Guardar una copia…",
    restore: "Restaurar una copia…",
    show_folder: "Ver las copias automáticas",
    file_kind: "Copia de Ceiba",
    saved: "La copia está guardada.",
    save_failed: "No se guardó la copia.",
    confirm_restore: "Todo lo que hay ahora en Ceiba se sustituye por lo que tiene la copia. \
                      Lo de ahora se guarda antes entre las copias automáticas. Ceiba se \
                      cerrará y volverá a abrirse.",
    confirm: "Restaurar",
    cancel: "Cancelar",
    restore_failed: "No se restauró la copia. Tus datos siguen como estaban.",
    daily_failed: "Ceiba no pudo hacer la copia de seguridad de hoy. Puedes seguir trabajando, \
                   pero guarda una copia en otro lugar desde el menú «Copias de seguridad».",
    open_failed: "Ceiba no pudo abrir tus datos.",
    offer_restore: "Puedes restaurar una copia de seguridad. Lo que hay ahora se conserva.",
    choose: "Elegir una copia…",
    quit: "Salir",
    file_not_saved: "No se guardó el archivo.",
    file_not_read: "Puede que alguien lo haya quitado. Vuelve a abrir la tarea para comprobarlo.",
    damaged: "El archivo no es una copia de Ceiba o está dañado.",
    newer: "La copia es de una versión más nueva de Ceiba. Actualiza la aplicación primero.",
    in_use: "Ceiba está abierta en otra ventana. Ciérrala y vuelve a intentarlo.",
};

const ENGLISH: Texts = Texts {
    menu: "Backups",
    save: "Save a backup…",
    restore: "Restore a backup…",
    show_folder: "Show the automatic backups",
    file_kind: "Ceiba backup",
    saved: "The backup is saved.",
    save_failed: "The backup was not saved.",
    confirm_restore: "Everything in Ceiba now is replaced by what the backup has. What is there \
                      now is kept first, among the automatic backups. Ceiba will close and open \
                      again.",
    confirm: "Restore",
    cancel: "Cancel",
    restore_failed: "The backup was not restored. Your data is as it was.",
    daily_failed: "Ceiba could not make today's backup. You can keep working, but save a backup \
                   somewhere else from the “Backups” menu.",
    open_failed: "Ceiba could not open your data.",
    offer_restore: "You can restore a backup. What is there now is kept.",
    choose: "Choose a backup…",
    quit: "Quit",
    file_not_saved: "The file was not saved.",
    file_not_read: "Someone may have removed it. Open the issue again to check.",
    damaged: "The file is not a Ceiba backup, or it is damaged.",
    newer: "The backup is from a newer version of Ceiba. Update the application first.",
    in_use: "Ceiba is open in another window. Close it and try again.",
};

impl Texts {
    pub fn of(language: Language) -> &'static Self {
        match language {
            Language::Spanish => &SPANISH,
            Language::English => &ENGLISH,
        }
    }

    pub fn in_use(&self) -> &'static str {
        self.in_use
    }

    /// Why a backup was not made or restored; what the person cannot act on
    /// goes as the system tells it.
    pub fn reason(&self, error: &SqliteBackupError) -> String {
        match error {
            SqliteBackupError::Damaged => self.damaged.to_owned(),
            SqliteBackupError::NewerSchema => self.newer.to_owned(),
            SqliteBackupError::InUse => self.in_use.to_owned(),
            SqliteBackupError::Storage(_) | SqliteBackupError::Io(_) => error.to_string(),
        }
    }
}

/// The language for a locale of the system, such as `en-US`: English for
/// any English, and Spanish, the default, for everything else.
pub fn language_of(locale: Option<&str>) -> Language {
    let tag = locale
        .and_then(|locale| locale.split(['-', '_', '.']).next())
        .unwrap_or_default();
    tag.to_ascii_lowercase().parse().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_the_system_or_spanish() {
        for locale in ["en", "en-US", "en_GB.UTF-8", "EN-us"] {
            assert_eq!(language_of(Some(locale)), Language::English, "{locale}");
        }
        for locale in [Some("es-GT"), Some("fr-FR"), Some("C"), Some(""), None] {
            assert_eq!(language_of(locale), Language::Spanish, "{locale:?}");
        }
    }
}
