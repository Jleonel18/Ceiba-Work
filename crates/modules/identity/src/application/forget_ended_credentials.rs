use ceiba_kernel::Clock;

use super::ports::{
    AccessTokenRepository, PasswordResetRepository, SessionRepository, StorageError,
};

/// Use case: the server's housekeeping deletes the sessions that were closed
/// or expired long ago (`Session::KEPT_AFTER_END`, E1-3). They stopped working at that
/// moment; this only frees their storage, so it emits no event. Run it now
/// and then, next to [`super::ForgetIdleLoginAttempts`].
pub struct ForgetEndedSessions<'a, S, C> {
    sessions: &'a S,
    clock: &'a C,
}

impl<'a, S, C> ForgetEndedSessions<'a, S, C>
where
    S: SessionRepository,
    C: Clock,
{
    pub fn new(sessions: &'a S, clock: &'a C) -> Self {
        Self { sessions, clock }
    }

    pub async fn execute(&self) -> Result<(), StorageError> {
        self.sessions.forget_ended(self.clock.now()).await
    }
}

/// Use case: the same for the one-time codes to reset a password that were
/// used or expired long ago (`PasswordReset::KEPT_AFTER_END`, E1-6).
pub struct ForgetEndedPasswordResets<'a, R, C> {
    resets: &'a R,
    clock: &'a C,
}

impl<'a, R, C> ForgetEndedPasswordResets<'a, R, C>
where
    R: PasswordResetRepository,
    C: Clock,
{
    pub fn new(resets: &'a R, clock: &'a C) -> Self {
        Self { resets, clock }
    }

    pub async fn execute(&self) -> Result<(), StorageError> {
        self.resets.forget_ended(self.clock.now()).await
    }
}

/// Use case: the same for the personal tokens that were revoked or expired
/// long ago (`AccessToken::KEPT_AFTER_END`, E1-12).
pub struct ForgetEndedAccessTokens<'a, R, C> {
    access_tokens: &'a R,
    clock: &'a C,
}

impl<'a, R, C> ForgetEndedAccessTokens<'a, R, C>
where
    R: AccessTokenRepository,
    C: Clock,
{
    pub fn new(access_tokens: &'a R, clock: &'a C) -> Self {
        Self {
            access_tokens,
            clock,
        }
    }

    pub async fn execute(&self) -> Result<(), StorageError> {
        self.access_tokens.forget_ended(self.clock.now()).await
    }
}
