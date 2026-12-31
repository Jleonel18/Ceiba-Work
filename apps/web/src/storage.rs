//! The `Storage` adapter of the web: the browser's `localStorage`.
//!
//! A private window or blocked site data makes it fail; then nothing is
//! remembered and «Último abierto» is simply not shown (D32).

use ceiba_ui::gateway::{AccountId, OrganizationId, ProjectId};
use ceiba_ui::{Language, Storage};

#[derive(Debug, Clone, Copy, Default)]
pub struct BrowserStorage;

// TODO(E2-2): «Último abierto» lives in this browser only, for now (D32).
// Decide later whether the server should keep it, so it follows the person
// from one device to another.
fn key(username: &str, organization: &OrganizationId) -> String {
    format!("ceiba.last-opened.{}.{username}", organization.0)
}

/// By the identifier of the account, so a shared browser does not show who
/// used it (D106).
fn organization_key(account: &AccountId) -> String {
    format!("ceiba.last-organization.{}", account.0)
}

/// Of this browser, not of a person: it applies before signing in (D35).
const LANGUAGE: &str = "ceiba.language";

fn local() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// What only this tab remembers, also after reloading.
fn tab() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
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

    fn last_organization(&self, account: &AccountId) -> Option<OrganizationId> {
        let key = organization_key(account);
        let read = |storage: web_sys::Storage| storage.get_item(&key).ok().flatten();
        tab()
            .and_then(read)
            .or_else(|| local().and_then(read))
            .map(OrganizationId)
    }

    /// In the tab, so each one keeps its own when it reloads, and in the
    /// browser, for the tabs opened later.
    fn remember_organization(&self, account: &AccountId, organization: &OrganizationId) {
        let key = organization_key(account);
        for storage in [tab(), local()].into_iter().flatten() {
            // Lost, the first one by name opens next time.
            let _ = storage.set_item(&key, &organization.0);
        }
    }

    fn language(&self) -> Option<Language> {
        Language::from_tag(&local()?.get_item(LANGUAGE).ok().flatten()?)
    }

    fn remember_language(&self, language: Language) {
        if let Some(storage) = local() {
            // Lost, the browser's own language is used next time (D35).
            let _ = storage.set_item(LANGUAGE, language.tag());
        }
    }
}
