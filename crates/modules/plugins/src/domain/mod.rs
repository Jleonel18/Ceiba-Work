//! Domain of the plugins module.

mod choice;
mod plugin;
mod references;

pub use choice::{PluginChoice, PluginsChosen, Selection, SelectionViolation};
pub use plugin::{Plugin, WorkspaceUse};
pub use references::{AccountId, OrganizationId};
