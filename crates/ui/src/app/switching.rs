//! Switching from one organization to another (E18-3, D106).

use super::{App, Command, Route, Session};
use crate::gateway::{MyOrganization, OrganizationId};

impl Session {
    /// Those the person may work in, by name as the server gives them; the
    /// one open is [`Session::organization`].
    pub fn organizations(&self) -> Vec<&MyOrganization> {
        let mut all: Vec<_> = self.others.iter().chain([&self.organization]).collect();
        all.sort_by(|a, b| (&a.name, &a.id.0).cmp(&(&b.name, &b.id.0)));
        all
    }

    /// Works in `organization` from now on; the one before stays among the
    /// others.
    pub(super) fn move_to(&mut self, organization: MyOrganization) {
        self.others.retain(|other| other.id != organization.id);
        let before = std::mem::replace(&mut self.organization, organization);
        if before.id != self.organization.id {
            self.others.push(before);
        }
    }
}

/// The one of `mine` to work in, and the others: the `last` one, while the
/// person can work in it, or else the first by name.
pub(super) fn working_in(
    mine: &[MyOrganization],
    last: Option<&OrganizationId>,
) -> Option<(MyOrganization, Vec<MyOrganization>)> {
    let mut works: Vec<_> = mine.iter().filter(|one| !one.expelled).cloned().collect();
    if works.is_empty() {
        return None;
    }
    let opened = works.iter().position(|one| Some(&one.id) == last);
    Some((works.remove(opened.unwrap_or(0)), works))
}

impl App {
    /// Opens another organization of the person, on «Mis proyectos». The one
    /// open already, or one that is not theirs, changes nothing.
    pub(super) fn switch_organization(&mut self, id: &OrganizationId) -> Vec<Command> {
        let Some(mut session) = self.session.clone() else {
            return Vec::new();
        };
        let Some(chosen) = session.others.iter().find(|other| other.id == *id) else {
            return Vec::new();
        };
        let chosen = chosen.clone();
        session.move_to(chosen);
        self.route = Route::Projects;
        self.open_session(session)
    }
}
