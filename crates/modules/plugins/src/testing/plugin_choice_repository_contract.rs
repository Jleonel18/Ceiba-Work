//! What every [`PluginChoiceRepository`] must do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{EraseOutcome, PluginChoiceRepository, SaveOutcome, TurnOutcome};
use crate::domain::{
    AccountId, OrganizationId, Plugin, PluginChoice, PluginDataErased, ProjectId,
    ProjectPluginTurned, Selection, WorkspaceUse,
};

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

/// `choices` carries every plugin and `without` is the same storage where
/// GitHub is not installed. `store` makes a plugin keep something of an
/// organization. The identifiers of the events of erasure come back.
pub async fn only_the_data_of_a_plugin_not_in_use_is_erased<R: PluginChoiceRepository>(
    choices: &R,
    without: &R,
    [organization, other]: [OrganizationId; 2],
    store: impl AsyncFn(OrganizationId, Plugin),
) -> Vec<Id> {
    let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    let account = AccountId::new(id());
    let erasure = |plugin| PluginDataErased {
        event_id: id(),
        organization_id: organization,
        plugin,
        account_id: account,
        occurred_at: Timestamp::UNIX_EPOCH,
    };
    let github = Selection::new(WorkspaceUse::Team, [Plugin::GitHub, Plugin::Ai]).unwrap();
    let now = Timestamp::UNIX_EPOCH;
    let (choice, chosen) = PluginChoice::first(organization, github, account, id(), now);
    assert_eq!(choices.chosen_by_someone().await.unwrap(), []);
    choices.save(&choice, &chosen).await.unwrap();
    // Those of any organization, only if they are installed.
    assert_eq!(
        choices.chosen_by_someone().await.unwrap(),
        [Plugin::GitHub, Plugin::Ai]
    );
    assert_eq!(without.chosen_by_someone().await.unwrap(), [Plugin::Ai]);

    assert_eq!(choices.with_data(organization).await.unwrap(), []);
    assert_eq!(
        choices.erase_data(&erasure(Plugin::Mcp)).await.unwrap(),
        EraseOutcome::Nothing
    );
    for plugin in Plugin::ALL {
        store(organization, plugin).await;
        store(other, plugin).await;
    }
    assert_eq!(choices.with_data(organization).await.unwrap(), Plugin::ALL);

    // Chosen and installed: it stays.
    assert_eq!(
        choices.erase_data(&erasure(Plugin::GitHub)).await.unwrap(),
        EraseOutcome::InUse
    );
    assert_eq!(choices.with_data(organization).await.unwrap(), Plugin::ALL);
    // Not installed, it works for nobody, whatever was chosen.
    let shown = without.find(organization).await.unwrap().unwrap();
    assert_eq!(
        shown.selection().plugins().collect::<Vec<_>>(),
        [Plugin::Ai]
    );
    let mut events = Vec::new();
    let mut erase = async |repository: &R, plugin| {
        let event = erasure(plugin);
        assert_eq!(
            repository.erase_data(&event).await.unwrap(),
            EraseOutcome::Erased
        );
        events.push(event.event_id);
    };
    erase(without, Plugin::GitHub).await;
    for plugin in [Plugin::Notifications, Plugin::Email, Plugin::Mcp] {
        erase(choices, plugin).await;
    }
    assert_eq!(choices.with_data(organization).await.unwrap(), [Plugin::Ai]);
    // What the other organization has is its own.
    assert_eq!(choices.with_data(other).await.unwrap(), Plugin::ALL);
    events
}

/// Two projects of `organization`. The identifiers of the events that must
/// be stored come back, in order.
pub async fn each_project_turns_its_own_off<R: PluginChoiceRepository>(
    choices: &R,
    organization: OrganizationId,
    [project, other]: [ProjectId; 2],
) -> Vec<Id> {
    let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    let account = AccountId::new(id());
    let mut stored = Vec::new();
    let mut turn = async |project_id, plugin, on, expected| {
        let event = ProjectPluginTurned {
            event_id: id(),
            organization_id: organization,
            project_id,
            plugin,
            on,
            account_id: account,
            occurred_at: Timestamp::UNIX_EPOCH,
        };
        assert_eq!(choices.turn(&event).await.unwrap(), expected);
        if expected == TurnOutcome::Turned {
            stored.push(event.event_id);
        }
    };
    assert_eq!(choices.off_in(project).await.unwrap(), []);
    turn(project, Plugin::Ai, true, TurnOutcome::Unchanged).await;
    turn(project, Plugin::Ai, false, TurnOutcome::Turned).await;
    turn(project, Plugin::Ai, false, TurnOutcome::Unchanged).await;
    turn(project, Plugin::GitHub, false, TurnOutcome::Turned).await;
    turn(other, Plugin::Mcp, false, TurnOutcome::Turned).await;
    assert_eq!(
        choices.off_in(project).await.unwrap(),
        [Plugin::GitHub, Plugin::Ai]
    );
    assert_eq!(choices.off_in(other).await.unwrap(), [Plugin::Mcp]);
    turn(project, Plugin::Ai, true, TurnOutcome::Turned).await;
    assert_eq!(choices.off_in(project).await.unwrap(), [Plugin::GitHub]);
    stored
}
