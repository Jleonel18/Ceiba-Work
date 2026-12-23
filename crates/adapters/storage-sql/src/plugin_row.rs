//! How the plugins an organization chose are written to and read from rows,
//! shared by both engines (E11-4, D71).

use ceiba_kernel::Timestamp;
use ceiba_plugins::application::ports::StorageError;
use ceiba_plugins::domain::{OrganizationId, Plugin, PluginChoice, Selection, WorkspaceUse};

use crate::error::plugin_storage_error;

/// The plugins with those names, in the order of the catalogue. One this
/// release does not know, written by a newer one, is left out.
pub(crate) fn plugins_of(ids: &[String]) -> Vec<Plugin> {
    let mut plugins: Vec<Plugin> = ids.iter().filter_map(|id| Plugin::from_id(id)).collect();
    plugins.sort_unstable();
    plugins
}

/// Rebuilds a choice from its row and the plugins of its other rows.
pub(crate) fn choice_from_columns(
    organization: OrganizationId,
    workspace_use: &str,
    plugins: &[String],
    revision: i64,
    updated_at: Timestamp,
) -> Result<PluginChoice, StorageError> {
    let workspace_use = WorkspaceUse::from_id(workspace_use).ok_or_else(|| {
        plugin_storage_error(format!("stored use {workspace_use:?} is not known"))
    })?;
    let selection = Selection::new(workspace_use, plugins_of(plugins)).map_err(|violation| {
        plugin_storage_error(format!("stored plugins are not valid: {violation:?}"))
    })?;
    let revision = u32::try_from(revision)
        .map_err(|_| plugin_storage_error(format!("stored revision {revision} is not valid")))?;
    Ok(PluginChoice::restore(
        organization,
        selection,
        revision,
        updated_at,
    ))
}
