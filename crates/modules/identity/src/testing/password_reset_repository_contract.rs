//! Contract of [`PasswordResetRepository`]: what every adapter must do,
//! whatever its storage.
//!
//! Each function is one case and expects empty repositories. A code belongs
//! to an account and is issued by another, so the cases first store the
//! accounts they need, with a membership, through the organization
//! repository of the same storage. The
//! cases about events take `stored_event_ids`, as in the other contracts.

use ceiba_kernel::{Id, Timestamp};

use super::seed::store_account;
use crate::application::ports::{
    AccountRepository, OrganizationRepository, PasswordResetRepository, SaveIssuedResetOutcome,
    SaveMemberOutcome, SaveOutcome,
};
use crate::domain::{
    Absence, Account, AccountId, Email, IdentityEvent, OrganizationId, OrganizationMember,
    OrganizationRole, PasswordHash, PasswordReset, PasswordResetId, SessionTokenHash, Username,
};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.123Z").unwrap()
}

fn later() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T18:30:00.456Z").unwrap()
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

/// A code for luis issued by ana, not saved yet, and its event.
async fn issue<O: OrganizationRepository>(
    organizations: &O,
    token_hash: &str,
) -> (PasswordReset, IdentityEvent) {
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    PasswordReset::issue(
        PasswordResetId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        luis,
        SessionTokenHash::new(token_hash),
        ana,
        OrganizationId::new(Id::new_v7(now())),
        3,
        now(),
    )
}

fn assert_same(found: &PasswordReset, saved: &PasswordReset) {
    assert_eq!(found.id(), saved.id());
    assert_eq!(found.account_id(), saved.account_id());
    assert_eq!(found.token_hash(), saved.token_hash());
    assert_eq!(found.issued_by(), saved.issued_by());
    assert_eq!(found.credential_version(), saved.credential_version());
    assert_eq!(found.issued_at(), saved.issued_at());
    assert_eq!(found.expires_at(), saved.expires_at());
    assert_eq!(found.used_at(), saved.used_at());
    assert_eq!(found.updated_at(), saved.updated_at());
}

pub async fn a_saved_code_is_found_by_token_hash_with_all_its_data<R, O>(
    resets: &R,
    organizations: &O,
) where
    R: PasswordResetRepository,
    O: OrganizationRepository,
{
    let (reset, _) = issue(organizations, "hash-1").await;
    resets.save(&reset, &[]).await.unwrap();

    let found = resets
        .find_by_token_hash(&SessionTokenHash::new("hash-1"))
        .await
        .unwrap()
        .expect("the saved code is found");
    assert_same(&found, &reset);
    let unknown = resets
        .find_by_token_hash(&SessionTokenHash::new("hash-unknown"))
        .await
        .unwrap();
    assert!(unknown.is_none());
}

pub async fn using_a_code_is_stored_and_final<R, O>(
    resets: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    O: OrganizationRepository,
{
    let (reset, _) = issue(organizations, "hash-1").await;
    resets.save(&reset, &[]).await.unwrap();

    let mut used = reset.clone();
    used.mark_used(later());
    resets.save(&used, &[]).await.unwrap();
    let before = stored_event_ids().await;

    // A copy read before it was used does not bring it back, nor stores the
    // events that come with it.
    let (_, other_event) = PasswordReset::issue(
        PasswordResetId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        reset.account_id(),
        SessionTokenHash::new("hash-other"),
        reset.issued_by(),
        OrganizationId::new(Id::new_v7(now())),
        3,
        now(),
    );
    resets
        .save(&reset, std::slice::from_ref(&other_event))
        .await
        .unwrap();
    assert_eq!(stored_event_ids().await, before);

    let found = resets
        .find_by_token_hash(reset.token_hash())
        .await
        .unwrap()
        .unwrap();
    assert_same(&found, &used);
    assert_eq!(found.used_at(), Some(later()));
}

pub async fn the_events_are_stored_with_the_code<R, O>(
    resets: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    O: OrganizationRepository,
{
    let (reset, issued) = issue(organizations, "hash-1").await;
    resets
        .save(&reset, std::slice::from_ref(&issued))
        .await
        .unwrap();
    assert_eq!(stored_event_ids().await, [issued.id()]);
}

pub async fn two_codes_never_share_a_token_hash<R, O>(
    resets: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    O: OrganizationRepository,
{
    let (first, _) = issue(organizations, "hash-1").await;
    resets.save(&first, &[]).await.unwrap();
    let before = stored_event_ids().await;
    let (second, second_event) = PasswordReset::issue(
        PasswordResetId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        first.account_id(),
        SessionTokenHash::new("hash-1"),
        first.issued_by(),
        OrganizationId::new(Id::new_v7(now())),
        3,
        now(),
    );
    assert!(
        resets
            .save(&second, std::slice::from_ref(&second_event))
            .await
            .is_err()
    );
    assert_eq!(stored_event_ids().await, before);
    let found = resets
        .find_by_token_hash(first.token_hash())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id(), first.id());
}

/// The only membership of a seeded account.
async fn membership<O: OrganizationRepository>(
    organizations: &O,
    account: AccountId,
) -> OrganizationMember {
    let memberships = organizations.memberships_of(account).await.unwrap();
    assert_eq!(memberships.len(), 1);
    memberships.into_iter().next().unwrap()
}

/// The next revision of a stored member, with another role or expelled.
fn next(member: &OrganizationMember, role: OrganizationRole, expelled: bool) -> OrganizationMember {
    OrganizationMember::restore(
        member.organization_id(),
        member.account_id(),
        role,
        expelled.then(|| Absence::Expelled { since: later() }),
        member.revision() + 1,
        member.admission_revision(),
        member.created_at(),
        later(),
    )
}

/// A code for `account` issued by `issuer` as a member of its
/// organization, not saved yet, and its event.
fn issued_by(
    issuer: &OrganizationMember,
    account: AccountId,
    token_hash: &str,
) -> (PasswordReset, IdentityEvent) {
    PasswordReset::issue(
        PasswordResetId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        account,
        SessionTokenHash::new(token_hash),
        issuer.account_id(),
        issuer.organization_id(),
        3,
        now(),
    )
}

async fn is_stored<R: PasswordResetRepository>(resets: &R, token_hash: &str) -> bool {
    resets
        .find_by_token_hash(&SessionTokenHash::new(token_hash))
        .await
        .unwrap()
        .is_some()
}

/// The membership a code was issued with must still be the stored one, at
/// the same revision and not expelled: whoever loses the authority while
/// issuing it never gets it stored.
pub async fn a_code_issued_by_someone_who_changed_is_not_stored<R, O>(
    resets: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let marta = account(organizations, "marta").await;
    let luis = account(organizations, "luis").await;
    let owner = membership(organizations, ana).await;
    let joined = membership(organizations, marta).await;
    let admin = next(&joined, OrganizationRole::Admin, false);
    let outcome = organizations.save_member(&admin, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);

    // Authorized as an Admin, expelled before the save.
    let expelled = next(&admin, OrganizationRole::Admin, true);
    let outcome = organizations
        .save_member(&expelled, None, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    // Another Admin, who left before the save (E18-9).
    let pedro = account(organizations, "pedro").await;
    let member = membership(organizations, pedro).await;
    let mut gone = next(&member, OrganizationRole::Admin, false);
    let outcome = organizations.save_member(&gone, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    gone.leave(Id::new_v7(now()), later()).unwrap();
    let outcome = organizations.save_member(&gone, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    let before = stored_event_ids().await;

    let (reset, event) = issued_by(&gone, luis, "hash-1");
    let events = std::slice::from_ref(&event);
    let outcome = resets.save_issued(&reset, &gone, events).await.unwrap();
    assert_eq!(outcome, SaveIssuedResetOutcome::Stale);

    let (reset, event) = issued_by(&admin, luis, "hash-1");
    let events = std::slice::from_ref(&event);
    for actor in [&admin, &expelled, &joined] {
        let outcome = resets.save_issued(&reset, actor, events).await.unwrap();
        assert_eq!(outcome, SaveIssuedResetOutcome::Stale, "{actor:?}");
    }
    assert!(!is_stored(resets, "hash-1").await);
    assert_eq!(stored_event_ids().await, before);

    // A membership of another account than the issuer is a mistake of the
    // caller.
    let result = resets.save_issued(&reset, &owner, events).await;
    assert!(result.is_err(), "{result:?}");
    assert!(!is_stored(resets, "hash-1").await);
    assert_eq!(stored_event_ids().await, before);

    // The Owner, whose membership did not change, stores the code it
    // issues, with its events.
    let (reset, event) = issued_by(&owner, luis, "hash-2");
    let outcome = resets
        .save_issued(&reset, &owner, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveIssuedResetOutcome::Saved);
    let found = resets
        .find_by_token_hash(reset.token_hash())
        .await
        .unwrap()
        .unwrap();
    assert_same(&found, &reset);
    let mut expected = before;
    expected.push(event.id());
    assert_eq!(stored_event_ids().await, expected);
}

/// A code is issued once: issuing another with the identifier of a stored
/// one is an error, and the stored code and its events stay as they were.
pub async fn a_code_is_issued_only_once<R, O>(
    resets: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    let owner = membership(organizations, ana).await;
    let (reset, event) = issued_by(&owner, luis, "hash-1");
    let outcome = resets
        .save_issued(&reset, &owner, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveIssuedResetOutcome::Saved);
    let before = stored_event_ids().await;

    // Another code with the same identifier, another token and its event.
    let (twin, twin_event) = PasswordReset::issue(
        reset.id(),
        Id::new_v7(now()),
        luis,
        SessionTokenHash::new("hash-2"),
        owner.account_id(),
        owner.organization_id(),
        3,
        now(),
    );
    let result = resets
        .save_issued(&twin, &owner, std::slice::from_ref(&twin_event))
        .await;
    assert!(result.is_err(), "{result:?}");

    assert!(!is_stored(resets, "hash-2").await);
    let found = resets
        .find_by_token_hash(reset.token_hash())
        .await
        .unwrap()
        .unwrap();
    assert_same(&found, &reset);
    assert_eq!(stored_event_ids().await, before);
}

/// The account of whoever issues a code must still be active when it is
/// stored.
pub async fn a_code_issued_by_a_deactivated_account_is_not_stored<R, O, A>(
    resets: &R,
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    O: OrganizationRepository,
    A: AccountRepository,
{
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    let owner = membership(organizations, ana).await;
    let stored = accounts.find_by_id(ana).await.unwrap().unwrap();
    let deactivated = Account::restore(
        stored.id(),
        stored.username().clone(),
        stored.email().cloned(),
        stored.password_hash().cloned(),
        stored.credential_version(),
        false,
        stored.created_at(),
        later(),
    );
    let outcome = accounts.save(&deactivated, &[]).await.unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    let before = stored_event_ids().await;

    let (reset, event) = issued_by(&owner, luis, "hash-1");
    let outcome = resets
        .save_issued(&reset, &owner, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveIssuedResetOutcome::Stale);
    assert!(!is_stored(resets, "hash-1").await);
    assert_eq!(stored_event_ids().await, before);
}

pub async fn codes_that_ended_long_ago_are_forgotten<R, O>(resets: &R, organizations: &O)
where
    R: PasswordResetRepository,
    O: OrganizationRepository,
{
    let (expiring, _) = issue(organizations, "hash-1").await;
    let mut used = PasswordReset::issue(
        PasswordResetId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        expiring.account_id(),
        SessionTokenHash::new("hash-2"),
        expiring.issued_by(),
        OrganizationId::new(Id::new_v7(now())),
        3,
        now(),
    )
    .0;
    used.mark_used(now());
    for reset in [&expiring, &used] {
        resets.save(reset, &[]).await.unwrap();
    }
    let is_kept = async |hash: &str| {
        resets
            .find_by_token_hash(&SessionTokenHash::new(hash))
            .await
            .unwrap()
            .is_some()
    };

    let kept_for = PasswordReset::KEPT_AFTER_END;
    let instant = std::time::Duration::from_millis(1);
    let almost = now().saturating_add(kept_for - instant);
    resets.forget_ended(almost).await.unwrap();
    assert!(is_kept("hash-2").await, "not yet");

    let after_use = now().saturating_add(kept_for);
    resets.forget_ended(after_use).await.unwrap();
    assert!(!is_kept("hash-2").await, "used {kept_for:?} ago");
    assert!(is_kept("hash-1").await, "it expired later");

    let after_expiry = expiring.expires_at().saturating_add(kept_for);
    resets.forget_ended(after_expiry).await.unwrap();
    assert!(!is_kept("hash-1").await);
}
