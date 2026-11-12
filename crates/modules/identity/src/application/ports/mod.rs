//! Output ports of the identity module: traits the use cases depend on.
//!
//! Adapters implement them: in-memory ones for tests, SQL ones for
//! production.
//!
//! I/O ports are asynchronous. They are declared as `fn -> impl Future + Send`
//! (implementors can simply write `async fn`) so the futures can run on a
//! multi-threaded server without an extra dependency.
//!
//! The clock and the identifier generator are ports too, but they are shared
//! by every module, so their traits live in the kernel.

use std::future::Future;

use crate::domain::{
    Account, AccountId, IdentityEvent, Password, PasswordHash, PasswordReset, Session, SessionId,
    SessionToken, SessionTokenHash, TeamCode, Username,
};

/// Failure of the storage behind a port (database down, disk full...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What happened when trying to save the first account of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFirstOutcome {
    Saved,
    /// The server already had an account, so nothing was saved.
    NotFirst,
}

/// What happened when trying to save an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    /// Another account already has that username, so nothing was saved.
    UsernameTaken,
    /// Another account already has that email, so nothing was saved. When
    /// both are taken, the answer is [`Self::UsernameTaken`].
    EmailTaken,
    /// The stored account changed its password after this copy was read, so
    /// nothing was saved.
    Stale,
}

/// Persistence of accounts, and of the team code that is created with the
/// first of them.
pub trait AccountRepository {
    /// Number of accounts in the server, active or not.
    ///
    /// The answer can be stale by the time it is used: never decide on it
    /// alone whether an account is the first one, use [`Self::save_first`].
    fn count(&self) -> impl Future<Output = Result<u64, StorageError>> + Send;

    fn find_by_id(
        &self,
        id: AccountId,
    ) -> impl Future<Output = Result<Option<Account>, StorageError>> + Send;

    fn find_by_username(
        &self,
        username: &Username,
    ) -> impl Future<Output = Result<Option<Account>, StorageError>> + Send;

    /// Saves a new account, or the changes of one that already exists,
    /// together with the events that change produced.
    ///
    /// Account and events are stored in one transaction: either all of them
    /// are saved or none is. A refused save stores no event.
    ///
    /// An email belongs to one account only, too, with the same guarantee.
    ///
    /// A username belongs to one account only. The check and the save are
    /// one atomic operation: when several accounts with the same username
    /// are saved at the same time, exactly one gets [`SaveOutcome::Saved`].
    ///
    /// A copy read before a password change never overwrites it. An account
    /// that already exists is only updated in two cases: the stored one has
    /// the credential version and the password hash of `account` (the
    /// password is not changing), or it is exactly one version behind
    /// (`account` is changing the password it was read with). Otherwise the
    /// answer is [`SaveOutcome::Stale`].
    /// The check and the save are one atomic operation here too: when two
    /// password changes of one account are saved at the same time, exactly
    /// one gets [`SaveOutcome::Saved`].
    fn save(
        &self,
        account: &Account,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<SaveOutcome, StorageError>> + Send;

    /// Saves the first account of the server, with its events and the team
    /// code the rest of the team will register with, only if the server has
    /// no account yet. All of it is stored in one transaction, as in
    /// [`Self::save`].
    ///
    /// The check and the save are one atomic operation: when several run at
    /// the same time, exactly one gets [`SaveFirstOutcome::Saved`].
    fn save_first(
        &self,
        account: &Account,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<SaveFirstOutcome, StorageError>> + Send;

    /// Every account of the server, active or not, in no particular order.
    fn list(&self) -> impl Future<Output = Result<Vec<Account>, StorageError>> + Send;

    /// The team code of the server; none until the first account exists.
    fn team_code(&self) -> impl Future<Output = Result<Option<TeamCode>, StorageError>> + Send;
}

/// Failure of a security adapter: the random source of the system failed,
/// or a stored password hash cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityError {
    pub message: String,
}

/// One-way password hashing (Argon2id in production).
///
/// Hashing is slow on purpose, to make guessing expensive.
pub trait PasswordHasher {
    fn hash(&self, password: &Password) -> Result<PasswordHash, SecurityError>;

    /// Whether `plaintext` is the password that produced `hash`.
    ///
    /// It takes the text as typed, not a [`Password`]: the policy applies when
    /// a password is chosen, never when it is used, so a password chosen
    /// before a stricter policy keeps working. An error means the stored hash
    /// cannot be read, never that the password is wrong.
    fn verify(&self, plaintext: &str, hash: &PasswordHash) -> Result<bool, SecurityError>;
}

/// Source of new team codes (random in production). Use cases ask a
/// generator instead of creating them so tests can fix their value.
pub trait TeamCodeGenerator {
    fn generate(&self) -> Result<TeamCode, SecurityError>;
}

/// Creates secret tokens and hashes them: those of sessions, and the
/// one-time codes to reset a password (E1-6), which are the same kind of
/// secret.
pub trait SessionTokens {
    /// A new token, impossible to guess.
    fn generate(&self) -> Result<SessionToken, SecurityError>;

    /// The hash under which a token is stored and searched. Always the same
    /// for the same token, and fast: it runs on every request.
    fn hash(&self, token: &str) -> SessionTokenHash;
}

/// What happened when trying to save a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveSessionOutcome {
    /// The session and its events are stored.
    Saved,
    /// The stored session was already revoked, so nothing was saved, not
    /// even the events: they must not be published either.
    AlreadyRevoked,
}

/// Persistence of sessions.
pub trait SessionRepository {
    fn find_by_id(
        &self,
        id: SessionId,
    ) -> impl Future<Output = Result<Option<Session>, StorageError>> + Send;

    fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> impl Future<Output = Result<Option<Session>, StorageError>> + Send;

    /// Every session of the account, whatever its status.
    fn list_by_account(
        &self,
        account_id: AccountId,
    ) -> impl Future<Output = Result<Vec<Session>, StorageError>> + Send;

    /// Saves a new session, or the changes of one that already exists,
    /// together with the events that change produced, in one transaction.
    /// Two sessions never share a token hash: trying it is an error and
    /// stores nothing.
    ///
    /// A session may be stored after the password it was checked against has
    /// changed: that is not refused here, the session simply never works
    /// (see `Session::credential_version`).
    ///
    /// The credential version of a stored session never goes back: saving a
    /// copy with an older one keeps the newer, and stores the rest. This
    /// keeps a copy read before a password change from leaving out the
    /// session the password was changed from.
    ///
    /// Revocation is final: once a revoked session is stored, saving it again
    /// changes nothing, stores none of the events and answers
    /// [`SaveSessionOutcome::AlreadyRevoked`]. This keeps an older copy, read
    /// before the session was closed, from bringing it back.
    fn save(
        &self,
        session: &Session,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<SaveSessionOutcome, StorageError>> + Send;
}

/// Persistence of the one-time codes to reset a password (E1-6).
pub trait PasswordResetRepository {
    fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> impl Future<Output = Result<Option<PasswordReset>, StorageError>> + Send;

    /// Saves a new code, or the changes of one that already exists, together
    /// with the events that change produced, in one transaction. Two codes
    /// never share a token hash: trying it is an error and stores nothing.
    ///
    /// Using a code is final: once a used code is stored, saving it again
    /// changes nothing and stores none of the events.
    fn save(
        &self,
        reset: &PasswordReset,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Tells whoever listens, right now, that an event happened (real time,
/// notifications...).
///
/// The event is already stored when this is called: the repository saved it
/// with the change that produced it. Delivery here is best effort.
pub trait EventPublisher {
    fn publish(
        &self,
        event: IdentityEvent,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;
}
