use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::log_in::applicable;
use super::ports::{
    AccountRepository, EventPublisher, KnownDeviceRepository, LoginAttemptRepository,
    PasswordHasher, SaveOutcome, SaveSessionOutcome, SecurityError, SessionRepository,
    SessionTokens, StorageError,
};
use crate::domain::{
    Account, AccountId, AttemptDecision, KnownDevice, LoginThrottlePolicy, Password,
    PasswordPolicyViolation, Session, SessionId,
};

/// Input of [`ChangePassword`]: raw data as typed by the person.
pub struct ChangePasswordCommand {
    pub current_password: String,
    pub new_password: String,
    /// The mark of known device the client keeps, if any (E1-11): that
    /// device stays known; the other devices of the account are forgotten.
    pub device_token: Option<String>,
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
    /// Too many attempts in a row to give the current password (E1-11): none
    /// is checked until `retry_at`, not even the right one.
    TooManyAttempts {
        retry_at: Timestamp,
    },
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
/// The known devices of the account are forgotten too (E1-11), except the
/// one the change is made from: whoever logged in with the old password
/// loses the count apart their device had.
///
/// The current password is asked a limited number of times in a row, with
/// the same rule and the same counts as logging in (E1-11, D28): the count
/// of the known device the change is made from, or the one of the username.
/// Without it, whoever found a session open could guess the password by
/// trying.
pub struct ChangePassword<'a, A, S, L, K, H, T, E, C, G> {
    accounts: &'a A,
    sessions: &'a S,
    attempts: &'a L,
    devices: &'a K,
    hasher: &'a H,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    throttle: LoginThrottlePolicy,
}

impl<'a, A, S, L, K, H, T, E, C, G> ChangePassword<'a, A, S, L, K, H, T, E, C, G>
where
    A: AccountRepository,
    S: SessionRepository,
    L: LoginAttemptRepository,
    K: KnownDeviceRepository,
    H: PasswordHasher,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator + Sync,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        accounts: &'a A,
        sessions: &'a S,
        attempts: &'a L,
        devices: &'a K,
        hasher: &'a H,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        throttle: LoginThrottlePolicy,
    ) -> Self {
        Self {
            accounts,
            sessions,
            attempts,
            devices,
            hasher,
            tokens,
            events,
            clock,
            ids,
            throttle,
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

        // The local account has no password, nor sessions to get here with
        // (D63).
        let Some(current_hash) = account.password_hash() else {
            return Err(ChangePasswordError::InvalidSession);
        };
        // Counted before the password is checked, as in a login.
        let device = self
            .count_attempt(&account, command.device_token.as_deref(), now)
            .await?;
        if !self
            .hasher
            .verify(&command.current_password, current_hash)?
        {
            return Err(ChangePasswordError::WrongCurrentPassword);
        }
        // The right password starts again the count it was made under, and
        // only that one, as in a login.
        match &device {
            Some(device) => {
                // Best effort: a count left behind only makes the person's
                // own wrong passwords wait a little more.
                let _ = self.devices.mark_used(device.id(), now).await;
            }
            None => self.attempts.clear(account.username()).await?,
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
            // The email does not change here, so its own save cannot find
            // it taken.
            SaveOutcome::EmailTaken => {
                return Err(ChangePasswordError::Storage(StorageError {
                    message: "the account could not be saved".to_owned(),
                }));
            }
        }
        let _ = self.events.publish(event).await;

        // The password is changed: from here on nothing is an error, so the
        // caller never mistakes a changed password for an unchanged one.
        self.forget_other_devices(actor, command.device_token.as_deref(), now)
            .await;
        // Last, the session the change was made from follows the account.
        kept.keep_after_password_change(account.credential_version(), now);
        Ok(self.keep(&kept, account.credential_version()).await)
    }

    /// Counts an attempt to give the current password, or refuses it while
    /// it has to wait. Answers the known device it was counted under, if its
    /// mark counts for this account; otherwise it was counted under the
    /// username (D28).
    async fn count_attempt(
        &self,
        account: &Account,
        mark: Option<&str>,
        now: Timestamp,
    ) -> Result<Option<KnownDevice>, ChangePasswordError> {
        let mut device = match mark {
            Some(mark) => applicable(
                self.devices
                    .find_by_token_hash(&self.tokens.hash(mark))
                    .await?,
                Some(account.id()),
                now,
            ),
            None => None,
        };
        let mut decision = None;
        if let Some(known) = &device {
            decision = self
                .devices
                .register_attempt(known.id(), now, self.throttle)
                .await?;
        }
        let decision = match decision {
            Some(decision) => decision,
            None => {
                // No device, or it was forgotten meanwhile.
                device = None;
                self.attempts
                    .register_attempt(account.username(), now, self.throttle)
                    .await?
            }
        };
        match decision {
            AttemptDecision::Allowed => Ok(device),
            AttemptDecision::Locked { until } => {
                Err(ChangePasswordError::TooManyAttempts { retry_at: until })
            }
        }
    }

    /// Forgets the known devices of the account but the one the change is
    /// made from, if its mark counts for this account. Best effort, after the
    /// password is stored, as clearing the attempts when a code is used: a
    /// device left behind only keeps a count of attempts apart, never lets
    /// anybody in, and the next change forgets it.
    async fn forget_other_devices(&self, actor: AccountId, mark: Option<&str>, now: Timestamp) {
        let mut except = None;
        if let Some(mark) = mark {
            let Ok(found) = self
                .devices
                .find_by_token_hash(&self.tokens.hash(mark))
                .await
            else {
                return;
            };
            except = applicable(found, Some(actor), now).map(|device| device.id());
        }
        let forgotten = self
            .devices
            .forget_all_of(actor, except, now, self.ids)
            .await;
        for event in forgotten.unwrap_or_default() {
            // Best effort: the event is already stored.
            let _ = self.events.publish(event).await;
        }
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
