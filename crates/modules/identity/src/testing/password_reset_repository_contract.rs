//! Contract of [`PasswordResetRepository`]: what every adapter must do,
//! whatever its storage.
//!
//! Each function is one case and expects empty repositories. A code belongs
//! to an account and is issued by another, so the cases first save the
//! accounts they need in the account repository of the same storage. The
//! cases about events take `stored_event_ids`, as in the other contracts.

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{AccountRepository, PasswordResetRepository};
use crate::domain::{
    Account, AccountId, Email, IdentityEvent, OrganizationId, PasswordHash, PasswordReset,
    PasswordResetId, SessionTokenHash, Username,
};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.123Z").unwrap()
}

fn later() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T18:30:00.456Z").unwrap()
}

/// Saves a new account and returns its identifier.
async fn account<A: AccountRepository>(accounts: &A, username: &str) -> AccountId {
    let (account, _event) = Account::register(
        AccountId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        Username::new(username).unwrap(),
        Email::new(&format!("{username}@ejemplo.com")).unwrap(),
        PasswordHash::new(format!("hash-of-{username}")),
        now(),
    );
    accounts.save(&account, &[]).await.unwrap();
    account.id()
}

/// A code for luis issued by ana, not saved yet, and its event.
async fn issue<A: AccountRepository>(
    accounts: &A,
    token_hash: &str,
) -> (PasswordReset, IdentityEvent) {
    let ana = account(accounts, "ana").await;
    let luis = account(accounts, "luis").await;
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

pub async fn a_saved_code_is_found_by_token_hash_with_all_its_data<R, A>(resets: &R, accounts: &A)
where
    R: PasswordResetRepository,
    A: AccountRepository,
{
    let (reset, _) = issue(accounts, "hash-1").await;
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

pub async fn using_a_code_is_stored_and_final<R, A>(
    resets: &R,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    A: AccountRepository,
{
    let (reset, _) = issue(accounts, "hash-1").await;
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

pub async fn the_events_are_stored_with_the_code<R, A>(
    resets: &R,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    A: AccountRepository,
{
    let (reset, issued) = issue(accounts, "hash-1").await;
    resets
        .save(&reset, std::slice::from_ref(&issued))
        .await
        .unwrap();
    assert_eq!(stored_event_ids().await, [issued.id()]);
}

pub async fn two_codes_never_share_a_token_hash<R, A>(
    resets: &R,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: PasswordResetRepository,
    A: AccountRepository,
{
    let (first, _) = issue(accounts, "hash-1").await;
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
