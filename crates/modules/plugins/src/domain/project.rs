use ceiba_kernel::{Id, Timestamp};

use super::choice::Selection;
use super::plugin::Plugin;
use super::references::{AccountId, OrganizationId, ProjectId};

/// One of the plugins of an organization, in one of its projects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectPlugin {
    pub plugin: Plugin,
    pub on: bool,
}

impl Selection {
    /// What a project turns on and off, when `off` is what it turned off:
    /// only what its organization chose, and on until someone says otherwise
    /// (E11-3, D80).
    pub fn in_project(&self, off: &[Plugin]) -> Vec<ProjectPlugin> {
        self.plugins()
            .filter(|plugin| plugin.is_per_project())
            .map(|plugin| ProjectPlugin {
                plugin,
                on: !off.contains(&plugin),
            })
            .collect()
    }
}

/// A plugin was turned on or off in a project (E11-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPluginTurned {
    pub event_id: Id,
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub plugin: Plugin,
    pub on: bool,
    pub account_id: AccountId,
    pub occurred_at: Timestamp,
}

impl ProjectPluginTurned {
    /// The name of the event, as it is stored.
    pub const NAME: &'static str = "ProjectPluginTurned";
}
