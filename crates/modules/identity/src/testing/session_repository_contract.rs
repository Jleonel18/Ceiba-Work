//! Contract of [`SessionRepository`]: what every adapter must do, whatever
//! its storage.
//!
//! Each function is one case and expects empty repositories. A session
//! belongs to an account, so the cases first store the accounts they need, with
//! a membership, through the organization repository of the same storage.
//!
//! The port has no way to read events back, so the cases about events take
//! `stored_event_ids`, as in the account repository contract.

use ceiba_kernel::{Id, Timestamp};

use super::seed::store_account;
use crate::application::ports::{OrganizationRepository, SaveSessionOutcome, SessionRepository};
use crate::domain::{
    Account, AccountId, DeviceName, Email, IdentityEvent, PasswordHash, Session, SessionId,
    SessionPolicy, SessionTokenHash, Username,
};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.123Z").unwrap()
}

fn later(days: u64) -> Timestamp {
    now().saturating_add(std::time::Duration::from_secs(days * 24 * 60 * 60))
}

/// Stores a new account, with a membership, and returns its identifier.
async fn account<O: OrganizationRepository>(organizations: &O, username: &str) -> AccountId {
    let (account, _event) = Account::register(
        AccountId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        Username::new(username).unwrap(),
        Email::new(&format!("{username}@ejemplo.com")).unwrap(),
        PasswordHash::new(format!("hash-of-{username}")),
        now(),
    );
    store_account(organizations, &account).await;
    account.id()
}

/// A new session of the account, not saved yet, and the event that starts it.
fn start(
    account_id: AccountId,
    token_hash: &str,
    device: Option<&str>,
) -> (Session, IdentityEvent) {
    Session::start(
        SessionId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        account_id,
        SessionTokenHash::new(token_hash),
        device.and_then(DeviceName::new),
        Account::FIRST_CREDENTIAL_VERSION,
        SessionPolicy::fixed(),
        now(),
    )
}

fn assert_same(found: &Session, saved: &Session) {
    assert_eq!(found.id(), saved.id());
    assert_eq!(found.account_id(), saved.account_id());
    assert_eq!(found.token_hash(), saved.token_hash());
    assert_eq!(found.device(), saved.device());
    assert_eq!(found.credential_version(), saved.credential_version());
    assert_eq!(found.started_at(), saved.started_at());
    assert_eq!(found.expires_at(), saved.expires_at());
    assert_eq!(found.revoked_at(), saved.revoked_at());
    assert_eq!(found.updated_at(), saved.updated_at());
}

fn sorted(mut ids: Vec<Id>) -> Vec<Id> {
    ids.sort();
    ids
}

pub async fn a_saved_session_is_found_by_token_hash_and_by_id<S, O>(sessions: &S, organizations: &O)
where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let (laptop, _) = start(ana, "hash-laptop", Some("portátil"));
    let (unnamed, _) = start(ana, "hash-unnamed", None);
    sessions.save(&laptop, &[]).await.unwrap();
    sessions.save(&unnamed, &[]).await.unwrap();

    for saved in [&laptop, &unnamed] {
        let by_hash = sessions
            .find_by_token_hash(saved.token_hash())
            .await
            .unwrap();
        assert_same(&by_hash.expect("found by token hash"), saved);
        let by_id = sessions.find_by_id(saved.id()).await.unwrap();
        assert_same(&by_id.expect("found by id"), saved);
    }
}

pub async fn an_unknown_session_is_not_found<S, O>(sessions: &S, _organizations: &O)
where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let unknown_hash = SessionTokenHash::new("nobody-has-this-hash");
    assert!(
        sessions
            .find_by_token_hash(&unknown_hash)
            .await
            .unwrap()
            .is_none()
    );
    let unknown_id = SessionId::new(Id::new_v7(now()));
    assert!(sessions.find_by_id(unknown_id).await.unwrap().is_none());
}

pub async fn sessions_are_listed_by_account<S, O>(sessions: &S, organizations: &O)
where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    let (laptop, _) = start(ana, "hash-laptop", Some("portátil"));
    let (phone, _) = start(ana, "hash-phone", Some("teléfono"));
    let (luis_phone, _) = start(luis, "hash-luis", Some("teléfono"));
    for session in [&laptop, &phone, &luis_phone] {
        sessions.save(session, &[]).await.unwrap();
    }

    let mut listed: Vec<_> = sessions
        .list_by_account(ana)
        .await
        .unwrap()
        .iter()
        .map(Session::id)
        .collect();
    listed.sort();
    let mut expected = vec![laptop.id(), phone.id()];
    expected.sort();
    assert_eq!(listed, expected);

    let nobody = AccountId::new(Id::new_v7(now()));
    assert!(sessions.list_by_account(nobody).await.unwrap().is_empty());
}

pub async fn saving_a_session_again_updates_it<S, O>(sessions: &S, organizations: &O)
where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let policy = SessionPolicy::renewed_on_use();
    let (mut session, _) = start(ana, "hash-laptop", Some("portátil"));
    sessions.save(&session, &[]).await.unwrap();

    session.renew(Id::new_v7(now()), policy, later(5)).unwrap();
    session.keep_after_password_change(2, later(5));
    sessions.save(&session, &[]).await.unwrap();
    session.revoke(Id::new_v7(now()), later(6)).unwrap();
    sessions.save(&session, &[]).await.unwrap();

    let found = sessions.find_by_id(session.id()).await.unwrap().unwrap();
    assert_same(&found, &session);
    assert_eq!(found.expires_at(), later(35));
    assert_eq!(found.credential_version(), 2);
    assert_eq!(found.revoked_at(), Some(later(6)));
    assert_eq!(sessions.list_by_account(ana).await.unwrap().len(), 1);
}

pub async fn an_older_copy_never_lowers_the_credential_version<S, O>(
    sessions: &S,
    organizations: &O,
) where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let policy = SessionPolicy::renewed_on_use();
    let (session, _) = start(ana, "hash-laptop", Some("portátil"));
    sessions.save(&session, &[]).await.unwrap();

    // Two copies of the stored session: one follows a password change, the
    // other is renewed by a request that read it before the change.
    let mut kept = session.clone();
    kept.keep_after_password_change(2, later(5));
    let mut renewed = session.clone();
    renewed.renew(Id::new_v7(now()), policy, later(5)).unwrap();

    sessions.save(&kept, &[]).await.unwrap();
    sessions.save(&renewed, &[]).await.unwrap();

    let found = sessions.find_by_id(session.id()).await.unwrap().unwrap();
    assert_eq!(found.credential_version(), 2);
    assert_eq!(found.expires_at(), later(35));
}

pub async fn two_sessions_never_share_a_token_hash<S, O>(sessions: &S, organizations: &O)
where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let (first, _) = start(ana, "same-hash", Some("portátil"));
    let (second, _) = start(ana, "same-hash", Some("teléfono"));
    sessions.save(&first, &[]).await.unwrap();

    assert!(sessions.save(&second, &[]).await.is_err());
    let found = sessions
        .find_by_token_hash(first.token_hash())
        .await
        .unwrap();
    assert_eq!(found.map(|s| s.id()), Some(first.id()));
    assert!(sessions.find_by_id(second.id()).await.unwrap().is_none());
}

pub async fn the_events_are_stored_with_the_session<S, O>(
    sessions: &S,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let before = stored_event_ids().await;

    let (mut session, started) = start(ana, "hash-laptop", Some("portátil"));
    sessions
        .save(&session, std::slice::from_ref(&started))
        .await
        .unwrap();
    let revoked = session.revoke(Id::new_v7(now()), later(1)).unwrap();
    sessions
        .save(&session, std::slice::from_ref(&revoked))
        .await
        .unwrap();

    let mut expected = before;
    expected.extend([started.id(), revoked.id()]);
    assert_eq!(sorted(stored_event_ids().await), sorted(expected));
}

/// The heart of the transaction: an event that cannot be stored takes the
/// session down with it, and a change with it.
pub async fn an_event_that_cannot_be_stored_leaves_the_session_as_it_was<S, O>(
    sessions: &S,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let before = stored_event_ids().await;

    let (mut session, started) = start(ana, "hash-laptop", Some("portátil"));
    let twice = [started.clone(), started.clone()];
    assert!(sessions.save(&session, &twice).await.is_err());
    assert!(sessions.find_by_id(session.id()).await.unwrap().is_none());
    assert_eq!(sorted(stored_event_ids().await), sorted(before.clone()));

    sessions
        .save(&session, std::slice::from_ref(&started))
        .await
        .unwrap();
    // Revoking with an event that is already stored fails, and the session
    // stays active.
    session.revoke(Id::new_v7(now()), later(1)).unwrap();
    assert!(
        sessions
            .save(&session, std::slice::from_ref(&started))
            .await
            .is_err()
    );
    let found = sessions.find_by_id(session.id()).await.unwrap().unwrap();
    assert_eq!(found.revoked_at(), None);
}

/// Revocation is final. Two requests may read the same active session: one
/// closes it while the other, using it, renews its own older copy. Saving
/// that older copy afterwards must not bring the session back, nor record
/// a renewal that never took effect.
pub async fn a_revoked_session_is_never_overwritten_by_an_older_copy<S, O>(
    sessions: &S,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let (session, started) = start(ana, "hash-laptop", Some("portátil"));
    sessions
        .save(&session, std::slice::from_ref(&started))
        .await
        .unwrap();

    // Both requests read the session while it is still active.
    let mut logging_out = session.clone();
    let mut using = session.clone();

    let revoked = logging_out.revoke(Id::new_v7(now()), later(5)).unwrap();
    let outcome = sessions
        .save(&logging_out, std::slice::from_ref(&revoked))
        .await
        .unwrap();
    assert_eq!(outcome, SaveSessionOutcome::Saved);

    let renewed = using
        .renew(Id::new_v7(now()), SessionPolicy::renewed_on_use(), later(6))
        .unwrap();
    let outcome = sessions
        .save(&using, std::slice::from_ref(&renewed))
        .await
        .unwrap();
    // The caller learns that nothing was stored, so it announces nothing.
    assert_eq!(outcome, SaveSessionOutcome::AlreadyRevoked);

    // A second revocation, from another request that also read it active,
    // is not stored either.
    let mut closing_again = session.clone();
    let revoked_again = closing_again.revoke(Id::new_v7(now()), later(7)).unwrap();
    let outcome = sessions
        .save(&closing_again, std::slice::from_ref(&revoked_again))
        .await
        .unwrap();
    assert_eq!(outcome, SaveSessionOutcome::AlreadyRevoked);

    let found = sessions.find_by_id(session.id()).await.unwrap().unwrap();
    assert_same(&found, &logging_out);
    let stored = stored_event_ids().await;
    assert!(stored.contains(&revoked.id()));
    assert!(!stored.contains(&renewed.id()), "the renewal was recorded");
    assert!(
        !stored.contains(&revoked_again.id()),
        "the second revocation was recorded"
    );
}

pub async fn sessions_that_ended_long_ago_are_forgotten<S, O>(sessions: &S, organizations: &O)
where
    S: SessionRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    // Closed on day 0, and one that expires by itself on day 30.
    let (mut closed, _) = start(ana, "hash-1", None);
    assert!(closed.revoke(Id::new_v7(now()), now()).is_some());
    let (expiring, _) = start(ana, "hash-2", None);
    for session in [&closed, &expiring] {
        sessions.save(session, &[]).await.unwrap();
    }
    let kept = async || {
        let mut ids: Vec<SessionId> = sessions
            .list_by_account(ana)
            .await
            .unwrap()
            .iter()
            .map(Session::id)
            .collect();
        ids.sort_unstable();
        ids
    };
    let mut both = vec![closed.id(), expiring.id()];
    both.sort_unstable();

    let kept_for = Session::KEPT_AFTER_END;
    let instant = std::time::Duration::from_millis(1);
    let almost = now().saturating_add(kept_for - instant);
    sessions.forget_ended(almost).await.unwrap();
    assert_eq!(kept().await, both, "not yet");

    sessions
        .forget_ended(now().saturating_add(kept_for))
        .await
        .unwrap();
    assert_eq!(kept().await, [expiring.id()], "only the closed one");

    let end = expiring.expires_at();
    sessions
        .forget_ended(end.saturating_add(kept_for - instant))
        .await
        .unwrap();
    assert_eq!(kept().await, [expiring.id()], "not yet");
    sessions
        .forget_ended(end.saturating_add(kept_for))
        .await
        .unwrap();
    assert!(kept().await.is_empty());
}
