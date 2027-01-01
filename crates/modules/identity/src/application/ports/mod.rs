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

use ceiba_kernel::{IdGenerator, Timestamp};

use crate::domain::{
    AccessToken, AccessTokenId, Account, AccountId, AttemptDecision, IdentityEvent, KnownDevice,
    KnownDeviceId, LoginAttempts, LoginThrottlePolicy, Organization, OrganizationId,
    OrganizationMember, OwnershipTransfer, OwnershipTransferId, Password, PasswordHash,
    PasswordReset, Session, SessionId, SessionToken, SessionTokenHash, TeamCode, Username,
};

/// Failure of the storage behind a port (database down, disk full...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What happened when trying to save the changes of an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    /// Another account already has that email, so nothing was saved.
    EmailTaken,
    /// The stored account changed after this copy was read (its password,
    /// or whether it is active), or it is not stored at all, so nothing was
    /// saved.
    Stale,
}

/// Persistence of accounts. An account is born together with its first
/// membership, through [`OrganizationRepository`]; this port reads accounts
/// and saves their changes.
pub trait AccountRepository {
    fn find_by_id(
        &self,
        id: AccountId,
    ) -> impl Future<Output = Result<Option<Account>, StorageError>> + Send;

    fn find_by_username(
        &self,
        username: &Username,
    ) -> impl Future<Output = Result<Option<Account>, StorageError>> + Send;

    /// Saves the changes of an account that is already stored, together with
    /// the events that change produced. It never creates an account: one
    /// that is not stored gets [`SaveOutcome::Stale`] and nothing is saved.
    /// The username never changes here.
    ///
    /// Account and events are stored in one transaction: either all of them
    /// are saved or none is. A refused save stores no event.
    ///
    /// An email belongs to one account only: a change to an email that
    /// another account has gets [`SaveOutcome::EmailTaken`].
    ///
    /// A copy read before a password change never overwrites it. The stored
    /// account is only updated in two cases: it has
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

    /// Saves a password set with a one-time code (E1-6), as [`Self::save`],
    /// unless the account is the Owner of an organization, whose password
    /// nobody else may reset (D22): then the answer is
    /// [`SaveOutcome::Stale`] and nothing is saved.
    ///
    /// `memberships` are the ones of the account the code was checked
    /// against. The answer is [`SaveOutcome::Stale`] too when the account
    /// has since joined, or was readmitted in, another organization
    /// (E18-2): the code would reach into one it was not issued for. A
    /// membership expelled in between stops nothing; one the person left on
    /// their own in between does (E18-9).
    ///
    /// Both checks are part of the same atomic operation: of a reset and an
    /// accepted transfer of the ownership to the same person at the same
    /// time ([`OrganizationRepository::save_ownership_handover`]), or of a
    /// reset and the person joining another organization
    /// ([`OrganizationRepository::save_joined_member`]), exactly one is
    /// saved.
    fn save_password_reset(
        &self,
        account: &Account,
        memberships: &[OrganizationMember],
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<SaveOutcome, StorageError>> + Send;

    /// Saves an account that was deactivated or reactivated (E1-10), as
    /// [`Self::save`], together with all its memberships and the events, in
    /// one transaction.
    ///
    /// The memberships stored for the account must be exactly these, each
    /// one revision behind; otherwise the answer is [`SaveOutcome::Stale`]
    /// and nothing is saved. That check is part of the same atomic
    /// operation: of a deactivation and an accepted transfer of the
    /// ownership to the same person at the same time
    /// ([`OrganizationRepository::save_ownership_handover`]), exactly one is
    /// saved, so no Owner is ever left with their account deactivated. The
    /// same goes for joining another organization at that moment
    /// ([`OrganizationRepository::save_joined_member`]). Only
    /// the revision and the instant of each membership change. A membership
    /// of another account is an error.
    fn save_activation(
        &self,
        account: &Account,
        memberships: &[OrganizationMember],
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<SaveOutcome, StorageError>> + Send;

    /// The accounts with these identifiers that are stored, in no
    /// particular order. Identifiers of no account are left out.
    fn find_by_ids(
        &self,
        ids: &[AccountId],
    ) -> impl Future<Output = Result<Vec<Account>, StorageError>> + Send;
    /// The local account of local mode (D63): the one without a password.
    /// `None` until the local workspace is opened, and always on a server,
    /// which never creates one. A workspace has one at most; were there
    /// several, the first created is the answer.
    fn find_local(&self) -> impl Future<Output = Result<Option<Account>, StorageError>> + Send;
}

/// What happened when trying to found the first organization of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundingOutcome {
    Saved,
    /// The server already has an organization, so nothing was saved.
    NotFirst,
    /// Another account already has that username, so nothing was saved.
    UsernameTaken,
    /// Another account already has that email, so nothing was saved. When
    /// both are taken, the answer is [`Self::UsernameTaken`].
    EmailTaken,
}

/// What happened when trying to register an account as a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterMemberOutcome {
    Saved,
    /// Another account already has that username, so nothing was saved.
    UsernameTaken,
    /// Another account already has that email, so nothing was saved. When
    /// both are taken, the answer is [`Self::UsernameTaken`].
    EmailTaken,
    /// The organization no longer has the team code the account was
    /// admitted with: it was regenerated in between (E1-8). Nothing was
    /// saved. It is checked first, so the answer says nothing about the
    /// username or the email.
    TeamCodeReplaced,
}

/// What happened when an account that exists tried to found one more
/// organization (E18-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundAnotherOutcome {
    Saved,
    /// The account changed after this copy was read: its password, or it
    /// was deactivated. Nothing was saved.
    Stale,
    /// The account already owns as many organizations as it may. Nothing was
    /// saved.
    TooMany,
}

/// What happened when an account that exists tried to join an organization
/// (E18-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOutcome {
    Saved,
    /// The account changed after this copy was read: its password, or it
    /// was deactivated. Nothing was saved.
    Stale,
    /// The organization no longer has the team code the account was
    /// admitted with (E1-8). Nothing was saved.
    TeamCodeReplaced,
    /// The account already has a membership there, expelled or not, and it
    /// stays as it was. Nothing was saved.
    AlreadyMember,
}

/// What happened when trying to save the changes of a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveMemberOutcome {
    Saved,
    /// The stored member is not exactly one revision behind this copy: it
    /// changed after this copy was read, or it is not stored at all. Nothing
    /// was saved.
    Stale,
}

/// What happened when trying to save the changes of an organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOrganizationOutcome {
    Saved,
    /// The stored organization is not exactly one revision behind this
    /// copy: it changed after this copy was read, or it is not stored at
    /// all. Or the actor's authority changed in the meantime: its
    /// membership (expelled, or any other change) or its account
    /// (deactivated). Nothing was saved.
    Stale,
}

/// Persistence of organizations and their members (D22).
///
/// An account and its first membership are born together, so
/// [`Self::save_founding`] and [`Self::register_member`] also store the new
/// account, in the same transaction. An account that exists gets one more
/// membership with [`Self::save_another_founding`] or
/// [`Self::save_joined_member`].
pub trait OrganizationRepository {
    /// Saves the first organization of the server: the new account of its
    /// founder, the organization with its team code, its Owner and the
    /// events, in one transaction, and only if the server has no
    /// organization yet. Either all of it is stored or nothing is.
    ///
    /// The check and the save are one atomic operation: when several run at
    /// the same time, exactly one gets [`FoundingOutcome::Saved`].
    fn save_founding(
        &self,
        account: &Account,
        organization: &Organization,
        owner: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<FoundingOutcome, StorageError>> + Send;

    /// Saves a new account together with its membership of an organization
    /// that is already stored, and the events, in one transaction.
    ///
    /// `team_code` is the code the account was admitted with. It is checked
    /// in the same transaction: if the organization no longer has it, the
    /// answer is [`RegisterMemberOutcome::TeamCodeReplaced`] and nothing is
    /// stored. A registration that read the code before it was regenerated
    /// is never saved after the regeneration (E1-8).
    ///
    /// A username and an email belong to one account only; when several
    /// accounts with the same one are registered at the same time, exactly
    /// one gets [`RegisterMemberOutcome::Saved`].
    fn register_member(
        &self,
        account: &Account,
        member: &OrganizationMember,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<RegisterMemberOutcome, StorageError>> + Send;

    /// Saves one more organization, founded by an account that is already
    /// stored, with its team code, its Owner and the events, in one
    /// transaction (E18-1).
    ///
    /// Everything is checked in that same atomic operation: the stored
    /// account is active and has the credential version of `account`, and
    /// owns fewer organizations than `max_owned`. When both fail, the answer
    /// is [`FoundAnotherOutcome::Stale`]. Of several foundings of one
    /// account at the same time, no more than the ones that fit are saved.
    /// An Owner of another account or of another organization is an error,
    /// and so is a team code that another organization has.
    fn save_another_founding(
        &self,
        account: &Account,
        organization: &Organization,
        owner: &OrganizationMember,
        max_owned: u32,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<FoundAnotherOutcome, StorageError>> + Send;

    /// Saves the membership of an account that is already stored in one more
    /// organization, and the events, in one transaction (E18-2).
    ///
    /// Everything is checked in that same atomic operation: the stored
    /// account is active and has the credential version of `account`, the
    /// organization still has `team_code`, and the account has no membership
    /// there yet, or it left and `member` is exactly one revision ahead of
    /// the stored one (E18-9); otherwise the answer is
    /// [`JoinOutcome::AlreadyMember`]. When several answers fit, the first in that order is
    /// given. A member of another account is an error, and so is an
    /// organization that is not stored.
    fn save_joined_member(
        &self,
        account: &Account,
        member: &OrganizationMember,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<JoinOutcome, StorageError>> + Send;

    fn find_by_id(
        &self,
        id: OrganizationId,
    ) -> impl Future<Output = Result<Option<Organization>, StorageError>> + Send;

    /// Whether the server already has an organization (D36): the interface
    /// asks before anyone signs in, to offer founding only on a new server.
    fn has_any(&self) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Saves the changes of an organization that is already stored, with
    /// the events they produced, in one transaction. Its members are not
    /// touched.
    ///
    /// Optimistic locking, as with members: the organization is only
    /// updated when the stored one is exactly one revision behind
    /// `organization`; otherwise the answer is
    /// [`SaveOrganizationOutcome::Stale`] and nothing is stored. The check
    /// and the save are one atomic operation.
    ///
    /// `actor` is the membership the change was authorized with. It is
    /// checked in the same transaction too: the stored membership must still
    /// be at that revision and not expelled, and its account active, or the
    /// answer is [`SaveOrganizationOutcome::Stale`]. Whoever is expelled,
    /// changes role or is deactivated while acting never gets the change
    /// saved with the authority they no longer have. A membership of
    /// another organization is an error.
    ///
    /// Team codes are unique in the server: a team code that another
    /// organization has is an error and stores nothing.
    fn save_organization(
        &self,
        organization: &Organization,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<SaveOrganizationOutcome, StorageError>> + Send;

    /// The organization whose team code is this one. Team codes are unique
    /// in the server.
    fn find_by_team_code(
        &self,
        team_code: &TeamCode,
    ) -> impl Future<Output = Result<Option<Organization>, StorageError>> + Send;

    /// The membership of the account in the organization, if it has one.
    fn find_member(
        &self,
        organization_id: OrganizationId,
        account_id: AccountId,
    ) -> impl Future<Output = Result<Option<OrganizationMember>, StorageError>> + Send;

    /// Every member of the organization, in no particular order.
    fn list_members(
        &self,
        organization_id: OrganizationId,
    ) -> impl Future<Output = Result<Vec<OrganizationMember>, StorageError>> + Send;

    /// Every membership of the account, in any organization, in no
    /// particular order.
    fn memberships_of(
        &self,
        account_id: AccountId,
    ) -> impl Future<Output = Result<Vec<OrganizationMember>, StorageError>> + Send;

    /// Saves the changes of a member that is already stored, with the events
    /// they produced, in one transaction.
    ///
    /// Optimistic locking: the member is only updated when the stored one is
    /// exactly one revision behind `member`; otherwise the answer is
    /// [`SaveMemberOutcome::Stale`] and nothing is stored. The check and the
    /// save are one atomic operation: of two saves of the same revision at the
    /// same time, exactly one gets [`SaveMemberOutcome::Saved`].
    ///
    /// `actor` is the membership the change was authorized with, as in
    /// [`Self::save_organization`], and it is checked in the same atomic
    /// operation: the stored membership must still be at that revision and
    /// not expelled, and its account active, or the answer is
    /// [`SaveMemberOutcome::Stale`] and nothing is stored. The check reads
    /// the stored rows as they are before this change, so an actor that
    /// changes its own membership passes it with the copy it read. When two
    /// changes are saved at the same time and each one's actor is the
    /// other's member (two Admins expelling each other), exactly one gets
    /// [`SaveMemberOutcome::Saved`]; neither waits for the other forever. A
    /// membership of another organization is an error. `None` is only for
    /// a change that no member makes (no use case has one; tests do).
    ///
    /// An organization has exactly one Owner (E3-3): a save that would make
    /// a second one, or that gives the Owner another role and so would leave
    /// the organization without one, is an error and stores nothing. The
    /// check is part of the same atomic operation.
    fn save_member(
        &self,
        member: &OrganizationMember,
        actor: Option<&OrganizationMember>,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<SaveMemberOutcome, StorageError>> + Send;

    /// The transfer of ownership stored for the organization, if there is
    /// one, whether or not it still counts (E18-5). An organization has one
    /// at most.
    fn find_ownership_transfer(
        &self,
        organization_id: OrganizationId,
    ) -> impl Future<Output = Result<Option<OwnershipTransfer>, StorageError>> + Send;

    /// Saves a new transfer of ownership, with its events, in one atomic
    /// operation, in the place of the one with the identifier `replaced`, if
    /// one is given.
    ///
    /// Nothing is stored, and the answer is [`TransferOutcome::Stale`], when
    /// the organization has any other transfer, or when `owner` or
    /// `recipient` are not the stored memberships any more: at the same
    /// revision, not expelled and with their accounts active, as the actor
    /// of [`Self::save_member`], and the recipient with the credential
    /// version the transfer carries. Of two offers at the same time exactly one
    /// gets [`TransferOutcome::Saved`]. A transfer that is not between these
    /// two members is an error.
    fn save_ownership_offer(
        &self,
        transfer: &OwnershipTransfer,
        replaced: Option<OwnershipTransferId>,
        owner: &OrganizationMember,
        recipient: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<TransferOutcome, StorageError>> + Send;

    /// Deletes a transfer that ends without a new Owner (cancelled or
    /// rejected), with its events, in one atomic operation. It answers
    /// [`TransferOutcome::Stale`], and stores nothing, when the transfer is
    /// not stored any more or `actor`, who ends it, changed, as in
    /// [`Self::save_member`].
    fn end_ownership_transfer(
        &self,
        transfer: OwnershipTransferId,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<TransferOutcome, StorageError>> + Send;

    /// Saves an accepted transfer: both members with their new roles, the
    /// events, and the transfer deleted, all in one atomic operation. It is
    /// the only way the Owner of an organization changes.
    ///
    /// It answers [`TransferOutcome::Stale`], and stores nothing, unless the
    /// transfer is still stored, each stored member is exactly one revision
    /// behind the given one, `previous_owner` is stored as the Owner, and
    /// `new_owner`, who accepts, is stored not expelled and with an active
    /// account that still has the credential version the stored transfer
    /// carries. Members of different organizations, or with roles other than
    /// Admin and Owner, are an error.
    fn save_ownership_handover(
        &self,
        transfer: OwnershipTransferId,
        previous_owner: &OrganizationMember,
        new_owner: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<TransferOutcome, StorageError>> + Send;
}

/// What happened when trying to save a step of a transfer of ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferOutcome {
    Saved,
    /// The transfer, or a member it depends on, changed after it was read,
    /// so nothing was saved.
    Stale,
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

    /// Deletes every session that [`Session::is_forgettable`] at `now`, so
    /// the storage does not keep them forever. No event: they ended long
    /// before.
    fn forget_ended(&self, now: Timestamp)
    -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Persistence of personal tokens (E1-12).
pub trait AccessTokenRepository {
    fn find_by_id(
        &self,
        id: AccessTokenId,
    ) -> impl Future<Output = Result<Option<AccessToken>, StorageError>> + Send;

    fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> impl Future<Output = Result<Option<AccessToken>, StorageError>> + Send;

    /// Those of a person in an organization, whatever their status.
    fn list(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Vec<AccessToken>, StorageError>> + Send;

    /// Stores a new token and its event, in one transaction. Two tokens
    /// never share a hash: trying it is an error and stores nothing.
    fn add(
        &self,
        token: &AccessToken,
        event: &IdentityEvent,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Stores the revocation of a token and its event, in one transaction.
    /// `false`, with nothing stored, if it was already revoked: then the
    /// event must not be published either.
    fn revoke(
        &self,
        token: &AccessToken,
        event: &IdentityEvent,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Deletes every token that [`AccessToken::is_forgettable`] at `now`.
    /// No event: they ended long before.
    fn forget_ended(&self, now: Timestamp)
    -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// What happened when trying to store a code that was just issued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveIssuedResetOutcome {
    Saved,
    /// The authority of whoever issued it changed in the meantime: its
    /// membership (expelled, or any other change) or its account
    /// (deactivated). Nothing was saved.
    Stale,
}

/// Persistence of the one-time codes to reset a password (E1-6).
///
/// It belongs to the same storage as [`OrganizationRepository`]: issuing a
/// code checks, in the same transaction, the membership of whoever issues
/// it.
pub trait PasswordResetRepository {
    fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> impl Future<Output = Result<Option<PasswordReset>, StorageError>> + Send;

    /// Stores a code that was just issued, together with its events, in
    /// one transaction. Two codes never share a token hash, nor an
    /// identifier: trying it is an error and stores nothing.
    ///
    /// `actor` is the membership of whoever issued it (`issued_by`), as it
    /// was when it was authorized. It is checked in the same atomic
    /// operation, as in [`OrganizationRepository::save_organization`]: the
    /// stored membership must still be at that revision and not expelled,
    /// and its account active, or the answer is
    /// [`SaveIssuedResetOutcome::Stale`] and nothing is stored. A
    /// membership of another account than the issuer is an error.
    fn save_issued(
        &self,
        reset: &PasswordReset,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<SaveIssuedResetOutcome, StorageError>> + Send;

    /// Saves the changes of a code, together with the events that change
    /// produced, in one transaction. Two codes never share a token hash:
    /// trying it is an error and stores nothing. A code that is not stored
    /// yet is stored as it is, with no check of who issued it: issuing goes
    /// through [`Self::save_issued`].
    ///
    /// Using a code is final: once a used code is stored, saving it again
    /// changes nothing and stores none of the events.
    fn save(
        &self,
        reset: &PasswordReset,
        events: &[IdentityEvent],
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Deletes every code that [`PasswordReset::is_forgettable`] at `now`, so
    /// the storage does not keep them forever. No event: they ended long
    /// before.
    fn forget_ended(&self, now: Timestamp)
    -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Storage of the consecutive login attempts of each username (E1-11).
///
/// It keeps a guard, not business state: the records carry no event, and
/// losing one only lets an attacker try a few more passwords. The rule that
/// decides is [`LoginAttempts::register`]; the adapter applies it, it never
/// reimplements it.
pub trait LoginAttemptRepository {
    /// Counts an attempt to log in as `username` at `now` and answers whether
    /// it may go on: reads the stored record, applies
    /// [`LoginAttempts::register`] to it, stores the record that answers (or
    /// leaves it as it is when it answers none) and returns the decision.
    ///
    /// All of that is one atomic operation: two calls for the same username
    /// never start from the same stored record. Of N calls at the same time
    /// for a username with no record, and a threshold of 5, exactly 5 answer
    /// [`AttemptDecision::Allowed`]. Calls for different usernames do not
    /// affect each other.
    fn register_attempt(
        &self,
        username: &Username,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> impl Future<Output = Result<AttemptDecision, StorageError>> + Send;

    /// Forgets the record of `username`, after the right password: the count
    /// starts again from zero. Forgetting a username with no record is not
    /// an error.
    fn clear(&self, username: &Username) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Deletes every record that [`LoginAttempts::is_idle`] at `now`, so the
    /// storage does not grow with every username anybody ever typed.
    ///
    /// A [`Self::register_attempt`] running at the same time is seen whole or
    /// not at all: a record it turns into a non-idle one is never deleted.
    fn forget_idle(
        &self,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// The stored record of `username`, if any.
    fn find(
        &self,
        username: &Username,
    ) -> impl Future<Output = Result<Option<LoginAttempts>, StorageError>> + Send;
}

/// Persistence of the known devices of each account (E1-11).
///
/// It belongs to the same storage as accounts: a device belongs to one. The
/// rules that decide are those of [`KnownDevice`]; the adapter applies them,
/// it never reimplements them.
///
/// Failed attempts emit no event, as with [`LoginAttemptRepository`]: the
/// event log is append-only and must not grow with an attacker's attempts.
/// Adding and forgetting a device do, and their events are stored in the
/// same atomic operation as the change. The forgotten devices' events are
/// built here, with [`KnownDevice::forget`] and identifiers from `ids`,
/// because only the storage knows, atomically, which devices it deleted.
pub trait KnownDeviceRepository {
    /// The device whose mark has this hash, whatever its age.
    fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> impl Future<Output = Result<Option<KnownDevice>, StorageError>> + Send;

    /// Counts an attempt to log in from the device at `now` and answers
    /// whether it may go on: reads the stored device, applies
    /// [`KnownDevice::register_attempt`] to it, stores its count and returns
    /// the decision. `None` when the device is no longer stored: nothing is
    /// counted, and the caller counts the attempt for the username instead.
    ///
    /// All of that is one atomic operation on that device: of N calls at the
    /// same time on a device with no attempts, and a threshold of 5, exactly
    /// 5 answer [`AttemptDecision::Allowed`]. Neither the other devices nor
    /// the records of [`LoginAttemptRepository`] are touched.
    fn register_attempt(
        &self,
        device_id: KnownDeviceId,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> impl Future<Output = Result<Option<AttemptDecision>, StorageError>> + Send;

    /// Stores a new device together with `events` (those of
    /// [`KnownDevice::add`]) and, if the account then has more than
    /// [`KnownDevice::MAX_PER_ACCOUNT`], forgets those
    /// [`KnownDevice::beyond_the_maximum`] with an event each,
    /// [`KnownDevice::forget`] at the new device's `created_at`. Returns the
    /// events of the forgotten devices, already stored, to publish them.
    ///
    /// All of it is one atomic operation per account: two calls at the same
    /// time for one account never leave it more than the maximum. Two
    /// devices never share a token hash nor an identifier, and an event is
    /// never stored twice: trying it is an error and stores nothing.
    fn save_new<G: IdGenerator + Sync>(
        &self,
        device: &KnownDevice,
        events: &[IdentityEvent],
        ids: &G,
    ) -> impl Future<Output = Result<Vec<IdentityEvent>, StorageError>> + Send;

    /// The right password was entered from the device: applies
    /// [`KnownDevice::used_at`] to the stored one, atomically. A device that
    /// is no longer stored is not an error, and is not stored again.
    fn mark_used(
        &self,
        device_id: KnownDeviceId,
        now: Timestamp,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Forgets every device of the account except `except`, if given: deletes
    /// them and stores an event [`KnownDevice::forget`] at `now` for each one
    /// actually deleted, in one atomic operation. Returns those events,
    /// already stored, to publish them. A device added at the same time is
    /// either forgotten or added after, never left half done.
    fn forget_all_of<G: IdGenerator + Sync>(
        &self,
        account_id: AccountId,
        except: Option<KnownDeviceId>,
        now: Timestamp,
        ids: &G,
    ) -> impl Future<Output = Result<Vec<IdentityEvent>, StorageError>> + Send;

    /// Every stored device of the account, valid or not, in no particular
    /// order.
    fn list_of(
        &self,
        account_id: AccountId,
    ) -> impl Future<Output = Result<Vec<KnownDevice>, StorageError>> + Send;

    /// Deletes every device that is not [`KnownDevice::is_valid_at`] `now`,
    /// so the storage does not keep them forever. No event: they stopped
    /// counting by the passing of time, not by this. A
    /// [`Self::mark_used`] running at the same time is seen whole or not at
    /// all: a device it keeps valid is never deleted.
    fn forget_unused(
        &self,
        now: Timestamp,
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
