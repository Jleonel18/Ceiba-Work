//! The `Storage` port: what this browser remembers for one person (D32).
//!
//! Only conveniences live here, never something the system needs: losing it
//! (another browser, cleared site data) only hides «Último abierto».

use crate::gateway::{OrganizationId, ProjectId};
use crate::language::Language;

/// The browser's own storage. Reads and writes may fail silently: a private
/// window or blocked site data behaves as an empty storage.
pub trait Storage {
    /// The project this person last opened in this organization, here.
    fn last_opened(&self, username: &str, organization: &OrganizationId) -> Option<ProjectId>;

    /// Remembers the project this person just opened.
    fn remember_last_opened(
        &self,
        username: &str,
        organization: &OrganizationId,
        project: &ProjectId,
    );

    /// The language chosen in this browser, by whoever used it (D35).
    fn language(&self) -> Option<Language>;

    /// Remembers the language just chosen.
    fn remember_language(&self, language: Language);
}
