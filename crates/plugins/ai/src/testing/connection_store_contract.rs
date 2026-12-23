//! What every [`ConnectionStore`] must do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::ConnectionStore;
use crate::domain::{
    AccountId, AiConnected, AiDisconnected, Connection, Model, ModelTier, OrganizationId, Provider,
    SealedKey,
};

fn id() -> Id {
    Id::new_v7(Timestamp::UNIX_EPOCH)
}

/// `account`, `organization` and `other` exist; both organizations have no
/// connection.
pub async fn an_organization_has_one_connection_at_most<S: ConnectionStore>(
    store: &S,
    account: AccountId,
    organization: OrganizationId,
    other: OrganizationId,
) {
    use Provider::{Claude, Gemini};

    let connection = |key: &str, provider, tier, millis| Connection {
        organization_id: organization,
        key: SealedKey::from_text(key.to_owned()),
        model: Model { provider, tier },
        connected_by: account,
        connected_at: Timestamp::from_unix_millis(millis).unwrap(),
    };
    let disconnected = || AiDisconnected {
        event_id: id(),
        organization_id: organization,
        account_id: account,
        occurred_at: Timestamp::from_unix_millis(3_000).unwrap(),
    };
    assert_eq!(store.find(organization).await.unwrap(), None);
    assert!(!store.disconnect(&disconnected()).await.unwrap());

    let connected = |connection| AiConnected {
        event_id: id(),
        connection,
    };
    // The key it would keep was deleted meanwhile.
    let kept = connected(connection("v1.one", Claude, ModelTier::Best, 500));
    assert!(!store.connect(&kept, true).await.unwrap());
    assert_eq!(store.find(organization).await.unwrap(), None);

    for (connection, keeps_key) in [
        (connection("v1.one", Claude, ModelTier::Best, 1_000), false),
        (connection("v1.two", Gemini, ModelTier::Fast, 2_000), false),
        (
            connection("v1.two", Gemini, ModelTier::Balanced, 2_500),
            true,
        ),
    ] {
        let event = connected(connection);
        assert!(store.connect(&event, keeps_key).await.unwrap());
        let stored = store.find(organization).await.unwrap();
        assert_eq!(stored, Some(event.connection));
    }
    assert_eq!(store.find(other).await.unwrap(), None);
    // Every provider is stored.
    for provider in Provider::ALL {
        let event = connected(connection("v1.two", provider, ModelTier::Best, 2_600));
        assert!(store.connect(&event, false).await.unwrap());
        let stored = store.find(organization).await.unwrap();
        assert_eq!(stored, Some(event.connection));
    }
    // The key is of another provider.
    let kept = connected(connection("v1.two", Gemini, ModelTier::Best, 2_700));
    assert!(!store.connect(&kept, true).await.unwrap());
    // It was replaced meanwhile.
    let kept = connected(connection("v1.one", Claude, ModelTier::Best, 2_800));
    assert!(!store.connect(&kept, true).await.unwrap());
    let stored = store.find(organization).await.unwrap().unwrap();
    assert_eq!(stored.key.as_str(), "v1.two");

    assert!(store.disconnect(&disconnected()).await.unwrap());
    assert_eq!(store.find(organization).await.unwrap(), None);
}
