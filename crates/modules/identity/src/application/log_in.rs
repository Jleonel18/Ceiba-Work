use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::ports::{
    AccountRepository, EventPublisher, LoginAttemptRepository, PasswordHasher, SaveSessionOutcome,
    SecurityError, SessionRepository, SessionTokens, StorageError,
};
use crate::domain::{
    Account, AttemptDecision, DeviceName, LoginThrottlePolicy, Password, Session, SessionId,
    SessionPolicy, SessionToken, Username,
};

/// Input of [`LogIn`]: raw data as typed by the person.
pub struct LogInCommand {
    pub username: String,
    pub password: String,
    /// What the client calls the device, to tell sessions apart.
    pub device: Option<String>,
}

/// A session that just started. The token is handed out only here.
pub struct LoggedIn {
    pub session_id: SessionId,
    pub token: SessionToken,
    pub expires_at: Timestamp,
}

/// Why a login was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogInError {
    /// The same answer for an unknown username and a wrong password, so
    /// nobody learns which usernames exist.
    InvalidCredentials,
    /// Too many attempts in a row for this username (E1-11): no password is
    /// checked until `retry_at`. The same answer whether or not an account
    /// has the username, and whether or not the password was right.
    TooManyAttempts {
        retry_at: Timestamp,
    },
    Storage(StorageError),
    Security(SecurityError),
}

impl From<StorageError> for LogInError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for LogInError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: a person logs in with username and password (E1-3), a limited
/// number of times in a row (E1-11).
pub struct LogIn<'a, A, S, L, H, T, E, C, G> {
    accounts: &'a A,
    sessions: &'a S,
    attempts: &'a L,
    hasher: &'a H,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    policy: SessionPolicy,
    throttle: LoginThrottlePolicy,
}

impl<'a, A, S, L, H, T, E, C, G> LogIn<'a, A, S, L, H, T, E, C, G>
where
    A: AccountRepository,
    S: SessionRepository,
    L: LoginAttemptRepository,
    H: PasswordHasher,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        accounts: &'a A,
        sessions: &'a S,
        attempts: &'a L,
        hasher: &'a H,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        policy: SessionPolicy,
        throttle: LoginThrottlePolicy,
    ) -> Self {
        Self {
            accounts,
            sessions,
            attempts,
            hasher,
            tokens,
            events,
            clock,
            ids,
            policy,
            throttle,
        }
    }

    pub async fn execute(&self, command: LogInCommand) -> Result<LoggedIn, LogInError> {
        let now = self.clock.now();
        // A text that breaks the username rules cannot be anybody's: it
        // checks nothing, so there is nothing to count either.
        let username = Username::new(&command.username).ok();
        let account = match &username {
            Some(username) => {
                // Counted before the password is checked, and atomically, so
                // attempts made at the same time cannot all slip under the
                // limit. Usernames with no account are counted the same way,
                // so the answers never tell who has one.
                let decision = self
                    .attempts
                    .register_attempt(username, now, self.throttle)
                    .await?;
                if let AttemptDecision::Locked { until } = decision {
                    // Nothing is hashed: the wait is the same for everybody,
                    // so answering at once reveals nothing, and an attacker
                    // makes the server spend nothing.
                    return Err(LogInError::TooManyAttempts { retry_at: until });
                }
                self.accounts.find_by_username(username).await?
            }
            None => None,
        };
        // A deactivated account cannot log in (E1-7).
        let Some(account) = account.filter(Account::is_active) else {
            self.spend_as_long_as_a_check();
            return Err(LogInError::InvalidCredentials);
        };
        if !self
            .hasher
            .verify(&command.password, account.password_hash())?
        {
            return Err(LogInError::InvalidCredentials);
        }
        // The right password starts the count again. A failure stored at the
        // same time may be wiped with it: one attempt less for the attacker
        // to count, never a wait for the person who just proved who they are.
        self.attempts.clear(account.username()).await?;

        let token = self.tokens.generate()?;
        let (session, event) = Session::start(
            SessionId::new(self.ids.generate()),
            self.ids.generate(),
            account.id(),
            self.tokens.hash(token.expose()),
            command.device.as_deref().and_then(DeviceName::new),
            // The version of the password that was just checked. If the
            // password changes before this session is stored, the session
            // is born behind the account and never works.
            account.credential_version(),
            self.policy,
            now,
        );
        // Session and event are stored together or not at all.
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

        Ok(LoggedIn {
            session_id: session.id(),
            token,
            expires_at: session.expires_at(),
        })
    }

    /// Checking a password takes long on purpose. Without an account there
    /// is nothing to check, and answering at once would tell that the
    /// username does not exist; so the same work is done anyway.
    fn spend_as_long_as_a_check(&self) {
        if let Ok(password) = Password::new("Nobody-Has-This-Password") {
            let _ = self.hasher.hash(&password);
        }
    }
}
