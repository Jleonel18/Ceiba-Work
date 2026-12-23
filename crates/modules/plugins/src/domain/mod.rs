//! Domain of the plugins module.

mod choice;
mod installed;
mod plugin;
mod project;
mod references;

pub use choice::{PluginChoice, PluginDataErased, PluginsChosen, Selection, SelectionViolation};
pub use installed::{InstalledPlugins, MissingPlugin};
pub use plugin::{Plugin, WorkspaceUse};
pub use project::{ProjectPlugin, ProjectPluginTurned};
pub use references::{AccountId, OrganizationId, ProjectId};
