//! What Ceiba is used for and which plugins it carries (E11-4, D71): the
//! questions of the first launch and the page «Plugins», which also erases
//! what a plugin out of the choice had stored (E11-2, D79).

use crate::app::Ticket;
use crate::gateway::{Failure, PluginChoice, PluginInfo, WorkspaceUse};
use crate::screens::account::Loadable;
use crate::screens::entry::EntryForm;

/// The answer about the use and the plugins ticked, over the catalogue the
/// system gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginPicker {
    pub(crate) catalogue: Loadable<Vec<PluginInfo>>,
    pub(crate) workspace_use: Option<WorkspaceUse>,
    /// In the order of the catalogue.
    pub(crate) chosen: Vec<String>,
}

impl PluginPicker {
    pub fn catalogue(&self) -> &Loadable<Vec<PluginInfo>> {
        &self.catalogue
    }

    pub fn workspace_use(&self) -> Option<WorkspaceUse> {
        self.workspace_use
    }

    pub fn is_chosen(&self, id: &str) -> bool {
        self.chosen.iter().any(|chosen| chosen == id)
    }

    pub fn chosen(&self) -> &[String] {
        &self.chosen
    }

    fn plugins(&self) -> &[PluginInfo] {
        self.catalogue.loaded().map_or(&[], Vec::as_slice)
    }

    /// The plugins that go with the use answered; none before the answer.
    pub fn offered(&self) -> impl Iterator<Item = &PluginInfo> {
        let workspace_use = self.workspace_use;
        self.plugins()
            .iter()
            .filter(move |plugin| match workspace_use {
                Some(WorkspaceUse::Team) => true,
                Some(WorkspaceUse::Personal) => !plugin.for_teams,
                None => false,
            })
    }

    /// Answers the use. Another one than before leaves the plugins that go
    /// with it, and ticks the ones suggested to a team.
    pub(crate) fn answer(&mut self, workspace_use: WorkspaceUse) {
        if self.workspace_use == Some(workspace_use) {
            return;
        }
        self.workspace_use = Some(workspace_use);
        self.keep(|picker, plugin| {
            picker.is_chosen(&plugin.id)
                || (workspace_use == WorkspaceUse::Team && plugin.suggested_to_teams)
        });
    }

    /// Ticks a plugin with the one it needs, or unticks it with those that
    /// need it.
    pub(crate) fn toggle(&mut self, id: &str) {
        let needs = |picker: &Self, id: &str| {
            picker
                .plugins()
                .iter()
                .find(|plugin| plugin.id == id)
                .and_then(|plugin| plugin.needs.clone())
        };
        if self.is_chosen(id) {
            self.keep(|picker, plugin| {
                picker.is_chosen(&plugin.id)
                    && plugin.id != id
                    && plugin.needs.as_deref() != Some(id)
            });
        } else {
            let needed = needs(self, id);
            self.keep(|picker, plugin| {
                picker.is_chosen(&plugin.id)
                    || plugin.id == id
                    || Some(&plugin.id) == needed.as_ref()
            });
        }
    }

    /// Leaves ticked the offered plugins that `keep` says, in their order.
    fn keep(&mut self, keep: impl Fn(&Self, &PluginInfo) -> bool) {
        self.chosen = self
            .offered()
            .filter(|plugin| keep(self, plugin))
            .map(|plugin| plugin.id.clone())
            .collect();
    }
}

/// Which question is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// «¿Cómo vas a usar Ceiba?».
    Use,
    /// The plugins that go with the answer.
    Plugins,
    /// Only on the desktop: a team needs a server of its own.
    TeamNeedsServer,
}

/// The questions before the form of `/setup`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Questions {
    pub(crate) step: Step,
    pub(crate) picker: PluginPicker,
    pub(crate) loading: Option<Ticket>,
    /// What was typed in the form, for whoever came back from it.
    pub(crate) form: Option<EntryForm>,
}

impl Questions {
    pub(crate) fn new() -> Self {
        Self {
            step: Step::Use,
            picker: PluginPicker::default(),
            loading: None,
            form: None,
        }
    }

    pub fn step(&self) -> Step {
        self.step
    }

    pub fn picker(&self) -> &PluginPicker {
        &self.picker
    }
}

/// A download of the program of a plugin that has not succeeded (E11-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Download {
    Running(Ticket),
    Failed,
    /// What came was not signed by Ceiba.
    NotTrusted,
}

/// What the page says of the program of a plugin that is downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginProgram {
    /// Not in the saved choice: saving it downloads it.
    OnSave,
    /// Chosen, and nothing has tried yet: as after an update of the
    /// application.
    Missing,
    Running,
    Failed,
    NotTrusted,
}

/// A notice of the page «Plugins».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsNotice {
    Saved,
    /// The data of a plugin is gone.
    Erased,
    ChangedMeanwhile,
    Failed(Failure),
}

/// The page «Plugins».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginsPage {
    pub(crate) picker: PluginPicker,
    pub(crate) saved: PluginChoice,
    /// The plugins of the saved choice without their program (E11-5).
    pub(crate) missing: Vec<String>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) pending: Option<Ticket>,
    pub(crate) notice: Option<PluginsNotice>,
    /// The plugins out of the saved choice that still have data.
    pub(crate) kept: Vec<String>,
    pub(crate) loading_kept: Option<Ticket>,
    /// The one whose data would be erased, while it is asked.
    pub(crate) confirming: Option<String>,
    pub(crate) erasing: Option<Ticket>,
}

impl PluginsPage {
    pub fn picker(&self) -> &PluginPicker {
        &self.picker
    }

    pub fn is_saving(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether there is something to save.
    pub fn has_changes(&self) -> bool {
        self.picker.workspace_use.is_some()
            && (self.picker.workspace_use != self.saved.workspace_use
                || self.picker.chosen != self.saved.chosen)
    }

    /// Whether assistants can already be connected, in «Mi cuenta» (E14-7).
    pub fn connects_assistants(&self) -> bool {
        self.picker.is_chosen("mcp") && self.saved.chosen.iter().any(|id| id == "mcp")
    }

    /// What to say of the program of a plugin, with what is known of its
    /// download; nothing of one that is inside or already here.
    pub(crate) fn program(&self, id: &str, download: Option<Download>) -> Option<PluginProgram> {
        let mut plugins = self.picker.plugins().iter();
        if !plugins.any(|plugin| plugin.id == id && plugin.apart) {
            return None;
        }
        if !self.saved.chosen.iter().any(|chosen| chosen == id) {
            return Some(PluginProgram::OnSave);
        }
        if !self.missing.iter().any(|missing| missing == id) {
            return None;
        }
        Some(match download {
            None => PluginProgram::Missing,
            Some(Download::Running(_)) => PluginProgram::Running,
            Some(Download::Failed) => PluginProgram::Failed,
            Some(Download::NotTrusted) => PluginProgram::NotTrusted,
        })
    }

    pub fn notice(&self) -> Option<PluginsNotice> {
        self.notice
    }

    pub fn kept(&self) -> &[String] {
        &self.kept
    }

    pub fn is_confirming(&self, id: &str) -> bool {
        self.confirming.as_deref() == Some(id)
    }

    pub fn is_erasing(&self) -> bool {
        self.erasing.is_some()
    }
}
