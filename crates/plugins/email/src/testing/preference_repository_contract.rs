//! What every storage of preferences must do.

#![allow(clippy::unwrap_used)]

use ceiba_kernel::Language;

use crate::application::ports::PreferenceRepository;
use crate::domain::{AccountId, OrganizationId, Preference};

/// `accounts` and `organization` exist.
pub async fn preferences_are_kept_for_each_person<R: PreferenceRepository>(
    preferences: &R,
    accounts: [AccountId; 2],
    organization: OrganizationId,
) {
    let [ana, luis] = accounts;
    let find = async |account| preferences.find(account, organization).await.unwrap();
    assert_eq!(find(ana).await, None);
    for preference in [
        Preference {
            wanted: false,
            language: Language::English,
        },
        Preference {
            wanted: true,
            language: Language::Spanish,
        },
    ] {
        preferences
            .save(ana, organization, preference)
            .await
            .unwrap();
        assert_eq!(find(ana).await, Some(preference));
    }
    assert_eq!(find(luis).await, None);
}
