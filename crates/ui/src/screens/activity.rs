//! The tab «Actividad» of a project (E10-2, D96): what happened in it, the
//! newest first, a page at a time.

use crate::app::Ticket;
use crate::gateway::ActivityEntry;
use crate::screens::account::Loadable;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityTab {
    pub(crate) entries: Loadable<Vec<ActivityEntry>>,
    pub(crate) loading: Option<Ticket>,
    /// The cursor of the next page, if more follow.
    pub(crate) next: Option<String>,
    pub(crate) more: Option<Ticket>,
    pub(crate) notice: Option<ActivityNotice>,
}

/// What could not be read, with the entries read before still there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityNotice {
    /// What happened since: the ones shown may not be the newest.
    Stale,
    /// The next page.
    MoreFailed,
}

impl Default for ActivityTab {
    fn default() -> Self {
        Self {
            entries: Loadable::Loading,
            loading: None,
            next: None,
            more: None,
            notice: None,
        }
    }
}

impl ActivityTab {
    pub fn entries(&self) -> &Loadable<Vec<ActivityEntry>> {
        &self.entries
    }

    pub fn has_more(&self) -> bool {
        self.next.is_some()
    }

    pub fn is_loading_more(&self) -> bool {
        self.more.is_some()
    }

    pub fn notice(&self) -> Option<ActivityNotice> {
        self.notice
    }
}
