//! The tab «Informes» of a project (E10-1, D97): the burndown of a sprint,
//! the velocity of the last ones and where every issue is.

use crate::app::Ticket;
use crate::gateway::{Reports, Work};
use crate::screens::account::Loadable;

/// What the burndown and the velocity are counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Measure {
    #[default]
    Points,
    Issues,
}

impl Measure {
    pub fn of(self, work: Work) -> u32 {
        match self {
            Self::Points => work.points,
            Self::Issues => work.issues,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportsTab {
    pub(crate) shown: Loadable<Reports>,
    pub(crate) loading: Option<Ticket>,
    /// The sprint whose burndown was asked for, by its identifier.
    pub(crate) sprint: Option<String>,
    pub(crate) measure: Option<Measure>,
    pub(crate) stale: bool,
}

impl Default for ReportsTab {
    fn default() -> Self {
        Self {
            shown: Loadable::Loading,
            loading: None,
            sprint: None,
            measure: None,
            stale: false,
        }
    }
}

impl ReportsTab {
    pub fn shown(&self) -> &Loadable<Reports> {
        &self.shown
    }

    /// They are being read: the ones shown may change.
    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// The last reading failed: the ones shown are from before it.
    pub fn is_stale(&self) -> bool {
        self.stale
    }

    /// The sprint chosen: the one on its way, or the one shown.
    pub fn selected_sprint(&self) -> Option<&str> {
        let shown = self
            .shown
            .loaded()
            .and_then(|reports| reports.burndown.as_ref())
            .map(|burndown| burndown.sprint.id.as_str());
        match &self.sprint {
            Some(sprint) if self.loading.is_some() => Some(sprint),
            _ => shown,
        }
    }

    /// The one chosen; before that, points, unless no sprint has any.
    pub fn measure(&self) -> Measure {
        self.measure.unwrap_or_else(|| {
            let estimated = self.shown.loaded().is_none_or(|reports| {
                let burndown = reports.burndown.iter().flat_map(|one| &one.steps);
                let velocity = reports.velocity.iter();
                burndown
                    .map(|step| step.left)
                    .chain(velocity.flat_map(|sprint| [sprint.committed, sprint.completed]))
                    .any(|work| work.points > 0)
            });
            if estimated {
                Measure::Points
            } else {
                Measure::Issues
            }
        })
    }

    /// What the sprints shown finished, on average. None without any.
    pub fn average_velocity(&self) -> Option<f64> {
        let velocity = &self.shown.loaded()?.velocity;
        let count = u32::try_from(velocity.len())
            .ok()
            .filter(|&count| count > 0)?;
        let measure = self.measure();
        let total: f64 = velocity
            .iter()
            .map(|sprint| f64::from(measure.of(sprint.completed)))
            .sum();
        Some(total / f64::from(count))
    }
}
