//! Domain of the plugins module.

mod choice;
mod installed;
mod plugin;
mod references;

pub use choice::{PluginChoice, PluginDataErased, PluginsChosen, Selection, SelectionViolation};
pub use installed::{InstalledPlugins, MissingPlugin};
pub use plugin::{Plugin, WorkspaceUse};
pub use references::{AccountId, OrganizationId};
