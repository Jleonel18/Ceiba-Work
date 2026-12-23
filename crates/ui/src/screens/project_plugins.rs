//! The tab «Plugins» of a project, for its admins: which plugins of the
//! organization it uses (E11-3, D80).

use crate::app::Ticket;
use crate::gateway::{Failure, ProjectPlugin};
use crate::screens::account::Loadable;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectPluginsTab {
    pub(crate) state: Loadable<Vec<ProjectPlugin>>,
    pub(crate) loading: Option<Ticket>,
    /// The change on its way, one at a time: each answer brings them all.
    pub(crate) saving: Option<(Ticket, ProjectPlugin)>,
    /// The last change, if it was not saved, and why.
    pub(crate) failed: Option<(ProjectPlugin, Failure)>,
}

impl ProjectPluginsTab {
    pub fn state(&self) -> &Loadable<Vec<ProjectPlugin>> {
        &self.state
    }

    /// As the server has them, in the order of the catalogue.
    pub fn list(&self) -> &[ProjectPlugin] {
        self.state.loaded().map_or(&[], Vec::as_slice)
    }

    /// What its switch shows: the change on its way counts already.
    pub fn is_on(&self, id: &str) -> bool {
        match &self.saving {
            Some((_, change)) if change.id == id => change.on,
            _ => self.list().iter().any(|one| one.id == id && one.on),
        }
    }

    /// Whether the server has it on, with no change of it on its way.
    pub(crate) fn is_saved_on(&self, id: &str) -> bool {
        let saving = matches!(&self.saving, Some((_, change)) if change.id == id);
        !saving && self.list().iter().any(|one| one.id == id && one.on)
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn failure(&self, id: &str) -> Option<Failure> {
        self.failed
            .as_ref()
            .filter(|(change, _)| change.id == id)
            .map(|(_, failure)| *failure)
    }
}
