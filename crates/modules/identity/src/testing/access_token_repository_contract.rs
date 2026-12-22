//! Contract of [`AccessTokenRepository`]: what every adapter must do,
//! whatever its storage. Each function is one case and expects empty
//! repositories; the accounts it needs are stored first, with a membership,
//! through the organization repository of the same storage.

use ceiba_kernel::{Id, Timestamp};

use super::seed::store_account;
use crate::application::ports::{AccessTokenRepository, OrganizationRepository};
use crate::domain::{
    AccessLevel, AccessToken, AccessTokenId, AccessTokenName, Account, AccountId, Email,
    IdentityEvent, OrganizationId, PasswordHash, SessionTokenHash, Username,
};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.123Z").unwrap()
}

fn later(days: u64) -> Timestamp {
    now().saturating_add(std::time::Duration::from_secs(days * 24 * 60 * 60))
}

fn sorted(mut ids: Vec<Id>) -> Vec<Id> {
    ids.sort();
    ids
}

/// Stores a new account, and says in which organization it is.
async fn account<O: OrganizationRepository>(
    organizations: &O,
    username: &str,
) -> (Account, OrganizationId) {
    let (account, _event) = Account::register(
        AccountId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        Username::new(username).unwrap(),
        Email::new(&format!("{username}@ejemplo.com")).unwrap(),
        PasswordHash::new(format!("hash-of-{username}")),
        now(),
    );
    store_account(organizations, &account).await;
    let memberships = organizations.memberships_of(account.id()).await.unwrap();
    (account, memberships[0].organization_id())
}

fn create(
    (account, organization): &(Account, OrganizationId),
    hash: &str,
    access: AccessLevel,
) -> (AccessToken, IdentityEvent) {
    AccessToken::create(
        AccessTokenId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        account,
        *organization,
        AccessTokenName::new("Claude · portátil").unwrap(),
        access,
        SessionTokenHash::new(hash),
        now(),
    )
}

pub async fn a_token_is_found_by_its_hash_and_by_its_id<R, O>(tokens: &R, organizations: &O)
where
    R: AccessTokenRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    for (hash, access) in [("one", AccessLevel::Read), ("two", AccessLevel::Write)] {
        let (token, event) = create(&ana, hash, access);
        tokens.add(&token, &event).await.unwrap();
        let by_hash = tokens.find_by_token_hash(token.token_hash()).await.unwrap();
        assert_eq!(by_hash.as_ref(), Some(&token));
        assert_eq!(tokens.find_by_id(token.id()).await.unwrap(), Some(token));
    }
    let unknown = SessionTokenHash::new("nobody-has-this-hash");
    assert_eq!(tokens.find_by_token_hash(&unknown).await.unwrap(), None);
    let unknown = AccessTokenId::new(Id::new_v7(now()));
    assert_eq!(tokens.find_by_id(unknown).await.unwrap(), None);
}

pub async fn only_the_tokens_of_the_person_there_are_listed<R, O>(tokens: &R, organizations: &O)
where
    R: AccessTokenRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    let mut expected = Vec::new();
    for (owner, hash) in [(&ana, "one"), (&ana, "two"), (&luis, "three")] {
        let (token, event) = create(owner, hash, AccessLevel::Read);
        tokens.add(&token, &event).await.unwrap();
        if owner.0.id() == ana.0.id() {
            expected.push(token.id().as_id());
        }
    }
    let listed = tokens.list(ana.0.id(), ana.1).await.unwrap();
    let listed = listed.iter().map(|token| token.id().as_id()).collect();
    assert_eq!(sorted(listed), sorted(expected));
    let elsewhere = OrganizationId::new(Id::new_v7(now()));
    assert!(tokens.list(ana.0.id(), elsewhere).await.unwrap().is_empty());
}

pub async fn a_token_is_stored_with_its_event_or_not_at_all<R, O>(
    tokens: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: AccessTokenRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let mut expected = stored_event_ids().await;
    let (token, created) = create(&ana, "one", AccessLevel::Write);
    tokens.add(&token, &created).await.unwrap();
    expected.push(created.id());

    // The hash of another token: neither the token nor its event.
    let (twin, twin_created) = create(&ana, "one", AccessLevel::Read);
    assert!(tokens.add(&twin, &twin_created).await.is_err());
    assert_eq!(tokens.find_by_id(twin.id()).await.unwrap(), None);
    assert_eq!(sorted(stored_event_ids().await), sorted(expected));
}

/// Two requests may read the same token before either revokes it.
pub async fn a_token_is_revoked_once<R, O>(
    tokens: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: AccessTokenRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let (token, created) = create(&ana, "one", AccessLevel::Write);
    tokens.add(&token, &created).await.unwrap();
    let (mut first, mut second) = (token.clone(), token.clone());
    let first_event = first.revoke(Id::new_v7(now()), later(1)).unwrap();
    let second_event = second.revoke(Id::new_v7(now()), later(2)).unwrap();

    assert!(tokens.revoke(&first, &first_event).await.unwrap());
    let events = stored_event_ids().await;
    assert!(events.contains(&first_event.id()));
    assert!(!tokens.revoke(&second, &second_event).await.unwrap());

    assert_eq!(sorted(stored_event_ids().await), sorted(events));
    assert_eq!(tokens.find_by_id(token.id()).await.unwrap(), Some(first));
}

pub async fn only_tokens_ended_long_ago_are_forgotten<R, O>(tokens: &R, organizations: &O)
where
    R: AccessTokenRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let (kept, event) = create(&ana, "kept", AccessLevel::Read);
    tokens.add(&kept, &event).await.unwrap();
    let (mut revoked, event) = create(&ana, "revoked", AccessLevel::Read);
    tokens.add(&revoked, &event).await.unwrap();
    let event = revoked.revoke(Id::new_v7(now()), later(1)).unwrap();
    assert!(tokens.revoke(&revoked, &event).await.unwrap());

    tokens.forget_ended(later(90)).await.unwrap();
    assert!(tokens.find_by_id(revoked.id()).await.unwrap().is_some());
    tokens.forget_ended(later(91)).await.unwrap();
    assert_eq!(tokens.find_by_id(revoked.id()).await.unwrap(), None);
    assert!(tokens.find_by_id(kept.id()).await.unwrap().is_some());
    tokens.forget_ended(later(365 + 90)).await.unwrap();
    assert_eq!(tokens.find_by_id(kept.id()).await.unwrap(), None);
}
