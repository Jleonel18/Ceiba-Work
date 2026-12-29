//! The sprints tab and create/edit dialog (E6-1).

use super::{App, Command, Screen, Ticket};
use crate::gateway::{Failure, GatewayError, NewSprint, Sprint, SprintEdit, SprintState};
use crate::screens::account::Loadable;
use crate::screens::board::ActiveSprint;
use crate::screens::project::ProjectView;
use crate::screens::sprints::{
    SprintCloseConfirmation, SprintForm, SprintFormError, SprintFormNotice,
    SprintStartConfirmation, SprintStartNotice,
};

impl App {
    pub(super) fn load_sprints(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        page.sprints_loading = Some(ticket);
        vec![Command::LoadSprints(ticket, organization, project)]
    }

    pub(super) fn sprints_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<Sprint>, GatewayError>,
    ) -> Vec<Command> {
        let current = self
            .project_page_mut()
            .is_some_and(|page| page.sprints_loading == Some(ticket));
        if !current {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Err(error) = &answer {
            match error.code() {
                Some("project_not_found") => {
                    self.screen = Screen::Project(ProjectView::NotFound);
                    return Vec::new();
                }
                Some("not_allowed") => {
                    // If the role turns out unchanged the page stays, so the
                    // list must be retryable rather than wait for this answer.
                    if let Some(page) = self.project_page_mut() {
                        page.sprints_loading = None;
                        page.sprints = Loadable::Failed;
                    }
                    return self.refresh_project();
                }
                _ => {}
            }
        }
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        page.sprints_loading = None;
        let read = answer.is_ok();
        // A list already shown stays when reading it again fails, as the
        // issues of the board do: the names of the sprints and the board's
        // filter keep working (E6-2, D55).
        match answer {
            Ok(sprints) => page.sprints = Loadable::Loaded(sprints),
            Err(_) if matches!(page.sprints, Loadable::Loaded(_)) => {}
            Err(_) => page.sprints = Loadable::Failed,
        }
        // The board shows the issues of an active sprint (E6-2, D55). A
        // failed read keeps those the board knew.
        let mut newly_closed = Vec::new();
        if let (true, Loadable::Loaded(sprints)) = (read, &page.sprints) {
            page.board.active_sprints = sprints
                .iter()
                .filter(|sprint| sprint.state == SprintState::Active)
                .map(|sprint| ActiveSprint {
                    id: sprint.id.clone(),
                    name: sprint.name.clone(),
                })
                .collect();
            // The board leaves out the issues of the closed sprints (D58).
            let open = sprints
                .iter()
                .filter(|sprint| sprint.state != SprintState::Closed)
                .map(|sprint| sprint.id.clone())
                .collect();
            newly_closed = page.board.sprints_read(ticket, open);
            // The dialog of the board mode goes by this list from now on.
            if let Some(changing) = page.board.changing_mode.as_mut() {
                changing.refused = false;
            }
        }
        if let (Some(form), Loadable::Loaded(sprints)) = (page.sprint_form.as_mut(), &page.sprints)
            && form.notice == Some(SprintFormNotice::ChangedMeanwhile)
            && let Some(sprint_id) = form.sprint_id.as_deref()
        {
            if let Some(now) = sprints.iter().find(|sprint| sprint.id == sprint_id) {
                form.reconcile(now);
            } else {
                // The sprint is gone.
                form.notice = Some(SprintFormNotice::Failed(Failure::NotFound));
            }
        }
        // A sprint closed meanwhile, here or elsewhere, whose unfinished
        // issues the board still has in it: they are left out until the
        // server moves them, so the issues are read again until it has (D56,
        // D58). A wait already on its way goes on.
        if page.board.released.is_none()
            && let Some(sprint) = newly_closed
                .into_iter()
                .find(|sprint| page.board.awaits_release(sprint))
        {
            page.board.released = Some((sprint, 0));
            if page.board.issues_loading.is_none() && page.board.release_wait.is_none() {
                return self.load_issues();
            }
        }
        Vec::new()
    }

    pub(super) fn open_new_sprint(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.manages_planning()
            || page.sprint_form.is_some()
            || page.sprint_start.is_some()
            || page.sprint_close.is_some()
        {
            return Vec::new();
        }
        let Loadable::Loaded(sprints) = &page.sprints else {
            return Vec::new();
        };
        let name = suggested_name(&page.project.key, sprints);
        page.sprint_notice = None;
        page.sprint_form = Some(SprintForm::create(name));
        Vec::new()
    }

    pub(super) fn open_edit_sprint(&mut self, sprint_id: &str) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.manages_planning()
            || page.sprint_form.is_some()
            || page.sprint_start.is_some()
            || page.sprint_close.is_some()
        {
            return Vec::new();
        }
        let Some(sprint) = page
            .sprints
            .loaded()
            .and_then(|sprints| sprints.iter().find(|sprint| sprint.id == sprint_id))
        else {
            return Vec::new();
        };
        page.sprint_notice = None;
        page.sprint_form = Some(SprintForm::edit(sprint));
        Vec::new()
    }

    pub(super) fn open_start_sprint(&mut self, sprint_id: &str) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.can_start_sprint(sprint_id)
            || page.sprint_form.is_some()
            || page.sprint_start.is_some()
            || page.sprint_close.is_some()
        {
            return Vec::new();
        }
        let Some(sprint) = page
            .sprints
            .loaded()
            .and_then(|sprints| sprints.iter().find(|sprint| sprint.id == sprint_id))
        else {
            return Vec::new();
        };
        page.sprint_notice = None;
        page.sprint_start = Some(SprintStartConfirmation::new(sprint));
        Vec::new()
    }

    pub(super) fn close_sprint_start(&mut self) -> Vec<Command> {
        if let Some(page) = self.project_page_mut()
            && !page
                .sprint_start
                .as_ref()
                .is_some_and(SprintStartConfirmation::is_sending)
        {
            page.sprint_start = None;
        }
        Vec::new()
    }

    pub(super) fn start_sprint(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.manages_planning() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let Some(confirmation) = page.sprint_start.as_mut() else {
            return Vec::new();
        };
        if confirmation.is_sending() {
            return Vec::new();
        }
        let sprint = confirmation.sprint.id.clone();
        let revision = confirmation.sprint.revision;
        confirmation.pending = Some(ticket);
        page.sprint_notice = None;
        self.sent_sprint_starts.push((ticket, project.clone()));
        vec![Command::StartSprint(
            ticket,
            organization,
            project,
            sprint,
            revision,
        )]
    }

    // Closing the active sprint (E6-3, D56)

    pub(super) fn open_close_sprint(&mut self, sprint_id: &str) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.can_close_sprint(sprint_id)
            || page.sprint_form.is_some()
            || page.sprint_start.is_some()
            || page.sprint_close.is_some()
        {
            return Vec::new();
        }
        let Some(sprint) = page
            .sprints
            .loaded()
            .and_then(|sprints| sprints.iter().find(|sprint| sprint.id == sprint_id))
        else {
            return Vec::new();
        };
        page.sprint_notice = None;
        page.sprint_close = Some(SprintCloseConfirmation::new(sprint));
        Vec::new()
    }

    pub(super) fn choose_close_destination(&mut self, move_to: Option<String>) -> Vec<Command> {
        if let Some(page) = self.project_page_mut() {
            let offered = move_to.as_deref().is_none_or(|chosen| {
                page.close_destinations()
                    .iter()
                    .any(|sprint| sprint.id == chosen)
            });
            if let Some(confirmation) = page.sprint_close.as_mut()
                && !confirmation.is_sending()
                && offered
            {
                confirmation.move_to = move_to;
            }
        }
        Vec::new()
    }

    pub(super) fn cancel_close_sprint(&mut self) -> Vec<Command> {
        if let Some(page) = self.project_page_mut()
            && !page
                .sprint_close
                .as_ref()
                .is_some_and(SprintCloseConfirmation::is_sending)
        {
            page.sprint_close = None;
        }
        Vec::new()
    }

    /// Sends the close once, with the revision listed; never again by
    /// itself.
    pub(super) fn close_sprint(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.manages_planning() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let Some(confirmation) = page.sprint_close.as_mut() else {
            return Vec::new();
        };
        if confirmation.is_sending() {
            return Vec::new();
        }
        let sprint = confirmation.sprint.id.clone();
        let revision = confirmation.sprint.revision;
        let move_to = confirmation.move_to.clone();
        confirmation.pending = Some(ticket);
        page.sprint_notice = None;
        self.sent_sprint_closes.push((ticket, project.clone()));
        vec![Command::CloseSprint(
            ticket,
            organization,
            project,
            sprint,
            revision,
            move_to,
        )]
    }

    pub(super) fn sprint_closed(
        &mut self,
        ticket: Ticket,
        answer: Result<Sprint, GatewayError>,
    ) -> Vec<Command> {
        let sent = self
            .sent_sprint_closes
            .iter()
            .position(|(asked, _)| *asked == ticket)
            .map(|index| self.sent_sprint_closes.remove(index).1);
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let owned = self
            .project_page_mut()
            .and_then(|page| page.sprint_close.as_ref())
            .is_some_and(|confirmation| confirmation.pending == Some(ticket));
        if !owned {
            return match sent {
                Some(project)
                    if answer.is_ok()
                        || answer.as_ref().is_err_and(GatewayError::outcome_unknown) =>
                {
                    self.reload_sprints_if_open(&project, ticket)
                }
                _ => Vec::new(),
            };
        }
        let closed_sprint = self
            .project_page_mut()
            .and_then(|page| page.sprint_close.take())
            .map(|confirmation| confirmation.sprint.id.clone());
        // Closed, or maybe closed: the server did not answer. The wait ends
        // by itself if no issue is left in it (D56).
        let may_be_closed = answer
            .as_ref()
            .err()
            .is_none_or(GatewayError::outcome_unknown);
        if may_be_closed
            && let (Some(sprint), Some(page)) = (closed_sprint, self.project_page_mut())
        {
            page.board.released = Some((sprint, 0));
        }
        let notice = match &answer {
            Ok(_) => None,
            Err(error) if error.outcome_unknown() => Some(SprintStartNotice::Unreachable),
            Err(error) => match error.code() {
                Some("not_allowed") => return self.refresh_project(),
                Some("project_not_found") => {
                    self.screen = Screen::Project(ProjectView::NotFound);
                    return Vec::new();
                }
                Some("sprint_not_active") => Some(SprintStartNotice::NotActive),
                Some("sprint_closed") => Some(SprintStartNotice::AlreadyClosed),
                Some("changed_meanwhile") => Some(SprintStartNotice::ChangedMeanwhile),
                Some("destination_not_planned") => Some(SprintStartNotice::DestinationNotPlanned),
                Some(_) | None => Some(SprintStartNotice::Failed(error.failure())),
            },
        };
        if let Some(page) = self.project_page_mut() {
            page.sprint_notice = notice;
        }
        // The sprints are read again, and the issues too: the unfinished
        // ones of the closed sprint went elsewhere (D56).
        let mut commands = self.load_sprints();
        if answer.is_ok() || notice == Some(SprintStartNotice::Unreachable) {
            commands.extend(self.reload_loaded_issues());
        }
        commands
    }

    /// Reads the issues of the board again, if they were read before.
    pub(super) fn reload_loaded_issues(&mut self) -> Vec<Command> {
        let loaded = self
            .project_page_mut()
            .is_some_and(|page| matches!(page.board.issues, Loadable::Loaded(_)));
        if loaded {
            self.load_issues()
        } else {
            Vec::new()
        }
    }

    pub(super) fn edit_sprint_form(&mut self, edit: impl FnOnce(&mut SprintForm)) -> Vec<Command> {
        if let Some(form) = self
            .project_page_mut()
            .and_then(|page| page.sprint_form.as_mut())
            && !form.is_sending()
        {
            edit(form);
        }
        Vec::new()
    }

    pub(super) fn close_sprint_dialog(&mut self) -> Vec<Command> {
        if let Some(page) = self.project_page_mut()
            && !page
                .sprint_form
                .as_ref()
                .is_some_and(SprintForm::is_sending)
        {
            page.sprint_form = None;
        }
        Vec::new()
    }

    pub(super) fn submit_sprint(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.manages_planning() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let Some(form) = page.sprint_form.as_mut() else {
            return Vec::new();
        };
        if form.is_sending() {
            return Vec::new();
        }
        form.pending = Some(ticket);
        form.error = None;
        form.notice = None;
        let goal = (!form.goal.trim().is_empty()).then(|| form.goal.clone());
        let start_date = (!form.start_date.trim().is_empty()).then(|| form.start_date.clone());
        let end_date = (!form.end_date.trim().is_empty()).then(|| form.end_date.clone());
        let command = match form.sprint_id.as_deref() {
            Some(sprint) => Command::EditSprint(
                ticket,
                organization,
                project.clone(),
                sprint.to_owned(),
                SprintEdit {
                    revision: form.revision,
                    name: form.name.clone(),
                    goal,
                    start_date,
                    end_date,
                },
            ),
            None => Command::CreateSprint(
                ticket,
                organization,
                project.clone(),
                NewSprint {
                    name: form.name.clone(),
                    goal,
                    start_date,
                    end_date,
                },
            ),
        };
        self.sent_sprints.push((ticket, project));
        vec![command]
    }

    pub(super) fn sprint_created(
        &mut self,
        ticket: Ticket,
        answer: Result<Sprint, GatewayError>,
    ) -> Vec<Command> {
        self.sprint_saved(ticket, answer)
    }

    pub(super) fn sprint_edited(
        &mut self,
        ticket: Ticket,
        answer: Result<Sprint, GatewayError>,
    ) -> Vec<Command> {
        self.sprint_saved(ticket, answer)
    }

    pub(super) fn sprint_started(
        &mut self,
        ticket: Ticket,
        answer: Result<Sprint, GatewayError>,
    ) -> Vec<Command> {
        let sent = self
            .sent_sprint_starts
            .iter()
            .position(|(asked, _)| *asked == ticket)
            .map(|index| self.sent_sprint_starts.remove(index).1);
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let owned = self
            .project_page_mut()
            .and_then(|page| page.sprint_start.as_ref())
            .is_some_and(|confirmation| confirmation.pending == Some(ticket));
        if !owned {
            return match sent {
                Some(project)
                    if answer.is_ok()
                        || answer.as_ref().is_err_and(GatewayError::outcome_unknown) =>
                {
                    self.reload_sprints_if_open(&project, ticket)
                }
                _ => Vec::new(),
            };
        }
        match answer {
            Ok(_) => {
                if let Some(page) = self.project_page_mut() {
                    page.sprint_start = None;
                    page.sprint_notice = None;
                }
                self.load_sprints()
            }
            Err(error) if error.outcome_unknown() => {
                if let Some(page) = self.project_page_mut() {
                    page.sprint_start = None;
                    page.sprint_notice = Some(SprintStartNotice::Unreachable);
                }
                self.load_sprints()
            }
            Err(error) => self.sprint_start_rejected(error),
        }
    }

    fn sprint_start_rejected(&mut self, error: GatewayError) -> Vec<Command> {
        if let Some(page) = self.project_page_mut() {
            page.sprint_start = None;
        }
        match error.code() {
            Some("sprint_dates_required") => {
                self.set_sprint_start_notice(SprintStartNotice::DatesRequired);
                self.load_sprints()
            }
            // The board became continuous meanwhile (E5-3, D100).
            Some("board_without_sprints") => {
                self.set_sprint_start_notice(SprintStartNotice::BoardWithoutSprints);
                let mut commands = self.load_sprints();
                commands.extend(self.read_board_mode_again());
                commands
            }
            Some("another_sprint_active") => {
                self.set_sprint_start_notice(SprintStartNotice::AnotherSprintActive);
                self.load_sprints()
            }
            Some("sprint_already_active") => {
                self.set_sprint_start_notice(SprintStartNotice::AlreadyActive);
                self.load_sprints()
            }
            Some("changed_meanwhile") => {
                self.set_sprint_start_notice(SprintStartNotice::ChangedMeanwhile);
                self.load_sprints()
            }
            Some("sprint_closed") => {
                self.set_sprint_start_notice(SprintStartNotice::Closed);
                self.load_sprints()
            }
            Some("not_allowed") => self.refresh_project(),
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Some("sprint_not_found") => {
                self.set_sprint_start_notice(SprintStartNotice::Failed(error.failure()));
                self.load_sprints()
            }
            Some(_) | None => {
                self.set_sprint_start_notice(SprintStartNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }

    fn set_sprint_start_notice(&mut self, notice: SprintStartNotice) {
        if let Some(page) = self.project_page_mut() {
            page.sprint_notice = Some(notice);
        }
    }

    fn sprint_saved(
        &mut self,
        ticket: Ticket,
        answer: Result<Sprint, GatewayError>,
    ) -> Vec<Command> {
        let sent = self
            .sent_sprints
            .iter()
            .position(|(asked, _)| *asked == ticket)
            .map(|index| self.sent_sprints.remove(index).1);
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let owned = self
            .project_page_mut()
            .and_then(|page| page.sprint_form.as_ref())
            .is_some_and(|form| form.pending == Some(ticket));
        if !owned {
            return match sent {
                Some(project)
                    if answer.is_ok()
                        || answer.as_ref().is_err_and(GatewayError::outcome_unknown) =>
                {
                    self.reload_sprints_if_open(&project, ticket)
                }
                _ => Vec::new(),
            };
        }
        match answer {
            Ok(_) => {
                if let Some(page) = self.project_page_mut() {
                    page.sprint_form = None;
                }
                self.load_sprints()
            }
            Err(error) if error.outcome_unknown() => {
                if let Some(form) = self
                    .project_page_mut()
                    .and_then(|page| page.sprint_form.as_mut())
                {
                    form.pending = None;
                    form.notice = Some(match error {
                        GatewayError::Unreachable => SprintFormNotice::Unreachable,
                        GatewayError::Code { .. } => SprintFormNotice::Failed(error.failure()),
                    });
                }
                self.load_sprints()
            }
            Err(error) => self.sprint_rejected(error),
        }
    }

    fn sprint_rejected(&mut self, error: GatewayError) -> Vec<Command> {
        let Some(form) = self
            .project_page_mut()
            .and_then(|page| page.sprint_form.as_mut())
        else {
            return Vec::new();
        };
        form.pending = None;
        match error.code() {
            Some(
                "sprint_name_missing"
                | "sprint_name_too_long"
                | "sprint_goal_too_long"
                | "sprint_dates_reversed"
                | "sprint_date_malformed"
                | "sprint_dates_required",
            ) => {
                form.error = SprintFormError::of(error.code());
                Vec::new()
            }
            Some("changed_meanwhile") => {
                form.notice = Some(SprintFormNotice::ChangedMeanwhile);
                self.load_sprints()
            }
            Some("not_allowed") => {
                if let Some(page) = self.project_page_mut() {
                    page.sprint_form = None;
                }
                self.refresh_project()
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Some("sprint_closed") => {
                form.notice = Some(SprintFormNotice::Closed);
                self.load_sprints()
            }
            Some("sprint_not_found") => {
                form.notice = Some(SprintFormNotice::Failed(error.failure()));
                self.load_sprints()
            }
            Some(_) | None => {
                form.notice = Some(SprintFormNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }

    fn reload_sprints_if_open(
        &mut self,
        project: &crate::gateway::ProjectId,
        ticket: Ticket,
    ) -> Vec<Command> {
        if ticket.0 <= self.session_began {
            return Vec::new();
        }
        match self.project_page_mut() {
            Some(page) if page.project.id == *project => self.load_sprints(),
            _ => Vec::new(),
        }
    }
}

/// The name «{KEY} Sprint {n}» a new sprint starts with (E6-1, D52): `n`
/// follows the highest number already in a name of the list, and is never
/// below the number of sprints listed plus one. Counting only the sprints
/// listed would give again the number of one that is still there once an
/// earlier one is closed and leaves the list (E6-3, D56).
pub(crate) fn suggested_name(key: &str, sprints: &[Sprint]) -> String {
    let prefix = format!("{key} Sprint ");
    let highest = sprints
        .iter()
        .filter_map(|sprint| {
            sprint
                .name
                .strip_prefix(&prefix)?
                .trim()
                .parse::<usize>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", highest.max(sprints.len()) + 1)
}

#[cfg(test)]
mod tests {
    use super::suggested_name;
    use crate::gateway::{Sprint, SprintState};

    fn listed(name: &str) -> Sprint {
        Sprint {
            id: name.to_owned(),
            name: name.to_owned(),
            goal: None,
            start_date: None,
            end_date: None,
            state: SprintState::Planned,
            revision: 1,
            created_at: "2026-01-01T00:00:00Z".to_owned(),
            updated_at: "2026-01-01T00:00:00Z".to_owned(),
        }
    }

    #[test]
    fn the_suggested_name_follows_the_highest_number_listed() {
        assert_eq!(suggested_name("PC", &[]), "PC Sprint 1");
        // Sprint 1 was closed and left the list (E6-3, D56).
        assert_eq!(
            suggested_name("PC", &[listed("PC Sprint 2")]),
            "PC Sprint 3"
        );
        // Names of their own count as sprints of the list.
        assert_eq!(
            suggested_name("PC", &[listed("Lanzamiento"), listed("Pruebas")]),
            "PC Sprint 3"
        );
    }
}
