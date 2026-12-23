use std::cmp::Reverse;

use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::authorization::member_allowed_to;
use super::ports::{
    AccessTokenRepository, AccountRepository, EventPublisher, OrganizationRepository,
    SecurityError, SessionTokens, StorageError,
};
use crate::domain::{
    AccessLevel, AccessToken, AccessTokenId, AccessTokenName, AccessTokenStatus, AccountId,
    InvalidAccessTokenName, OrganizationAction, OrganizationId, SessionToken,
};

/// What a person sees of one of their tokens. Never the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessTokenSummary {
    pub id: AccessTokenId,
    pub name: String,
    pub access: AccessLevel,
    pub status: AccessTokenStatus,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
}

impl AccessTokenSummary {
    fn of(token: &AccessToken, credential_version: u32, now: Timestamp) -> Self {
        Self {
            id: token.id(),
            name: token.name().as_str().to_owned(),
            access: token.access(),
            status: token.status(credential_version, now),
            created_at: token.created_at(),
            expires_at: token.expires_at(),
        }
    }
}

/// A token just created: the only time its text is handed out.
pub struct CreatedAccessToken {
    pub token: SessionToken,
    pub summary: AccessTokenSummary,
}

/// Why a token was not created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateAccessTokenError {
    /// The account does not work in that organization.
    NotAllowed,
    Name(InvalidAccessTokenName),
    Security(SecurityError),
    Storage(StorageError),
}

impl From<StorageError> for CreateAccessTokenError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a person creates a token to let an application or an assistant
/// act as them in one organization (E1-12).
pub struct CreateAccessToken<'a, A, O, R, T, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    access_tokens: &'a R,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, R, T, E, C, G> CreateAccessToken<'a, A, O, R, T, E, C, G>
where
    A: AccountRepository,
    O: OrganizationRepository,
    R: AccessTokenRepository,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        access_tokens: &'a R,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            organizations,
            access_tokens,
            tokens,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        name: &str,
        access: AccessLevel,
    ) -> Result<CreatedAccessToken, CreateAccessTokenError> {
        // Read before the permission: if the password changes meanwhile, the
        // token is of the old one and never works.
        let account = self.accounts.find_by_id(actor).await?;
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::UseProjects,
        )
        .await?;
        let (Some(account), Some(_)) = (account, allowed) else {
            return Err(CreateAccessTokenError::NotAllowed);
        };
        let name = AccessTokenName::new(name).map_err(CreateAccessTokenError::Name)?;
        let secret = self
            .tokens
            .generate()
            .map_err(CreateAccessTokenError::Security)?;
        let text = AccessToken::text(&secret);
        let now = self.clock.now();
        let (token, event) = AccessToken::create(
            AccessTokenId::new(self.ids.generate()),
            self.ids.generate(),
            &account,
            organization,
            name,
            access,
            self.tokens.hash(text.expose()),
            now,
        );
        self.access_tokens.add(&token, &event).await?;
        // Best effort: the event is already stored.
        let _ = self.events.publish(event).await;
        Ok(CreatedAccessToken {
            token: text,
            summary: AccessTokenSummary::of(&token, account.credential_version(), now),
        })
    }
}

/// Use case: a person lists their tokens of an organization (E1-12). No role
/// is checked: an account only ever sees its own, as with its sessions.
pub struct ListAccessTokens<'a, A, R, C> {
    accounts: &'a A,
    access_tokens: &'a R,
    clock: &'a C,
}

impl<'a, A, R, C> ListAccessTokens<'a, A, R, C>
where
    A: AccountRepository,
    R: AccessTokenRepository,
    C: Clock,
{
    pub fn new(accounts: &'a A, access_tokens: &'a R, clock: &'a C) -> Self {
        Self {
            accounts,
            access_tokens,
            clock,
        }
    }

    /// The ones that work come first; the newest first within each status.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<Vec<AccessTokenSummary>, StorageError> {
        let Some(account) = self.accounts.find_by_id(actor).await? else {
            return Ok(Vec::new());
        };
        let now = self.clock.now();
        let mut summaries: Vec<_> = self
            .access_tokens
            .list(actor, organization)
            .await?
            .iter()
            .map(|token| AccessTokenSummary::of(token, account.credential_version(), now))
            .collect();
        summaries.sort_by_key(|token| {
            (
                token.status,
                Reverse(token.created_at),
                Reverse(token.id.as_id()),
            )
        });
        Ok(summaries)
    }
}

/// Why a token was not revoked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevokeAccessTokenError {
    /// It belongs to another account, or does not exist: the answer is the
    /// same, so nobody learns which tokens exist.
    NotYourToken,
    Storage(StorageError),
}

impl From<StorageError> for RevokeAccessTokenError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a person revokes one of their tokens (E1-12). It stops working
/// at once. Revoking one that already ended succeeds and changes nothing.
pub struct RevokeAccessToken<'a, R, E, C, G> {
    access_tokens: &'a R,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, E, C, G> RevokeAccessToken<'a, R, E, C, G>
where
    R: AccessTokenRepository,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(access_tokens: &'a R, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            access_tokens,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        token: AccessTokenId,
    ) -> Result<(), RevokeAccessTokenError> {
        let found = self.access_tokens.find_by_id(token).await?;
        let Some(mut token) = found
            .filter(|token| token.account_id() == actor && token.organization_id() == organization)
        else {
            return Err(RevokeAccessTokenError::NotYourToken);
        };
        if let Some(event) = token.revoke(self.ids.generate(), self.clock.now())
            && self.access_tokens.revoke(&token, &event).await?
        {
            // Best effort: the event is already stored.
            let _ = self.events.publish(event).await;
        }
        Ok(())
    }
}

/// Who a personal token lets act, where, and how far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenBearer {
    pub account_id: AccountId,
    pub organization_id: OrganizationId,
    pub access: AccessLevel,
}

/// Why a personal token was not accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthenticateAccessTokenError {
    /// Unknown, revoked, expired, older than the password of its person, or
    /// of someone who does not work in the organization any more.
    InvalidToken,
    Storage(StorageError),
}

impl From<StorageError> for AuthenticateAccessTokenError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: finds out who a personal token acts as, on every request that
/// brings one (E1-12).
pub struct AuthenticateAccessToken<'a, A, O, R, T, C> {
    accounts: &'a A,
    organizations: &'a O,
    access_tokens: &'a R,
    tokens: &'a T,
    clock: &'a C,
}

impl<'a, A, O, R, T, C> AuthenticateAccessToken<'a, A, O, R, T, C>
where
    A: AccountRepository,
    O: OrganizationRepository,
    R: AccessTokenRepository,
    T: SessionTokens,
    C: Clock,
{
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        access_tokens: &'a R,
        tokens: &'a T,
        clock: &'a C,
    ) -> Self {
        Self {
            accounts,
            organizations,
            access_tokens,
            tokens,
            clock,
        }
    }

    pub async fn execute(&self, token: &str) -> Result<TokenBearer, AuthenticateAccessTokenError> {
        let found = self
            .access_tokens
            .find_by_token_hash(&self.tokens.hash(token))
            .await?;
        let Some(token) = found else {
            return Err(AuthenticateAccessTokenError::InvalidToken);
        };
        let account = self.accounts.find_by_id(token.account_id()).await?;
        let works = account.is_some_and(|account| {
            token.status(account.credential_version(), self.clock.now())
                == AccessTokenStatus::Active
        });
        // Also refuses a deactivated account (E1-7).
        let member = member_allowed_to(
            self.accounts,
            self.organizations,
            token.account_id(),
            token.organization_id(),
            OrganizationAction::UseProjects,
        )
        .await?;
        if !works || member.is_none() {
            return Err(AuthenticateAccessTokenError::InvalidToken);
        }
        Ok(TokenBearer {
            account_id: token.account_id(),
            organization_id: token.organization_id(),
            access: token.access(),
        })
    }
}
