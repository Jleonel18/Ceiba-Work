//! The tab of the versions (E7-1, D84): reading them, creating and editing
//! one, and releasing it.

use super::{App, Command, Screen, Ticket};
use crate::gateway::{Failure, GatewayError, ProjectId, Version, VersionDraft, VersionState};
use crate::screens::account::Loadable;
use crate::screens::board::BoardNotice;
use crate::screens::organization::CopyTarget;
use crate::screens::project::ProjectView;
use crate::screens::release_notes::{NotesView, OpenNotes};
use crate::screens::versions::{
    VersionForm, VersionFormError, VersionNotice, VersionReleasing, Versions,
};

impl App {
    fn versions_mut(&mut self) -> Option<&mut Versions> {
        self.project_page_mut().map(|page| &mut page.versions)
    }

    /// The versions, to manage them: only for whoever may, with no dialog
    /// open already.
    fn versions_to_manage(&mut self) -> Option<&mut Versions> {
        self.project_page_mut()
            .filter(|page| page.manages_planning())
            .map(|page| &mut page.versions)
            .filter(|versions| !versions.has_dialog())
    }

    pub(super) fn load_versions(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        page.versions.loading = Some(ticket);
        vec![Command::LoadVersions(ticket, organization, project)]
    }

    pub(super) fn versions_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<Version>, GatewayError>,
    ) -> Vec<Command> {
        if self
            .versions_mut()
            .is_none_or(|versions| versions.loading != Some(ticket))
        {
            return Vec::new();
        }
        if let Err(error) = &answer {
            if self.ended(ticket, error) {
                return Vec::new();
            }
            if error.code() == Some("project_not_found") {
                self.screen = Screen::Project(ProjectView::NotFound);
                return Vec::new();
            }
        }
        let Some(versions) = self.versions_mut() else {
            return Vec::new();
        };
        versions.loading = None;
        match answer {
            Ok(list) => versions.list = Loadable::Loaded(list),
            Err(error) => {
                // A list already shown stays, as the sprints do (D55).
                if !matches!(versions.list, Loadable::Loaded(_)) {
                    versions.list = Loadable::Failed;
                }
                if error.code() == Some("not_allowed") {
                    return self.refresh_project();
                }
                return Vec::new();
            }
        }
        // Only a dialog told that the version changed moves to the new
        // revision, with what was typed kept.
        if let (Some(form), Loadable::Loaded(list)) = (versions.form.as_mut(), &versions.list)
            && form.notice == Some(VersionNotice::ChangedMeanwhile)
            && let Some(id) = form.opened.as_ref().map(|version| version.id.clone())
        {
            match list.iter().find(|version| version.id == id) {
                Some(now) => form.reconcile(now),
                None => form.notice = Some(VersionNotice::Failed(Failure::NotFound)),
            }
        }
        Vec::new()
    }

    pub(super) fn open_new_version(&mut self) -> Vec<Command> {
        if let Some(versions) = self.versions_to_manage()
            && versions.list.loaded().is_some()
        {
            versions.notice = None;
            versions.form = Some(VersionForm::create());
        }
        Vec::new()
    }

    /// Opens the dialog of an unreleased version: a released one is final.
    pub(super) fn open_edit_version(&mut self, id: &str) -> Vec<Command> {
        if let Some(versions) = self.versions_to_manage()
            && let Some(form) = versions
                .find(id)
                .filter(|version| version.state == VersionState::Unreleased)
                .map(VersionForm::edit)
        {
            versions.notice = None;
            versions.form = Some(form);
        }
        Vec::new()
    }

    /// Changes the dialog while nothing is on its way.
    pub(super) fn edit_version_form(
        &mut self,
        edit: impl FnOnce(&mut VersionForm),
    ) -> Vec<Command> {
        if let Some(form) = self
            .versions_mut()
            .and_then(|versions| versions.form.as_mut())
            .filter(|form| !form.is_sending())
        {
            form.error = None;
            edit(form);
        }
        Vec::new()
    }

    pub(super) fn close_version_dialog(&mut self) -> Vec<Command> {
        if let Some(versions) = self.versions_mut()
            && !versions.form.as_ref().is_some_and(VersionForm::is_sending)
        {
            versions.form = None;
        }
        Vec::new()
    }

    /// Sends the dialog once, from the revision it opened with.
    pub(super) fn submit_version(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self
            .project_page_mut()
            .filter(|page| page.manages_planning())
        else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(form) = page
            .versions
            .form
            .as_mut()
            .filter(|form| !form.is_sending())
        else {
            return Vec::new();
        };
        form.pending = Some(ticket);
        form.error = None;
        form.notice = None;
        let filled = |text: &String| (!text.trim().is_empty()).then(|| text.clone());
        let draft = VersionDraft {
            name: form.name.clone(),
            description: filled(&form.description),
            release_date: filled(&form.release_date),
        };
        let command = match form.opened.as_deref() {
            Some(version) => Command::EditVersion(
                ticket,
                organization,
                project.clone(),
                version.id.clone(),
                version.revision,
                draft,
            ),
            None => Command::CreateVersion(ticket, organization, project.clone(), draft),
        };
        self.sent_versions.push((ticket, project));
        vec![command]
    }

    /// The answer to a version created or edited.
    pub(super) fn version_saved(
        &mut self,
        ticket: Ticket,
        answer: Result<Version, GatewayError>,
    ) -> Vec<Command> {
        let sent = self.sent_version(ticket);
        let Err(error) = answer else {
            if let Some(versions) = self.versions_mut()
                && versions.form.as_ref().and_then(|form| form.pending) == Some(ticket)
            {
                versions.form = None;
            }
            return self.reload_versions_of(sent, ticket);
        };
        if self.ended(ticket, &error) {
            return Vec::new();
        }
        let Some(form) = self
            .versions_mut()
            .and_then(|versions| versions.form.as_mut())
            .filter(|form| form.pending == Some(ticket))
        else {
            return if error.outcome_unknown() {
                self.reload_versions_of(sent, ticket)
            } else {
                Vec::new()
            };
        };
        form.pending = None;
        form.error = VersionFormError::of(error.code());
        if form.error.is_some() {
            return Vec::new();
        }
        let notice = match self.version_refused(&error) {
            Ok(notice) => notice,
            Err(commands) => return commands,
        };
        if let Some(form) = self
            .versions_mut()
            .and_then(|versions| versions.form.as_mut())
        {
            form.notice = Some(notice);
        }
        self.load_versions()
    }

    // Release notes (E7-2, D85)

    /// Opens the notes of a version, for whoever sees it, and reads its
    /// issues again.
    pub(super) fn open_release_notes(&mut self, id: &str) -> Vec<Command> {
        let Some(versions) = self.versions_mut() else {
            return Vec::new();
        };
        if versions.has_dialog() || versions.find(id).is_none() {
            return Vec::new();
        }
        versions.notice = None;
        versions.notes = Some(OpenNotes {
            version: id.to_owned(),
            copied: None,
        });
        self.read_for_notes()
    }

    /// Reads what the notes are made of: the workflow and the issues.
    pub(super) fn read_for_notes(&mut self) -> Vec<Command> {
        let Some(board) = self
            .project_page_mut()
            .filter(|page| page.versions.notes.is_some())
            .map(|page| &mut page.board)
        else {
            return Vec::new();
        };
        // A board that gave up waiting for its workflow (D39) tries again.
        if board.notice == Some(BoardNotice::Preparing { gave_up: true }) {
            board.attempts = 0;
            board.notice = Some(BoardNotice::Preparing { gave_up: false });
        }
        // A read now could bring back what a change on its way changes
        // (D42), which answers with the workflow.
        let mut commands = if board.is_busy() {
            Vec::new()
        } else {
            self.load_workflow()
        };
        commands.extend(self.load_issues());
        commands
    }

    pub(super) fn close_release_notes(&mut self) -> Vec<Command> {
        if let Some(versions) = self.versions_mut() {
            versions.notes = None;
        }
        Vec::new()
    }

    /// Copies the notes as the page wrote them, unless they are empty.
    pub(super) fn copy_release_notes(&mut self, text: String) -> Vec<Command> {
        let ready = self
            .project_page_mut()
            .and_then(|page| page.release_notes())
            .is_some_and(|view| matches!(view, NotesView::Ready(notes) if !notes.is_empty()));
        if ready {
            vec![Command::Copy(CopyTarget::ReleaseNotes, text)]
        } else {
            Vec::new()
        }
    }

    pub(super) fn release_notes_copied(&mut self, text: String, reached: bool) -> Vec<Command> {
        if let Some(notes) = self
            .versions_mut()
            .and_then(|versions| versions.notes.as_mut())
        {
            notes.copied = Some((text, reached));
        }
        Vec::new()
    }

    // Releasing

    pub(super) fn open_release_version(&mut self, id: &str) -> Vec<Command> {
        if let Some(versions) = self.versions_to_manage()
            && let Some(releasing) = versions
                .find(id)
                .filter(|version| version.state == VersionState::Unreleased)
                .map(VersionReleasing::new)
        {
            versions.notice = None;
            versions.releasing = Some(releasing);
            // The rules may have changed since the page was opened, and then
            // it has to ask where the open issues go (E2-6, D86).
            if self
                .project_page_mut()
                .is_some_and(|page| !page.asks_release_destination())
            {
                return self.refresh_project();
            }
        }
        Vec::new()
    }

    pub(super) fn choose_release_destination(&mut self, move_to: Option<String>) -> Vec<Command> {
        if let Some(versions) = self.versions_mut() {
            let offered = move_to.as_deref().is_none_or(|chosen| {
                versions
                    .destinations()
                    .iter()
                    .any(|version| version.id == chosen)
            });
            if let Some(releasing) = versions.releasing.as_mut()
                && !releasing.is_sending()
                && offered
            {
                releasing.move_to = move_to;
            }
        }
        Vec::new()
    }

    pub(super) fn cancel_release_version(&mut self) -> Vec<Command> {
        if let Some(versions) = self.versions_mut()
            && !versions
                .releasing
                .as_ref()
                .is_some_and(VersionReleasing::is_sending)
        {
            versions.releasing = None;
        }
        Vec::new()
    }

    /// Sends the release once, with the revision listed; never again by
    /// itself.
    pub(super) fn release_version(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self
            .project_page_mut()
            .filter(|page| page.manages_planning())
        else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(releasing) = page
            .versions
            .releasing
            .as_mut()
            .filter(|releasing| !releasing.is_sending())
        else {
            return Vec::new();
        };
        releasing.pending = Some(ticket);
        let command = Command::ReleaseVersion(
            ticket,
            organization,
            project.clone(),
            releasing.version.id.clone(),
            releasing.version.revision,
            releasing.move_to.clone(),
        );
        self.sent_versions.push((ticket, project));
        vec![command]
    }

    pub(super) fn version_released(
        &mut self,
        ticket: Ticket,
        answer: Result<Version, GatewayError>,
    ) -> Vec<Command> {
        let sent = self.sent_version(ticket);
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        // Released, by this answer, by one that got lost or by someone else.
        let may_be_released = answer.as_ref().err().is_none_or(|error| {
            error.outcome_unknown() || error.code() == Some("version_released")
        });
        let Some(releasing) = self.versions_mut().and_then(|versions| {
            versions
                .releasing
                .take_if(|releasing| releasing.pending == Some(ticket))
        }) else {
            // Sent from a page that is gone.
            return if may_be_released {
                self.reload_versions_of(sent, ticket)
            } else {
                Vec::new()
            };
        };
        let notice = match &answer {
            Ok(_) => None,
            Err(error) => match self.version_refused(error) {
                Ok(notice) => Some(notice),
                Err(commands) => return commands,
            },
        };
        if let Some(page) = self.project_page_mut() {
            page.versions.notice = notice;
            // The server moves its open issues an instant later: they are
            // read again until it has, as with a sprint (D56).
            if may_be_released && page.board.released.is_none() {
                page.board.released = Some((releasing.version.id, 0));
            }
        }
        let mut commands = self.load_versions();
        if may_be_released {
            commands.extend(self.reload_loaded_issues());
        }
        // The rules may have changed since the project was read (E2-6).
        if notice == Some(VersionNotice::OpenIssues) {
            commands.extend(self.refresh_project());
        }
        commands
    }

    /// What an answer that refuses a write says, for a page that stays; or
    /// what to do when the page goes.
    fn version_refused(&mut self, error: &GatewayError) -> Result<VersionNotice, Vec<Command>> {
        match error.code() {
            None => Ok(VersionNotice::Unreachable),
            Some("changed_meanwhile") => Ok(VersionNotice::ChangedMeanwhile),
            Some("version_released") => Ok(VersionNotice::AlreadyReleased),
            Some("version_has_open_issues") => Ok(VersionNotice::OpenIssues),
            Some("destination_not_unreleased") => Ok(VersionNotice::DestinationNotUnreleased),
            Some("not_allowed") => {
                if let Some(versions) = self.versions_mut() {
                    versions.form = None;
                }
                Err(self.refresh_project())
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Err(Vec::new())
            }
            Some(_) => Ok(VersionNotice::Failed(error.failure())),
        }
    }

    /// The project a write was sent for, which is no longer on its way.
    fn sent_version(&mut self, ticket: Ticket) -> Option<ProjectId> {
        self.sent_versions
            .iter()
            .position(|(sent, _)| *sent == ticket)
            .map(|index| self.sent_versions.remove(index).1)
    }

    /// Reads the versions again if the project a write was sent for is the
    /// one open, in the same session.
    fn reload_versions_of(&mut self, sent: Option<ProjectId>, ticket: Ticket) -> Vec<Command> {
        if ticket.0 <= self.session_began {
            return Vec::new();
        }
        match (sent, self.project_page_mut()) {
            (Some(sent), Some(page)) if page.project.id == sent => self.load_versions(),
            _ => Vec::new(),
        }
    }
}
