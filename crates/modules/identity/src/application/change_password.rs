use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    AccountRepository, EventPublisher, PasswordHasher, SaveOutcome, SaveSessionOutcome,
    SecurityError, SessionRepository, StorageError,
};
use crate::domain::{Account, AccountId, Password, PasswordPolicyViolation, Session, SessionId};

/// Input of [`ChangePassword`]: raw data as typed by the person.
pub struct ChangePasswordCommand {
    pub current_password: String,
    pub new_password: String,
}

/// A password that was changed, and whether the session it was changed from
/// still works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordChanged {
    /// The new password is stored and the current session keeps working.
    CurrentSessionKept,
    /// The new password is stored, but the current session does not work any
    /// more: another change closed it at the same time, or keeping it failed.
    /// The person logs in again with the new password.
    LogInAgain,
}

/// Why this request did not change the password. None of these stores the
/// new password of this request, and that is all they say: another request
/// may have changed the password at the same time. Only
/// [`Self::ChangedMeanwhile`] says for sure that one did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangePasswordError {
    /// The account is gone or deactivated, or the session is not an active
    /// one of that account: the client must log in again.
    InvalidSession,
    WrongCurrentPassword,
    /// The new password is the current one.
    SameAsCurrent,
    /// Another request changed the password while this one was running: this
    /// change was not applied, and the previous password no longer works
    /// either. Only the password the other request set does.
    ChangedMeanwhile,
    Password(PasswordPolicyViolation),
    Storage(StorageError),
    Security(SecurityError),
}

impl From<PasswordPolicyViolation> for ChangePasswordError {
    fn from(violation: PasswordPolicyViolation) -> Self {
        Self::Password(violation)
    }
}

impl From<StorageError> for ChangePasswordError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for ChangePasswordError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: a person changes their own password (E1-4).
///
/// Their other sessions are closed, so whoever got in with the old password
/// is left out; the session the change is made from keeps working.
///
/// Two things can happen at the same time as the change, and neither gets
/// through. A login checked against the old password stores a session of the
/// old credential version, which never works. Another change of the same
/// password finds the account already changed when it saves, and fails with
/// [`ChangePasswordError::ChangedMeanwhile`].
///
/// Limiting failed attempts is up to the HTTP adapter.
pub struct ChangePassword<'a, A, S, H, E, C, G> {
    accounts: &'a A,
    sessions: &'a S,
    hasher: &'a H,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, S, H, E, C, G> ChangePassword<'a, A, S, H, E, C, G>
where
    A: AccountRepository,
    S: SessionRepository,
    H: PasswordHasher,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        accounts: &'a A,
        sessions: &'a S,
        hasher: &'a H,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            sessions,
            hasher,
            events,
            clock,
            ids,
        }
    }

    /// `actor` is the account that asks and `current_session` the session it
    /// asks from, both as [`super::Authenticate`] returns them.
    pub async fn execute(
        &self,
        actor: AccountId,
        current_session: SessionId,
        command: ChangePasswordCommand,
    ) -> Result<PasswordChanged, ChangePasswordError> {
        let now = self.clock.now();
        let account = self.accounts.find_by_id(actor).await?;
        let Some(mut account) = account.filter(Account::is_active) else {
            return Err(ChangePasswordError::InvalidSession);
        };
        let sessions = self.sessions.list_by_account(actor).await?;
        let kept = sessions.iter().find(|session| {
            session.id() == current_session
                && session.is_active(now)
                && session.credential_version() == account.credential_version()
        });
        let Some(mut kept) = kept.cloned() else {
            return Err(ChangePasswordError::InvalidSession);
        };

        if !self
            .hasher
            .verify(&command.current_password, account.password_hash())?
        {
            return Err(ChangePasswordError::WrongCurrentPassword);
        }
        // The current password was just verified, so comparing the two texts
        // is the same as comparing the new one with the stored hash.
        if command.new_password == command.current_password {
            return Err(ChangePasswordError::SameAsCurrent);
        }
        let new_hash = self.hasher.hash(&Password::new(&command.new_password)?)?;

        // The other sessions are closed before the password is stored. If
        // something fails halfway, the old password still works but nobody
        // else stays logged in; the other order could leave them in.
        for mut session in sessions {
            if session.id() == current_session {
                continue;
            }
            if let Some(event) = session.revoke(self.ids.generate(), now) {
                let outcome = self
                    .sessions
                    .save(&session, std::slice::from_ref(&event))
                    .await?;
                // Another request may have closed it first: then nothing was
                // stored, and there is nothing to announce.
                if outcome == SaveSessionOutcome::Saved {
                    // Best effort: the event is already stored.
                    let _ = self.events.publish(event).await;
                }
            }
        }

        let event = account.change_password(self.ids.generate(), new_hash, kept.id(), now);
        // Account and event are stored together or not at all. From here on
        // only sessions of the new credential version work.
        let outcome = self
            .accounts
            .save(&account, std::slice::from_ref(&event))
            .await?;
        match outcome {
            SaveOutcome::Saved => {}
            SaveOutcome::Stale => return Err(ChangePasswordError::ChangedMeanwhile),
            // Username and email do not change here, so its own save cannot
            // find them taken.
            SaveOutcome::UsernameTaken | SaveOutcome::EmailTaken => {
                return Err(ChangePasswordError::Storage(StorageError {
                    message: "the account could not be saved".to_owned(),
                }));
            }
        }
        let _ = self.events.publish(event).await;

        // The password is changed: from here on nothing is an error, so the
        // caller never mistakes a changed password for an unchanged one.
        // Last, the session the change was made from follows the account.
        kept.keep_after_password_change(account.credential_version(), now);
        Ok(self.keep(&kept, account.credential_version()).await)
    }

    /// Stores the session the change was made from and reads it back, since
    /// a change running at the same time may have closed it. Anything short
    /// of a working session asks the person to log in again.
    async fn keep(&self, kept: &Session, credential_version: u32) -> PasswordChanged {
        // Already revoked means another change closed it at the same time.
        if !matches!(
            self.sessions.save(kept, &[]).await,
            Ok(SaveSessionOutcome::Saved)
        ) {
            return PasswordChanged::LogInAgain;
        }
        let stored = self.sessions.find_by_id(kept.id()).await;
        let works = matches!(stored, Ok(Some(session))
            if session.is_active(self.clock.now())
                && session.credential_version() == credential_version);
        if works {
            PasswordChanged::CurrentSessionKept
        } else {
            PasswordChanged::LogInAgain
        }
    }
}
