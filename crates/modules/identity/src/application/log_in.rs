use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::ports::{
    AccountRepository, EventPublisher, KnownDeviceRepository, LoginAttemptRepository,
    PasswordHasher, SaveSessionOutcome, SecurityError, SessionRepository, SessionTokens,
    StorageError,
};
use crate::domain::{
    Account, AccountId, AttemptDecision, DeviceName, KnownDevice, KnownDeviceId,
    LoginThrottlePolicy, Password, Session, SessionId, SessionPolicy, SessionToken, Username,
};

/// Input of [`LogIn`]: raw data as typed by the person.
pub struct LogInCommand {
    pub username: String,
    pub password: String,
    /// What the client calls the device, to tell sessions apart.
    pub device: Option<String>,
    /// The mark of known device the client keeps, if any (E1-11).
    pub device_token: Option<String>,
}

/// A session that just started. The token is handed out only here.
pub struct LoggedIn {
    pub session_id: SessionId,
    pub token: SessionToken,
    pub expires_at: Timestamp,
    /// The mark of known device the client keeps from now on (E1-11).
    /// Handed out only here, and only when the login made the device known:
    /// it came with no mark, or with one that does not count for this
    /// account. `None` when the mark it came with still counts, or when the
    /// device could not be stored.
    pub device_token: Option<SessionToken>,
}

/// An account whose password was just given right.
pub(super) struct CheckedPassword {
    pub(super) account: Account,
    /// The known device the attempt was counted under, if any.
    device: Option<KnownDevice>,
    now: Timestamp,
}

/// Why a login was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogInError {
    /// The same answer for an unknown username and a wrong password, so
    /// nobody learns which usernames exist. `account` is the account the
    /// username belongs to, when there is one: only for the server's logs
    /// (E19-1, D64), never for the answer.
    InvalidCredentials {
        account: Option<AccountId>,
    },
    /// Too many attempts in a row for this username (E1-11): no password is
    /// checked until `retry_at`. The same answer whether or not an account
    /// has the username, and whether or not the password was right.
    TooManyAttempts {
        retry_at: Timestamp,
    },
    /// The password is right, but the person deactivated the account
    /// (E1-10): they may reactivate it with [`super::ReactivateAccount`].
    /// Only whoever knows the password learns it.
    AccountDeactivated,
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
///
/// Attempts are counted per username, or, when they come with the mark of a
/// device where the account already logged in, in that device's own count
/// (OWASP's device cookie). So failing on purpose with somebody's username
/// never makes them wait on their known devices. The mark never logs anybody
/// in: the password is always checked.
///
/// Failed attempts emit no event (as D28 for the counts): the event log is
/// append-only and must not grow with an attacker's attempts.
pub struct LogIn<'a, A, S, L, K, H, T, E, C, G> {
    accounts: &'a A,
    sessions: &'a S,
    attempts: &'a L,
    devices: &'a K,
    hasher: &'a H,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    policy: SessionPolicy,
    throttle: LoginThrottlePolicy,
}

impl<'a, A, S, L, K, H, T, E, C, G> LogIn<'a, A, S, L, K, H, T, E, C, G>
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
        policy: SessionPolicy,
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
            policy,
            throttle,
        }
    }

    pub async fn execute(&self, command: LogInCommand) -> Result<LoggedIn, LogInError> {
        let checked = self.check_password(&command).await?;
        if !checked.account.is_active() {
            return Err(LogInError::AccountDeactivated);
        }
        self.start_session(checked, command.device.as_deref()).await
    }

    /// Counts the attempt and checks the password. The account may be
    /// deactivated: whoever calls decides what then.
    pub(super) async fn check_password(
        &self,
        command: &LogInCommand,
    ) -> Result<CheckedPassword, LogInError> {
        let now = self.clock.now();
        // A text that breaks the username rules cannot be anybody's: it
        // checks nothing, so there is nothing to count either.
        let Ok(username) = Username::new(&command.username) else {
            self.spend_as_long_as_a_check();
            return Err(LogInError::InvalidCredentials { account: None });
        };
        // With a mark, the account is needed first, to tell whether the mark
        // is one of its devices. Both lookups are made whether or not it is,
        // so a mark of another account, made up or expired, reveals nothing.
        let (mut device, mut account) = match &command.device_token {
            Some(token) => {
                let found = self
                    .devices
                    .find_by_token_hash(&self.tokens.hash(token))
                    .await?;
                let account = self.accounts.find_by_username(&username).await?;
                let owner = account.as_ref().map(Account::id);
                (applicable(found, owner, now), Some(account))
            }
            None => (None, None),
        };

        // Counted before the password is checked, and atomically, so attempts
        // made at the same time cannot all slip under the limit. Usernames
        // with no account are counted the same way, so the answers never
        // tell who has one.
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
                // No mark that counts, or its device was forgotten meanwhile:
                // the count of the username, as if no mark had come.
                device = None;
                self.attempts
                    .register_attempt(&username, now, self.throttle)
                    .await?
            }
        };
        if let AttemptDecision::Locked { until } = decision {
            // Nothing is hashed: the wait is the same for everybody, so
            // answering at once reveals nothing, and an attacker makes the
            // server spend nothing.
            return Err(LogInError::TooManyAttempts { retry_at: until });
        }
        let account = match account.take() {
            Some(account) => account,
            None => self.accounts.find_by_username(&username).await?,
        };
        // The local account has no password (D63): it answers like a wrong
        // one, just as late.
        let Some(account) = account else {
            self.spend_as_long_as_a_check();
            return Err(LogInError::InvalidCredentials { account: None });
        };
        let rejected = LogInError::InvalidCredentials {
            account: Some(account.id()),
        };
        let Some(password_hash) = account.password_hash() else {
            self.spend_as_long_as_a_check();
            return Err(rejected);
        };
        if !self.hasher.verify(&command.password, password_hash)? {
            return Err(rejected);
        }
        // The right password starts again the count it was made under. From
        // a known device that is the device's own (reset below), never the
        // username's: those failures may be somebody else's, and wiping them
        // each time the owner logs in would hand that somebody five more
        // guesses. Without a device, a failure stored at the same time may be
        // wiped with it: one attempt less for the attacker to count, never a
        // wait for the person who just proved who they are.
        if device.is_none() {
            self.attempts.clear(account.username()).await?;
        } else if let Some(known) = device.as_ref().filter(|_| !account.is_active()) {
            // No session follows to mark the device used.
            self.used(known.id(), now).await;
        }
        Ok(CheckedPassword {
            account,
            device,
            now,
        })
    }

    /// Starts the session of whoever just gave the right password.
    pub(super) async fn start_session(
        &self,
        checked: CheckedPassword,
        device_name: Option<&str>,
    ) -> Result<LoggedIn, LogInError> {
        let CheckedPassword {
            account,
            device,
            now,
        } = checked;
        let token = self.tokens.generate()?;
        let (session, event) = Session::start(
            SessionId::new(self.ids.generate()),
            self.ids.generate(),
            account.id(),
            self.tokens.hash(token.expose()),
            device_name.and_then(DeviceName::new),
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

        let device_token = match device {
            Some(known) => {
                self.used(known.id(), now).await;
                None
            }
            None => self.remember_device(account.id(), now).await,
        };

        Ok(LoggedIn {
            session_id: session.id(),
            token,
            expires_at: session.expires_at(),
            device_token,
        })
    }

    /// The device the login came from starts its count again and stays
    /// known for longer. Best effort, as everything after the session is
    /// stored: the person is already logged in, and a count left behind only
    /// makes their own wrong passwords wait a little more.
    async fn used(&self, device: KnownDeviceId, now: Timestamp) {
        let _ = self.devices.mark_used(device, now).await;
    }

    /// Makes the device the login came from a known device of the account,
    /// and hands out its mark. Best effort: if it cannot be stored, the
    /// device stays unknown and the next login tries again.
    async fn remember_device(&self, account_id: AccountId, now: Timestamp) -> Option<SessionToken> {
        let token = self.tokens.generate().ok()?;
        let (device, event) = KnownDevice::add(
            KnownDeviceId::new(self.ids.generate()),
            self.ids.generate(),
            account_id,
            self.tokens.hash(token.expose()),
            now,
        );
        let forgotten = self
            .devices
            .save_new(&device, std::slice::from_ref(&event), self.ids)
            .await
            .ok()?;
        // Best effort: the events are already stored.
        for event in std::iter::once(event).chain(forgotten) {
            let _ = self.events.publish(event).await;
        }
        Some(token)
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

/// The device of a mark, if the mark counts for the account `owner` at
/// `now`: it is stored, still valid and of that account. Otherwise the mark
/// is treated as if it had not come.
pub(super) fn applicable(
    device: Option<KnownDevice>,
    owner: Option<AccountId>,
    now: Timestamp,
) -> Option<KnownDevice> {
    device.filter(|device| Some(device.account_id()) == owner && device.is_valid_at(now))
}
