//! Choosing what arrives by email, from «Mi cuenta» (E15-3, D75).

use super::{App, Command, Ticket};
use crate::gateway::{EmailSettings, GatewayError};
use crate::language::Language;
use crate::screens::account::Loadable;
use crate::screens::email::{EmailNotice, Emails, Saving};

impl App {
    fn emails_mut(&mut self) -> Option<&mut Emails> {
        self.account_page_mut().map(|page| &mut page.emails)
    }

    /// Loads them again, replacing any load on its way.
    pub(super) fn reload_emails(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(emails) = self.emails_mut() else {
            return Vec::new();
        };
        emails.loading = Some(ticket);
        vec![Command::LoadEmails(ticket, organization)]
    }

    pub(super) fn emails_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<EmailSettings, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(emails) = self.emails_mut()
            && emails.loading == Some(ticket)
        {
            emails.loading = None;
            emails.settings = match answer {
                Ok(settings) => Loadable::Loaded(settings),
                Err(_) => Loadable::Failed,
            };
        }
        Vec::new()
    }

    pub(super) fn emails_wanted(&mut self, wanted: bool) -> Vec<Command> {
        self.change_emails(|settings| settings.wanted = wanted)
    }

    pub(super) fn email_language_chosen(&mut self, language: Language) -> Vec<Command> {
        self.change_emails(|settings| settings.language = language)
    }

    /// What is seen is what was chosen, and it is saved at once. What is
    /// chosen meanwhile waits, so that the last one is what stays.
    fn change_emails(&mut self, change: impl FnOnce(&mut EmailSettings)) -> Vec<Command> {
        let Some(emails) = self.emails_mut() else {
            return Vec::new();
        };
        let Loadable::Loaded(settings) = &mut emails.settings else {
            return Vec::new();
        };
        let before = settings.clone();
        change(settings);
        // An answer on its way is from before this change.
        emails.loading = None;
        emails.notice = None;
        if emails.saving.is_some() {
            return Vec::new();
        }
        self.save_emails(before)
    }

    /// Saves what is chosen, if it is not `before`, what the server has.
    fn save_emails(&mut self, before: EmailSettings) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(emails) = self.emails_mut() else {
            return Vec::new();
        };
        let Some(sent) = emails.settings.loaded().cloned() else {
            return Vec::new();
        };
        if sent == before {
            return Vec::new();
        }
        let (wanted, language) = (sent.wanted, sent.language);
        emails.saving = Some(Saving {
            ticket,
            before,
            sent,
        });
        vec![Command::SaveEmails {
            ticket,
            organization,
            wanted,
            language,
        }]
    }

    pub(super) fn emails_saved(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(emails) = self.emails_mut() else {
            return Vec::new();
        };
        let asked = emails.saving.take_if(|saving| saving.ticket == ticket);
        let Some(Saving { before, sent, .. }) = asked else {
            // From an earlier visit: what this one read may be older.
            return if emails.saving.is_none() {
                self.reload_emails()
            } else {
                Vec::new()
            };
        };
        match answer {
            Ok(()) => {
                let again = self.save_emails(sent);
                if again.is_empty()
                    && let Some(emails) = self.emails_mut()
                {
                    emails.notice = Some(EmailNotice::Saved);
                }
                again
            }
            Err(error) => {
                emails.settings = Loadable::Loaded(before);
                emails.notice = Some(EmailNotice::Failed(error.failure()));
                // It may have been saved without the answer arriving.
                self.reload_emails()
            }
        }
    }
}
