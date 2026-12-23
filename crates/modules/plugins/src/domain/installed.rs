use std::collections::BTreeSet;

use super::plugin::Plugin;

/// An installation with `plugin` and without `needed`, which it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingPlugin {
    pub plugin: Plugin,
    pub needed: Plugin,
}

/// The plugins an installation carries, which its operator decides (E11-1,
/// D79). One that is not here cannot be chosen and does not work, even for
/// an organization that had chosen it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPlugins(BTreeSet<Plugin>);

impl Default for InstalledPlugins {
    /// All of them.
    fn default() -> Self {
        Self(Plugin::ALL.into_iter().collect())
    }
}

impl InstalledPlugins {
    /// Only those: each with the one it needs.
    pub fn only(plugins: impl IntoIterator<Item = Plugin>) -> Result<Self, MissingPlugin> {
        let plugins: BTreeSet<Plugin> = plugins.into_iter().collect();
        for plugin in &plugins {
            if let Some(needed) = plugin.needs()
                && !plugins.contains(&needed)
            {
                return Err(MissingPlugin {
                    plugin: *plugin,
                    needed,
                });
            }
        }
        Ok(Self(plugins))
    }

    pub fn has(&self, plugin: Plugin) -> bool {
        self.0.contains(&plugin)
    }

    /// In the order they are offered.
    pub fn iter(&self) -> impl Iterator<Item = Plugin> + '_ {
        self.0.iter().copied()
    }
}
