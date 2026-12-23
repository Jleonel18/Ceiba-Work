use std::collections::BTreeSet;

use ceiba_kernel::{Id, Timestamp};

use super::installed::InstalledPlugins;
use super::plugin::{Plugin, WorkspaceUse};
use super::references::{AccountId, OrganizationId};

/// Why some plugins cannot be chosen together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionViolation {
    /// `plugin` does nothing without `needed`, which was not chosen.
    Needs { plugin: Plugin, needed: Plugin },
    /// It is for teams, and this is for one person.
    OnlyForTeams(Plugin),
}

/// What Ceiba is used for and the plugins wanted, valid together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    workspace_use: WorkspaceUse,
    plugins: BTreeSet<Plugin>,
}

impl Selection {
    pub fn new(
        workspace_use: WorkspaceUse,
        plugins: impl IntoIterator<Item = Plugin>,
    ) -> Result<Self, SelectionViolation> {
        let plugins: BTreeSet<Plugin> = plugins.into_iter().collect();
        for plugin in &plugins {
            if workspace_use == WorkspaceUse::Personal && plugin.is_for_teams() {
                return Err(SelectionViolation::OnlyForTeams(*plugin));
            }
            if let Some(needed) = plugin.needs()
                && !plugins.contains(&needed)
            {
                return Err(SelectionViolation::Needs {
                    plugin: *plugin,
                    needed,
                });
            }
        }
        Ok(Self {
            workspace_use,
            plugins,
        })
    }

    pub fn workspace_use(&self) -> WorkspaceUse {
        self.workspace_use
    }

    /// The plugins chosen, in the order of the catalogue.
    pub fn plugins(&self) -> impl Iterator<Item = Plugin> + '_ {
        self.plugins.iter().copied()
    }

    pub fn has(&self, plugin: Plugin) -> bool {
        self.plugins.contains(&plugin)
    }

    /// What of it works on an installation that carries only `installed`
    /// (E11-1). Still valid: none is installed without the one it needs.
    #[must_use]
    pub fn on(mut self, installed: &InstalledPlugins) -> Self {
        self.plugins.retain(|plugin| installed.has(*plugin));
        self
    }
}

/// The plugins of an organization were chosen, or chosen again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginsChosen {
    pub event_id: Id,
    pub organization_id: OrganizationId,
    pub selection: Selection,
    pub account_id: AccountId,
    pub occurred_at: Timestamp,
}

impl PluginsChosen {
    /// The name of the event, as it is stored.
    pub const NAME: &'static str = "PluginsChosen";
}

/// What a plugin had stored for an organization was erased (E11-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDataErased {
    pub event_id: Id,
    pub organization_id: OrganizationId,
    pub plugin: Plugin,
    pub account_id: AccountId,
    pub occurred_at: Timestamp,
}

impl PluginDataErased {
    /// The name of the event, as it is stored.
    pub const NAME: &'static str = "PluginDataErased";
}

/// The choice of an organization: one, that changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginChoice {
    organization_id: OrganizationId,
    selection: Selection,
    revision: u32,
    updated_at: Timestamp,
}

impl PluginChoice {
    /// The first choice of an organization.
    pub fn first(
        organization_id: OrganizationId,
        selection: Selection,
        account_id: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> (Self, PluginsChosen) {
        Self::at_revision(1, organization_id, selection, account_id, event_id, now)
    }

    /// Another choice, or nothing if it is the same one.
    pub fn change(
        &self,
        selection: Selection,
        account_id: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> Option<(Self, PluginsChosen)> {
        (selection != self.selection).then(|| {
            Self::at_revision(
                self.revision.saturating_add(1),
                self.organization_id,
                selection,
                account_id,
                event_id,
                now,
            )
        })
    }

    fn at_revision(
        revision: u32,
        organization_id: OrganizationId,
        selection: Selection,
        account_id: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> (Self, PluginsChosen) {
        let event = PluginsChosen {
            event_id,
            organization_id,
            selection: selection.clone(),
            account_id,
            occurred_at: now,
        };
        (
            Self::restore(organization_id, selection, revision, now),
            event,
        )
    }

    /// Builds it from its stored values.
    pub fn restore(
        organization_id: OrganizationId,
        selection: Selection,
        revision: u32,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            organization_id,
            selection,
            revision,
            updated_at,
        }
    }

    /// As it works on an installation with those plugins (E11-1).
    #[must_use]
    pub fn on(self, installed: &InstalledPlugins) -> Self {
        Self {
            selection: self.selection.on(installed),
            ..self
        }
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Goes up by one with every change; the first is 1.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}
