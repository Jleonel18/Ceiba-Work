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

/// Stores three choices, one after the other, and answers the identifiers
/// of their events: for the tests of what refers to a stored event.
pub async fn three_events<R: PluginChoiceRepository>(
    choices: &R,
    organization: OrganizationId,
) -> [Id; 3] {
    let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    let account = AccountId::new(id());
    let wanted = |plugins: &[Plugin]| {
        Selection::new(WorkspaceUse::Personal, plugins.iter().copied()).unwrap()
    };
    let now = Timestamp::UNIX_EPOCH;
    let (mut choice, first) = PluginChoice::first(organization, wanted(&[]), account, id(), now);
    choices.save(&choice, &first).await.unwrap();
    let mut events = [first.event_id; 3];
    let rest = [wanted(&[Plugin::Ai]), wanted(&[Plugin::GitHub])];
    for (event, selection) in events.iter_mut().skip(1).zip(rest) {
        let (next, changed) = choice.change(selection, account, id(), now).unwrap();
        choices.save(&next, &changed).await.unwrap();
        choice = next;
        *event = changed.event_id;
    }
    events
}
