//! Switching from one organization to another (E18-3, D106).

use super::{App, Command, Route, Screen, Session, Ticket};
use crate::gateway::{GatewayError, Me, MyOrganization, OrganizationId, ProjectId};
use crate::screens::project::ProjectView;

/// How the person stopped being in an organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepartureKind {
    Expelled,
    /// On their own (E18-9).
    Left,
}

/// An organization the person is no longer in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    pub organization: String,
    pub kind: DepartureKind,
}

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
        let Some(session) = self.session_in(id) else {
            return Vec::new();
        };
        self.route = Route::Projects;
        self.open_session(session)
    }

    /// Looks for the project of the address in the person's other
    /// organizations; it keeps loading meanwhile. `None` without others.
    pub(super) fn find_elsewhere(&mut self, project: &ProjectId) -> Option<Command> {
        let others = &self.session.as_ref()?.others;
        if others.is_empty() {
            return None;
        }
        let others = others.iter().map(|other| other.id.clone()).collect();
        let ticket = self.ticket();
        self.opening = Some(ticket);
        Some(Command::FindProject(ticket, others, project.clone()))
    }

    /// Opens the organization that has the project, on the same page of it
    /// and with the issue of the address, if it had one.
    pub(super) fn project_found(
        &mut self,
        ticket: Ticket,
        answer: Result<Option<OrganizationId>, GatewayError>,
    ) -> Vec<Command> {
        if self.opening != Some(ticket) {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Screen::Project(ProjectView::Loading(project)) = &self.screen else {
            return Vec::new();
        };
        let project = project.clone();
        self.opening = None;
        let view = match answer {
            Ok(found) => {
                if let Some(session) = found.and_then(|id| self.session_in(&id)) {
                    let issue = self.issue_to_open.take();
                    let commands = self.open_session(session);
                    self.issue_to_open = issue;
                    return commands;
                }
                ProjectView::NotFound
            }
            Err(_) => ProjectView::Failed(project),
        };
        self.screen = Screen::Project(view);
        Vec::new()
    }

    /// The session, working in another of the person's organizations.
    fn session_in(&self, id: &OrganizationId) -> Option<Session> {
        let mut session = self.session.clone()?;
        let chosen = session.others.iter().find(|other| other.id == *id)?.clone();
        session.move_to(chosen);
        Some(session)
    }

    /// The organization that was open and where the person no longer is.
    pub fn no_longer_in(&self) -> Option<&Departure> {
        self.no_longer_in.as_ref()
    }

    pub(super) fn refresh_me(&mut self) -> Vec<Command> {
        // Being asked who is signed in, that answer brings them too.
        if self.session.is_none() || self.is_local() || self.loading_me.is_some() {
            return Vec::new();
        }
        let ticket = self.ticket();
        self.refreshing_me = Some(ticket);
        vec![Command::RefreshMe(ticket)]
    }

    /// Brings the menu up to date without touching the page, unless the
    /// person is no longer in the organization open.
    pub(super) fn me_refreshed(
        &mut self,
        ticket: Ticket,
        answer: Result<Me, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.refreshing_me != Some(ticket) {
            return Vec::new();
        }
        self.refreshing_me = None;
        // What is shown stays; the next time may answer.
        let (Ok(me), Some(session)) = (answer, &mut self.session) else {
            self.still_in_the_organization();
            return Vec::new();
        };
        if me.account_id != session.account_id {
            // Another tab signed in as someone else: the cookie is theirs.
            return vec![self.load_me(false)];
        }
        self.may_found = me.may_found_organizations;
        let open = session.organization.id.clone();
        let mine = me.organizations;
        if let Some((now, others)) = working_in(&mine, Some(&open))
            && now.id == open
        {
            session.others = others;
            session.organization.name.clone_from(&now.name);
            let same_role = session.organization.role == now.role;
            self.current_name_known(&now.name);
            self.still_in_the_organization();
            let mut commands = self.start_unread();
            if !same_role {
                commands.extend(self.follow_own_role(now.role));
            }
            return commands;
        }
        let departure = Departure {
            organization: session.organization.name.clone(),
            // Whoever is expelled is still told of it; whoever left is not in
            // the list any more.
            kind: if mine.iter().any(|one| one.id == open) {
                DepartureKind::Expelled
            } else {
                DepartureKind::Left
            },
        };
        let next = working_in(&mine, None);
        self.leave_the_open_one(departure, next)
    }

    /// The person is no longer in the organization open: the next one opens
    /// with a notice, or, without any, the screen to enter another.
    pub(super) fn leave_the_open_one(
        &mut self,
        departure: Departure,
        next: Option<(MyOrganization, Vec<MyOrganization>)>,
    ) -> Vec<Command> {
        let (Some(session), Some((organization, others))) = (&self.session, next) else {
            self.session = None;
            self.close_organization_windows();
            self.opening = None;
            self.screen = Screen::NotInOrganization {
                departure: Some(departure),
            };
            return Vec::new();
        };
        let session = Session {
            organization,
            others,
            ..session.clone()
        };
        self.route = Route::Projects;
        let commands = self.open_session(session);
        self.no_longer_in = Some(departure);
        commands
    }
}
