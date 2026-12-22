//! What every [`PluginChoiceRepository`] must do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{PluginChoiceRepository, SaveOutcome};
use crate::domain::{AccountId, OrganizationId, Plugin, PluginChoice, Selection, WorkspaceUse};

/// `organization` exists and has no choice yet; `ids` gives new ids. The
/// ids of the events that must be stored come back, in order.
pub async fn choices_are_saved_one_after_the_other<R: PluginChoiceRepository>(
    choices: &R,
    organization: OrganizationId,
    mut ids: impl FnMut() -> Id,
    now: Timestamp,
) -> Vec<Id> {
    assert_eq!(choices.find(organization).await.unwrap(), None);
    let account = AccountId::new(ids());
    let team = Selection::new(
        WorkspaceUse::Team,
        [Plugin::Email, Plugin::Notifications, Plugin::GitHub],
    )
    .unwrap();
    let (first, chosen) = PluginChoice::first(organization, team.clone(), account, ids(), now);
    assert_eq!(
        choices.save(&first, &chosen).await.unwrap(),
        SaveOutcome::Saved
    );
    assert_eq!(
        choices.find(organization).await.unwrap(),
        Some(first.clone())
    );
    // A second first one is refused, and leaves no event.
    let (again, refused) = PluginChoice::first(organization, team, account, ids(), now);
    assert_eq!(
        choices.save(&again, &refused).await.unwrap(),
        SaveOutcome::Stale
    );

    let alone = Selection::new(WorkspaceUse::Personal, []).unwrap();
    let (second, changed) = first.change(alone, account, ids(), now).unwrap();
    assert_eq!(
        choices.save(&second, &changed).await.unwrap(),
        SaveOutcome::Saved
    );
    assert_eq!(
        choices.find(organization).await.unwrap(),
        Some(second.clone())
    );
    // From the same first one: someone else got there before.
    let ai = Selection::new(WorkspaceUse::Personal, [Plugin::Ai]).unwrap();
    let (late, refused) = first.change(ai, account, ids(), now).unwrap();
    assert_eq!(
        choices.save(&late, &refused).await.unwrap(),
        SaveOutcome::Stale
    );
    assert_eq!(choices.find(organization).await.unwrap(), Some(second));
    vec![chosen.event_id, changed.event_id]
}
