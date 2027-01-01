//! Transferring the ownership (E18-5, D102), in «Organización» and in «Mis
//! proyectos».

use super::{App, Command, Screen, Ticket};
use crate::gateway::{GatewayError, OrganizationRole, OwnershipTransfer};
use crate::screens::ownership::{
    OwnershipDialog, OwnershipNotice, OwnershipPanel, OwnershipStep, UnseenOffer,
};

impl App {
    pub fn ownership(&self) -> &OwnershipPanel {
        &self.ownership
    }

    /// The pending transfer the person has to answer, if any.
    pub fn ownership_to_answer(&self) -> Option<&OwnershipTransfer> {
        let me = &self.session.as_ref()?.username;
        self.ownership
            .transfer
            .as_ref()
            .filter(|transfer| transfer.recipient == *me)
    }

    /// Whether the row of a person offers «Transferir la propiedad»: only to
    /// the owner, for anyone else who is in the organization and has not deactivated
    /// their account, and while there is no other pending.
    pub fn offers_ownership(&self, username: &str) -> bool {
        let Screen::Organization(page) = &self.screen else {
            return false;
        };
        page.role == OrganizationRole::Owner
            && self.ownership.transfer.is_none()
            && self.ownership.unseen.is_none()
            && page.members.loaded().is_some_and(|members| {
                members.iter().any(|member| {
                    member.username == username
                        && member.username != page.me
                        && member.active
                        && member.is_present()
                })
            })
    }

    /// Whether the screen shows the transfer and its notices.
    pub(super) fn shows_ownership(&self) -> bool {
        matches!(self.screen, Screen::Projects(_) | Screen::Organization(_))
    }

    /// Asks for the pending transfer. Local mode has nobody to give it to.
    pub(super) fn load_ownership(&mut self) -> Vec<Command> {
        if self.is_local() {
            return Vec::new();
        }
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        self.ownership.loading = Some(ticket);
        vec![Command::LoadOwnershipTransfer(ticket, organization)]
    }

    /// Asks again for an offer that is on the server and could not be read.
    pub(super) fn retry_ownership(&mut self) -> Vec<Command> {
        if self.ownership.unseen_offer().is_some() && self.ownership.loading.is_none() {
            self.load_ownership()
        } else {
            Vec::new()
        }
    }

    /// A load that fails says nothing on its own: the page works without
    /// it, and it is asked for again on every visit. Unless the server has
    /// an offer the owner would not see: that is said.
    pub(super) fn ownership_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Option<OwnershipTransfer>, GatewayError>,
    ) -> Vec<Command> {
        if self.ownership.loading != Some(ticket) {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let panel = &mut self.ownership;
        panel.loading = None;
        let unconfirmed = panel.unconfirmed.take();
        let Ok(transfer) = answer else {
            if let Some((_, failure)) = unconfirmed {
                panel.notice = Some(OwnershipNotice::Failed(failure));
            }
            if let Some(unseen) = &mut panel.unseen {
                unseen.load_failed = true;
                // It says the same as this notice, with a way out.
                if panel.notice == Some(OwnershipNotice::AlreadyPending) {
                    panel.notice = None;
                }
            }
            return Vec::new();
        };
        panel.transfer = transfer;
        panel.unseen = None;
        if let Some((step, failure)) = unconfirmed {
            let pending = panel.transfer.as_ref();
            panel.notice = match step {
                OwnershipStep::Offer(username)
                    if pending.is_some_and(|pending| pending.recipient == username) =>
                {
                    None
                }
                OwnershipStep::Offer(_) => Some(OwnershipNotice::Failed(failure)),
                // Still there: it did not end. Another in its place says
                // that it did, not how.
                OwnershipStep::Cancel(id)
                | OwnershipStep::Accept(id)
                | OwnershipStep::Reject(id) => {
                    if pending.is_some_and(|pending| pending.id == id) {
                        Some(OwnershipNotice::Failed(failure))
                    } else {
                        Some(OwnershipNotice::NotPending)
                    }
                }
            };
        }
        // What the dialog asks about is no longer there, even if another one
        // took its place.
        if self.ownership.sending.is_none()
            && let Some(OwnershipDialog::Accept(asked)) = &self.ownership.dialog
            && self
                .ownership_to_answer()
                .is_none_or(|pending| pending.id != asked.id)
        {
            self.ownership.dialog = None;
            self.ownership.notice = Some(OwnershipNotice::NotPending);
        }
        Vec::new()
    }

    pub(super) fn open_ownership_offer(&mut self, username: String) -> Vec<Command> {
        if self.offers_ownership(&username)
            && self.ownership.dialog.is_none()
            && self.ownership.sending.is_none()
        {
            self.ownership.dialog = Some(OwnershipDialog::Offer(username));
            self.forget_organization_notices();
        }
        Vec::new()
    }

    pub(super) fn open_ownership_acceptance(&mut self) -> Vec<Command> {
        if self.ownership.dialog.is_none()
            && self.ownership.sending.is_none()
            && let Some(transfer) = self.ownership_to_answer().cloned()
        {
            self.ownership.dialog = Some(OwnershipDialog::Accept(transfer));
            self.forget_organization_notices();
        }
        Vec::new()
    }

    pub(super) fn cancel_ownership(&mut self) -> Vec<Command> {
        match &self.ownership.transfer {
            Some(transfer) if self.ownership_to_answer().is_none() => {
                self.send_ownership(OwnershipStep::Cancel(transfer.id.clone()))
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn reject_ownership(&mut self) -> Vec<Command> {
        match self.ownership_to_answer() {
            Some(transfer) => self.send_ownership(OwnershipStep::Reject(transfer.id.clone())),
            None => Vec::new(),
        }
    }

    /// The main button of the dialog.
    pub(super) fn confirm_ownership(&mut self) -> Vec<Command> {
        match self.ownership.dialog.clone() {
            Some(OwnershipDialog::Offer(username)) => {
                self.send_ownership(OwnershipStep::Offer(username))
            }
            Some(OwnershipDialog::Accept(transfer)) => {
                self.send_ownership(OwnershipStep::Accept(transfer.id))
            }
            None => Vec::new(),
        }
    }

    /// Closes the dialog, unless its request is on its way.
    pub(super) fn close_ownership_dialog(&mut self) {
        if self.ownership.sending.is_none() {
            self.ownership.dialog = None;
        }
    }

    fn send_ownership(&mut self, step: OwnershipStep) -> Vec<Command> {
        if self.ownership.sending.is_some() {
            return Vec::new();
        }
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let command = match &step {
            OwnershipStep::Offer(username) => {
                Command::OfferOwnership(ticket, organization, username.clone())
            }
            OwnershipStep::Cancel(id) => {
                Command::CancelOwnershipTransfer(ticket, organization, id.clone())
            }
            OwnershipStep::Accept(id) => Command::AcceptOwnership(ticket, organization, id.clone()),
            OwnershipStep::Reject(id) => Command::RejectOwnership(ticket, organization, id.clone()),
        };
        self.ownership.sending = Some((ticket, step));
        self.forget_organization_notices();
        vec![command]
    }

    /// A new action leaves the notices of the one before behind.
    fn forget_organization_notices(&mut self) {
        self.ownership.notice = None;
        if let Screen::Organization(page) = &mut self.screen {
            page.notice = None;
            page.projects.notice = None;
        }
    }

    pub(super) fn ownership_answered(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let step = match self.ownership.sending.take() {
            Some((sent, step)) if sent == ticket => step,
            other => {
                self.ownership.sending = other;
                return Vec::new();
            }
        };
        self.ownership.dialog = None;
        let mut commands = Vec::new();
        match answer {
            Ok(()) => {
                self.ownership.transfer = None;
                self.ownership.notice = match step {
                    // The pending transfer says it, once loaded.
                    OwnershipStep::Offer(username) => {
                        self.ownership.unseen = Some(UnseenOffer {
                            recipient: Some(username),
                            load_failed: false,
                        });
                        None
                    }
                    OwnershipStep::Cancel(_) => Some(OwnershipNotice::Cancelled),
                    OwnershipStep::Reject(_) => Some(OwnershipNotice::Rejected),
                    OwnershipStep::Accept(_) => {
                        commands = self.follow_own_role(OrganizationRole::Owner);
                        Some(OwnershipNotice::Accepted)
                    }
                };
            }
            Err(error) if error.outcome_unknown() => {
                self.ownership.unconfirmed = Some((step, error.failure()));
            }
            Err(error) => {
                let notice = refusal(&error, step);
                if notice == OwnershipNotice::AlreadyPending {
                    self.ownership.unseen = Some(UnseenOffer {
                        recipient: None,
                        load_failed: false,
                    });
                }
                self.ownership.notice = Some(notice);
            }
        }
        commands.extend(self.reload_after_ownership());
        commands
    }

    /// The transfer as it is now, with the people where they are on screen.
    /// The screens that do not show it leave it for the next one that does.
    fn reload_after_ownership(&mut self) -> Vec<Command> {
        if matches!(self.screen, Screen::Organization(_)) {
            self.reload_members()
        } else if self.shows_ownership() {
            self.load_ownership()
        } else {
            Vec::new()
        }
    }
}

fn refusal(error: &GatewayError, step: OwnershipStep) -> OwnershipNotice {
    match (error.code(), step) {
        (Some("ownership_transfer_not_found"), _) => OwnershipNotice::NotPending,
        (Some("ownership_transfer_pending"), _) => OwnershipNotice::AlreadyPending,
        (Some("changed_meanwhile"), _) => OwnershipNotice::ChangedMeanwhile,
        (Some("not_allowed"), _) => OwnershipNotice::NotAllowed,
        (Some("account_deactivated"), OwnershipStep::Offer(username)) => {
            OwnershipNotice::AccountDeactivated(username)
        }
        (Some("member_expelled"), OwnershipStep::Offer(username)) => {
            OwnershipNotice::MemberExpelled(username)
        }
        (Some("account_not_found"), OwnershipStep::Offer(username)) => {
            OwnershipNotice::AccountNotFound(username)
        }
        _ => OwnershipNotice::Failed(error.failure()),
    }
}
