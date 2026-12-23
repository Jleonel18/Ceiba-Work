//! Connecting an AI assistant from «Mi cuenta»: the personal tokens
//! (E1-12, E14-7, D73).

use super::{App, Command, Ticket};
use crate::gateway::{AccessLevel, AccessTokens, GatewayError, NewAccessToken};
use crate::screens::account::Loadable;
use crate::screens::assistant::{Assistant, AssistantNotice, TokenNameError};

impl App {
    fn assistant_mut(&mut self) -> Option<&mut Assistant> {
        self.account_page_mut().map(|page| &mut page.assistant)
    }

    /// Loads the tokens again, replacing any load on its way.
    pub(super) fn reload_access_tokens(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(assistant) = self.assistant_mut() else {
            return Vec::new();
        };
        assistant.loading = Some(ticket);
        vec![Command::LoadAccessTokens(ticket, organization)]
    }

    pub(super) fn access_tokens_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<AccessTokens, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(assistant) = self.assistant_mut()
            && assistant.loading == Some(ticket)
        {
            assistant.loading = None;
            assistant.tokens = match answer {
                Ok(tokens) => {
                    assistant.address = Some(tokens.address.clone());
                    Loadable::Loaded(tokens)
                }
                Err(_) => Loadable::Failed,
            };
        }
        Vec::new()
    }

    pub(super) fn token_name_typed(&mut self, name: String) -> Vec<Command> {
        if let Some(assistant) = self.assistant_mut()
            && !assistant.is_creating()
        {
            assistant.name = name;
            assistant.name_error = None;
        }
        Vec::new()
    }

    pub(super) fn create_access_token(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(assistant) = self.assistant_mut() else {
            return Vec::new();
        };
        if assistant.is_creating() {
            return Vec::new();
        }
        assistant.notice = None;
        if assistant.name.trim().is_empty() {
            assistant.name_error = Some(TokenNameError::Missing);
            return Vec::new();
        }
        assistant.creating = Some(ticket);
        vec![Command::CreateAccessToken {
            ticket,
            organization,
            name: assistant.name.clone(),
            access: assistant.access,
        }]
    }

    pub(super) fn access_token_created(
        &mut self,
        ticket: Ticket,
        answer: Result<NewAccessToken, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(assistant) = self.assistant_mut() else {
            return Vec::new();
        };
        if assistant.creating != Some(ticket) {
            // Its text is lost with the visit that asked for it, but it is
            // there to revoke.
            return self.reload_access_tokens();
        }
        assistant.creating = None;
        match answer {
            Ok(created) => {
                assistant.name.clear();
                assistant.access = AccessLevel::default();
                assistant.created = Some(created);
                assistant.copied = false;
                self.reload_access_tokens()
            }
            Err(error) if error.code() == Some("access_token_name_invalid") => {
                assistant.name_error = Some(TokenNameError::Invalid);
                Vec::new()
            }
            Err(error) => {
                assistant.notice = Some(AssistantNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }

    pub(super) fn revoke_access_token(&mut self, id: &str) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(assistant) = self.assistant_mut() else {
            return Vec::new();
        };
        let mut tokens = assistant
            .tokens
            .loaded()
            .into_iter()
            .flat_map(|all| &all.tokens);
        let Some(token) = tokens.find(|token| token.id == id).cloned() else {
            return Vec::new();
        };
        if assistant.revoking.is_some() {
            return Vec::new();
        }
        let id = token.id.clone();
        assistant.revoking = Some((ticket, token));
        assistant.notice = None;
        vec![Command::RevokeAccessToken(ticket, organization, id)]
    }

    pub(super) fn access_token_revoked(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(assistant) = self.assistant_mut() else {
            return Vec::new();
        };
        let asked = assistant.revoking.take_if(|(asked, _)| *asked == ticket);
        let Some((_, token)) = asked else {
            return self.reload_access_tokens();
        };
        match answer {
            Ok(()) => {
                assistant.created.take_if(|new| new.info.id == token.id);
                assistant.notice = Some(AssistantNotice::Revoked(token.name));
                self.reload_access_tokens()
            }
            Err(error) => {
                assistant.notice = Some(AssistantNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }
}
