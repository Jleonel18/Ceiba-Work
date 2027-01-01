//! The members of a project and its code (E3-1, E3-2, E3-5; D36).

use super::details::send_form;
use super::{App, Command, Msg, Route, Screen, Ticket};
use crate::gateway::{
    AccountId, GatewayError, OpenedProject, OrganizationMember, ProjectMembership, ProjectRole,
};
use crate::screens::account::Loadable;
use crate::screens::project::{
    Candidate, ProjectDialog, ProjectForm, ProjectMember, ProjectNotice, ProjectPage, ProjectView,
    RulesForm,
};

impl App {
    pub(super) fn project_page_mut(&mut self) -> Option<&mut ProjectPage> {
        match &mut self.screen {
            Screen::Project(ProjectView::Loaded(page)) => Some(page),
            _ => None,
        }
    }

    /// Loads the members (with the names the organization gives them) and,
    /// for the admin of the project, its code.
    pub(super) fn load_project_members(&mut self) -> Vec<Command> {
        // Local mode has one person and no member endpoints (D63): the
        // members of the project are that person, with the role the
        // project gave it.
        if self.is_local() {
            let Some(session) = self.session.as_ref() else {
                return Vec::new();
            };
            let account_id = session.account_id.clone();
            let username = session.username.clone();
            if let Some(page) = self.project_page_mut() {
                let role = page.project.role;
                page.loading = None;
                page.members = Loadable::Loaded(vec![ProjectMember {
                    account_id,
                    username,
                    role,
                }]);
                page.candidates = Vec::new();
            }
            return Vec::new();
        }
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let members = self.ticket();
        let code = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        page.loading = Some(members);
        if page.members == Loadable::Failed {
            page.members = Loadable::Loading;
        }
        let mut commands = vec![Command::LoadProjectMembers(
            members,
            organization.clone(),
            project.clone(),
        )];
        if page.manages() && page.code.is_none() {
            page.code_loading = Some(code);
            commands.push(Command::LoadProjectCode(code, organization, project));
        }
        commands
    }

    pub(super) fn project_members_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<(Vec<ProjectMembership>, Vec<OrganizationMember>), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if page.loading != Some(ticket) {
            return Vec::new();
        }
        page.loading = None;
        let Ok((memberships, people)) = answer else {
            page.members = Loadable::Failed;
            return Vec::new();
        };
        let name = |account: &AccountId| {
            people
                .iter()
                .find(|person| person.account_id == *account)
                .map_or_else(|| account.0.clone(), |person| person.username.clone())
        };
        let mut members: Vec<ProjectMember> = memberships
            .iter()
            .map(|membership| ProjectMember {
                account_id: membership.account_id.clone(),
                username: name(&membership.account_id),
                role: membership.role,
            })
            .collect();
        members.sort_by(|a, b| a.username.cmp(&b.username));
        let mut candidates: Vec<Candidate> = people
            .iter()
            .filter(|person| person.active && person.is_present())
            .filter(|person| {
                !memberships
                    .iter()
                    .any(|membership| membership.account_id == person.account_id)
            })
            .map(|person| Candidate {
                account_id: person.account_id.clone(),
                username: person.username.clone(),
            })
            .collect();
        candidates.sort_by(|a, b| a.username.cmp(&b.username));
        page.members = Loadable::Loaded(members);
        page.candidates = candidates;
        page.people = people
            .into_iter()
            .map(|person| (person.account_id, person.username))
            .collect();
        Vec::new()
    }

    pub(super) fn project_code_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<String, GatewayError>,
    ) -> Vec<Command> {
        if let Some(page) = self.project_page_mut()
            && page.code_loading == Some(ticket)
        {
            page.code_loading = None;
            page.code_failed = answer.is_err();
            if let Ok(code) = answer {
                page.code = Some(code);
            }
        }
        Vec::new()
    }

    pub(super) fn open_project_dialog(&mut self, dialog: ProjectDialog) -> Vec<Command> {
        if let Some(page) = self.project_page_mut()
            && page.dialog.is_none()
            && page.manages()
        {
            page.dialog = Some(dialog);
            page.notice = None;
        }
        Vec::new()
    }

    pub(super) fn open_add_member(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let candidates = page.candidates.clone();
        let chosen = candidates.first().map(|first| first.account_id.clone());
        self.open_project_dialog(ProjectDialog::Add {
            candidates,
            chosen,
            role: ProjectRole::Member,
            pending: None,
        })
    }

    pub(super) fn open_remove_member(&mut self, account_id: AccountId) -> Vec<Command> {
        let username = match self.project_page_mut().map(|page| &page.members) {
            Some(Loadable::Loaded(members)) => members
                .iter()
                .find(|member| member.account_id == account_id)
                .map(|member| member.username.clone()),
            _ => None,
        };
        let Some(username) = username else {
            return Vec::new();
        };
        self.open_project_dialog(ProjectDialog::Remove {
            account_id,
            username,
            pending: None,
        })
    }

    pub(super) fn open_regenerate_project_code(&mut self) -> Vec<Command> {
        self.open_project_dialog(ProjectDialog::RegenerateCode { pending: None })
    }

    pub(super) fn confirm_project_dialog(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let key = page.project.key.clone();
        let Some(dialog) = &mut page.dialog else {
            return Vec::new();
        };
        if dialog.is_sending() {
            return Vec::new();
        }
        match dialog {
            ProjectDialog::Add {
                chosen,
                role,
                pending,
                ..
            } => {
                let Some(account_id) = chosen.clone() else {
                    // Nobody to add: the button only closes it.
                    page.dialog = None;
                    return Vec::new();
                };
                *pending = Some(ticket);
                vec![Command::AddProjectMember(
                    ticket,
                    organization,
                    project,
                    ProjectMembership {
                        account_id,
                        role: *role,
                    },
                )]
            }
            ProjectDialog::Remove {
                account_id,
                pending,
                ..
            } => {
                *pending = Some(ticket);
                vec![Command::RemoveProjectMember(
                    ticket,
                    organization,
                    project,
                    account_id.clone(),
                )]
            }
            ProjectDialog::Rules(form) => {
                form.pending = Some(ticket);
                form.notice = None;
                vec![Command::ChangeProjectRules(
                    ticket,
                    organization,
                    project,
                    form.rules,
                    form.revision,
                )]
            }
            ProjectDialog::Edit(form) => send_form(form, ticket, organization, project)
                .into_iter()
                .collect(),
            ProjectDialog::Delete {
                typed,
                mismatch,
                failure,
                pending,
            } => {
                *failure = None;
                // As the domain keeps the keys: in upper case.
                *mismatch = typed.trim().to_uppercase() != key;
                if *mismatch {
                    return Vec::new();
                }
                *pending = Some(ticket);
                vec![Command::DeleteProject(ticket, organization, project)]
            }
            ProjectDialog::RegenerateCode { pending } => {
                *pending = Some(ticket);
                vec![Command::RegenerateProjectCode(
                    ticket,
                    organization,
                    project,
                )]
            }
        }
    }

    /// The dialog that sent the request of `ticket`, if it is still open.
    pub(super) fn sent_project_dialog(&mut self, ticket: Ticket) -> Option<ProjectDialog> {
        let page = self.project_page_mut()?;
        let sent = match &page.dialog {
            Some(
                ProjectDialog::Add { pending, .. }
                | ProjectDialog::Remove { pending, .. }
                | ProjectDialog::RegenerateCode { pending }
                | ProjectDialog::Edit(ProjectForm { pending, .. })
                | ProjectDialog::Rules(RulesForm { pending, .. })
                | ProjectDialog::Delete { pending, .. },
            ) => *pending == Some(ticket),
            None => false,
        };
        if sent { page.dialog.clone() } else { None }
    }

    /// The notice of a refused change; the members may have changed, so
    /// they are loaded again.
    fn project_failed(&mut self, error: &GatewayError) -> Vec<Command> {
        let notice = match error.code() {
            Some("last_project_admin") => ProjectNotice::LastAdmin,
            Some("changed_meanwhile" | "already_project_member" | "project_member_not_found") => {
                ProjectNotice::ChangedMeanwhile
            }
            _ => ProjectNotice::Failed(error.failure()),
        };
        if let Some(page) = self.project_page_mut() {
            page.dialog = None;
            page.notice = Some(notice);
        }
        self.load_project_members()
    }

    pub(super) fn member_added(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.sent_project_dialog(ticket).is_none() {
            return Vec::new();
        }
        match answer {
            Ok(()) => {
                if let Some(page) = self.project_page_mut() {
                    page.dialog = None;
                }
                self.load_project_members()
            }
            Err(error) => self.project_failed(&error),
        }
    }

    pub(super) fn member_removed(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(ProjectDialog::Remove {
            account_id,
            username,
            ..
        }) = self.sent_project_dialog(ticket)
        else {
            return Vec::new();
        };
        match answer {
            Ok(()) => {
                let me = self
                    .session
                    .as_ref()
                    .is_some_and(|session| session.account_id == account_id);
                if me {
                    // Out of the project: back to the list.
                    return self.update(Msg::Navigate(Route::Projects));
                }
                if let Some(page) = self.project_page_mut() {
                    page.dialog = None;
                    page.notice = Some(ProjectNotice::Removed(username));
                }
                self.load_project_members()
            }
            Err(error) => self.project_failed(&error),
        }
    }

    pub(super) fn choose_role(&mut self, account_id: AccountId, role: ProjectRole) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if page.saving.is_some() || !page.manages() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let Loadable::Loaded(members) = &mut page.members else {
            return Vec::new();
        };
        let Some(member) = members
            .iter_mut()
            .find(|member| member.account_id == account_id)
        else {
            return Vec::new();
        };
        if member.role == role {
            return Vec::new();
        }
        // Shown at once; it goes back if the change is refused.
        let previous = member.role;
        member.role = role;
        page.saving = Some((ticket, account_id.clone(), previous));
        page.notice = None;
        vec![Command::ChangeProjectRole(
            ticket,
            organization,
            project,
            ProjectMembership { account_id, role },
        )]
    }

    pub(super) fn role_saved(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let my_account = self
            .session
            .as_ref()
            .map(|session| session.account_id.clone());
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let Some((pending, account_id, previous)) = page.saving.clone() else {
            return Vec::new();
        };
        if pending != ticket {
            return Vec::new();
        }
        page.saving = None;
        match answer {
            Ok(()) => {
                // One's own role changed what the page lets one do: open it
                // again with the new role.
                if my_account == Some(account_id) {
                    return self.reopen_project();
                }
                // A load that ran meanwhile may have brought the old role
                // back: the list comes again from the server.
                self.load_project_members()
            }
            Err(error) => {
                if let Loadable::Loaded(members) = &mut page.members
                    && let Some(member) = members
                        .iter_mut()
                        .find(|member| member.account_id == account_id)
                {
                    member.role = previous;
                }
                let refused = error.code() == Some("last_project_admin");
                page.notice = Some(match error.code() {
                    Some("last_project_admin") => ProjectNotice::LastAdmin,
                    Some("changed_meanwhile") => ProjectNotice::ChangedMeanwhile,
                    _ => ProjectNotice::Failed(error.failure()),
                });
                // Unless the server refused it, the list may differ from
                // the row: someone else changed it, or the change went
                // through and only its answer was lost. It comes again
                // from the server.
                if refused {
                    return Vec::new();
                }
                let mut commands = self.load_project_members();
                // One's own role may have changed too: the project is asked
                // for again, keeping the notice on screen.
                if my_account == Some(account_id) {
                    commands.extend(self.refresh_project());
                }
                commands
            }
        }
    }

    pub(super) fn refresh_project(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        page.refreshing = Some(ticket);
        vec![Command::OpenProject(
            ticket,
            organization,
            page.project.id.clone(),
        )]
    }

    /// The project asked for again by [`Self::refresh_project`]: with
    /// another role or key, the page is built again for it, notice included.
    pub(super) fn project_refreshed(
        &mut self,
        ticket: Ticket,
        answer: Result<OpenedProject, GatewayError>,
    ) -> Vec<Command> {
        let asked = self
            .project_page_mut()
            .is_some_and(|page| page.refreshing == Some(ticket));
        if !asked {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(page) = self.project_page_mut() {
            page.refreshing = None;
        }
        let Ok(opened) = answer else {
            // One's own role cannot be told: the project is opened again,
            // which shows the failure and lets it be retried, rather than
            // keep offering what the old role allowed.
            return self.reopen_project();
        };
        self.show_project(opened)
    }

    pub(super) fn project_code_regenerated(
        &mut self,
        ticket: Ticket,
        answer: Result<String, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.sent_project_dialog(ticket).is_none() {
            return Vec::new();
        }
        match answer {
            Ok(code) => {
                if let Some(page) = self.project_page_mut() {
                    page.dialog = None;
                    page.code = Some(code);
                    page.copied = None;
                    // A load still on its way would bring the old code back.
                    page.code_loading = None;
                    page.code_failed = false;
                }
                Vec::new()
            }
            Err(error) => self.project_failed(&error),
        }
    }
}
