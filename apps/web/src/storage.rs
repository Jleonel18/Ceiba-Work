//! The `Storage` adapter of the web: the browser's `localStorage`.
//!
//! A private window or blocked site data makes it fail; then nothing is
//! remembered and «Último abierto» is simply not shown (D32).

use ceiba_ui::gateway::{OrganizationId, ProjectId};
use ceiba_ui::{Language, Storage};

#[derive(Debug, Clone, Copy, Default)]
pub struct BrowserStorage;

// TODO(E2-2): «Último abierto» lives in this browser only, for now (D32).
// Decide later whether the server should keep it, so it follows the person
// from one device to another.
fn key(username: &str, organization: &OrganizationId) -> String {
    format!("ceiba.last-opened.{}.{username}", organization.0)
}

/// Of this browser, not of a person: it applies before signing in (D35).
const LANGUAGE: &str = "ceiba.language";

fn local() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

impl Storage for BrowserStorage {
    fn last_opened(&self, username: &str, organization: &OrganizationId) -> Option<ProjectId> {
        local()?
            .get_item(&key(username, organization))
            .ok()
            .flatten()
            .map(ProjectId)
    }

    fn remember_last_opened(
        &self,
        username: &str,
        organization: &OrganizationId,
        project: &ProjectId,
    ) {
        if let Some(storage) = local() {
            // Losing it only hides «Último abierto»; nothing to report.
            let _ = storage.set_item(&key(username, organization), &project.0);
        }
    }

    fn language(&self) -> Option<Language> {
        match local()?.get_item(LANGUAGE).ok().flatten()?.as_str() {
            "es" => Some(Language::Spanish),
            "en" => Some(Language::English),
            _ => None,
        }
    }

    fn remember_language(&self, language: Language) {
        if let Some(storage) = local() {
            let code = match language {
                Language::Spanish => "es",
                Language::English => "en",
            };
            // Lost, the browser's own language is used next time (D35).
            let _ = storage.set_item(LANGUAGE, code);
        }
    }
}
