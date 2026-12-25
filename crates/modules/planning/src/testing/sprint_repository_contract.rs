//! Shared contract of [`SprintRepository`]. The in-memory adapter and each
//! SQL adapter run these same cases.

use std::fmt::Debug;

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{
    SavedSprintClose, SavedSprintEdit, SavedSprintStart, SprintRepository,
};
use crate::domain::{
    AccountId, OrganizationId, ProjectId, Sprint, SprintAttributes, SprintCreation, SprintEvent,
    SprintId, SprintState,
};

fn must<T, E: Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("contract setup or repository operation failed: {error:?}"),
    }
}

fn now() -> Timestamp {
    must(Timestamp::parse_rfc3339("2026-11-20T10:00:00Z"))
}

fn later() -> Timestamp {
    must(Timestamp::parse_rfc3339("2026-11-21T10:00:00Z"))
}

fn new_id() -> Id {
    Id::new_v7(now())
}

fn created(
    project_id: ProjectId,
    organization_id: OrganizationId,
    created_at: Timestamp,
    state: SprintState,
) -> (Sprint, SprintEvent) {
    let actor = AccountId::new(new_id());
    let id = SprintId::new(new_id());
    let (sprint, event) = must(Sprint::create(
        id,
        organization_id,
        project_id,
        SprintAttributes {
            name: "Sprint contrato",
            goal: Some("objetivo"),
            start_date: Some("2026-12-01"),
            end_date: Some("2026-12-14"),
        },
        SprintCreation {
            event_id: new_id(),
            actor,
            now: created_at,
        },
    ));
    let sprint = Sprint::restore(
        sprint.id(),
        sprint.organization_id(),
        sprint.project_id(),
        sprint.name().clone(),
        sprint.goal().cloned(),
        sprint.start_date(),
        sprint.end_date(),
        state,
        sprint.revision(),
        sprint.created_at(),
        sprint.updated_at(),
    );
    (sprint, event)
}

pub async fn an_unknown_sprint_is_not_found<R: SprintRepository>(repository: &R) {
    assert_eq!(must(repository.find(SprintId::new(new_id())).await), None);
}

pub async fn a_new_sprint_is_found_with_its_event<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (sprint, event) = created(project, organization, now(), SprintState::Planned);
    must(repository.create(sprint.clone(), event.clone()).await);
    assert_eq!(must(repository.find(sprint.id()).await), Some(sprint));
    assert!(stored_event_ids().await.contains(&event.id()));
}

pub async fn project_sprints_are_listed_by_creation_time<R: SprintRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let other_project = ProjectId::new(new_id());
    let (later_sprint, later_event) = created(project, organization, later(), SprintState::Planned);
    let (earlier_sprint, earlier_event) =
        created(project, organization, now(), SprintState::Active);
    let (other, other_event) = created(other_project, organization, now(), SprintState::Planned);
    must(repository.create(later_sprint.clone(), later_event).await);
    must(
        repository
            .create(earlier_sprint.clone(), earlier_event)
            .await,
    );
    must(repository.create(other.clone(), other_event).await);
    assert_eq!(
        must(repository.list(project).await),
        vec![earlier_sprint, later_sprint]
    );
}

pub async fn an_edit_saves_the_new_revision_with_its_event<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (sprint, created_event) = created(project, organization, now(), SprintState::Planned);
    must(repository.create(sprint.clone(), created_event).await);
    let actor = AccountId::new(new_id());
    let edited_at = later();
    let (edited, Some(event)) = must(sprint.edit(
        SprintAttributes {
            name: "Sprint actualizado",
            goal: None,
            start_date: None,
            end_date: None,
        },
        new_id(),
        actor,
        edited_at,
    )) else {
        panic!("a changed sprint must emit an event");
    };
    assert_eq!(
        must(repository.edit(edited.clone(), 1, event.clone()).await),
        SavedSprintEdit::Saved(Box::new(edited.clone()))
    );
    assert_eq!(must(repository.find(sprint.id()).await), Some(edited));
    assert!(stored_event_ids().await.contains(&event.id()));
}

pub async fn an_old_revision_saves_nothing<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (sprint, created_event) = created(project, organization, now(), SprintState::Planned);
    must(repository.create(sprint.clone(), created_event).await);
    let actor = AccountId::new(new_id());
    let (updated, Some(updated_event)) = must(sprint.edit(
        SprintAttributes {
            name: "Sprint vigente",
            goal: None,
            start_date: None,
            end_date: None,
        },
        new_id(),
        actor,
        later(),
    )) else {
        panic!("a changed sprint must emit an event");
    };
    must(
        repository
            .edit(updated.clone(), 1, updated_event.clone())
            .await,
    );
    let (stale, Some(stale_event)) = must(updated.edit(
        SprintAttributes {
            name: "Sprint obsoleto",
            goal: None,
            start_date: None,
            end_date: None,
        },
        new_id(),
        actor,
        later(),
    )) else {
        panic!("a changed sprint must emit an event");
    };
    let before = stored_event_ids().await;
    assert_eq!(
        must(repository.edit(stale, 1, stale_event.clone()).await),
        SavedSprintEdit::ChangedMeanwhile
    );
    assert_eq!(must(repository.find(sprint.id()).await), Some(updated));
    assert_eq!(stored_event_ids().await, before);
    assert!(!stored_event_ids().await.contains(&stale_event.id()));
}

pub async fn a_start_saves_the_active_sprint_with_its_event<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (sprint, created_event) = created(project, organization, now(), SprintState::Planned);
    must(repository.create(sprint.clone(), created_event).await);
    let actor = AccountId::new(new_id());
    let (started, event) = must(sprint.start(new_id(), actor, later()));

    assert_eq!(
        must(
            repository
                .start(started.clone(), sprint.revision(), false, event.clone())
                .await
        ),
        SavedSprintStart::Saved(Box::new(started.clone()))
    );
    assert_eq!(must(repository.find(sprint.id()).await), Some(started));
    assert!(stored_event_ids().await.contains(&event.id()));
}

pub async fn an_old_start_revision_saves_nothing<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (sprint, created_event) = created(project, organization, now(), SprintState::Planned);
    must(repository.create(sprint.clone(), created_event).await);
    let actor = AccountId::new(new_id());
    let (started, event) = must(sprint.start(new_id(), actor, later()));
    let before = stored_event_ids().await;

    assert_eq!(
        must(repository.start(started, 0, false, event.clone()).await),
        SavedSprintStart::ChangedMeanwhile
    );
    assert_eq!(must(repository.find(sprint.id()).await), Some(sprint));
    assert_eq!(stored_event_ids().await, before);
    assert!(!stored_event_ids().await.contains(&event.id()));
}

pub async fn another_active_sprint_prevents_a_start<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (active, active_event) = created(project, organization, now(), SprintState::Active);
    let (planned, planned_event) = created(project, organization, later(), SprintState::Planned);
    must(repository.create(active, active_event).await);
    must(repository.create(planned.clone(), planned_event).await);
    let actor = AccountId::new(new_id());
    let (started, event) = must(planned.start(new_id(), actor, later()));
    let before = stored_event_ids().await;

    assert_eq!(
        must(
            repository
                .start(started, planned.revision(), false, event.clone())
                .await
        ),
        SavedSprintStart::AnotherSprintActive
    );
    assert_eq!(must(repository.find(planned.id()).await), Some(planned));
    assert_eq!(stored_event_ids().await, before);
    assert!(!stored_event_ids().await.contains(&event.id()));
}

pub async fn an_old_start_revision_is_reported_before_another_active_sprint<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (active, active_event) = created(project, organization, now(), SprintState::Active);
    let (planned, planned_event) = created(project, organization, later(), SprintState::Planned);
    must(repository.create(active, active_event).await);
    must(repository.create(planned.clone(), planned_event).await);
    let (started, event) = must(planned.start(new_id(), AccountId::new(new_id()), later()));
    let before = stored_event_ids().await;

    assert_eq!(
        must(repository.start(started, 0, false, event).await),
        SavedSprintStart::ChangedMeanwhile
    );
    assert_eq!(must(repository.find(planned.id()).await), Some(planned));
    assert_eq!(stored_event_ids().await, before);
}

pub async fn an_active_sprint_in_another_project_does_not_prevent_a_start<R: SprintRepository>(
    repository: &R,
) {
    let organization = OrganizationId::new(new_id());
    let active_project = ProjectId::new(new_id());
    let target_project = ProjectId::new(new_id());
    let (active, active_event) = created(active_project, organization, now(), SprintState::Active);
    let (planned, planned_event) =
        created(target_project, organization, later(), SprintState::Planned);
    must(repository.create(active, active_event).await);
    must(repository.create(planned.clone(), planned_event).await);
    let (started, event) = must(planned.start(new_id(), AccountId::new(new_id()), later()));

    assert_eq!(
        must(
            repository
                .start(started.clone(), planned.revision(), false, event)
                .await
        ),
        SavedSprintStart::Saved(Box::new(started.clone()))
    );
    assert_eq!(must(repository.find(planned.id()).await), Some(started));
}

/// A close saves the closed sprint with its event (E6-3, D56).
pub async fn a_close_saves_the_closed_sprint_with_its_event<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (active, active_event) = created(project, organization, now(), SprintState::Active);
    must(repository.create(active.clone(), active_event).await);
    let (closed, event) = must(active.close(new_id(), AccountId::new(new_id()), later(), None));

    assert_eq!(
        must(
            repository
                .close(closed.clone(), active.revision(), None, event.clone())
                .await
        ),
        SavedSprintClose::Saved(Box::new(closed.clone()))
    );
    assert_eq!(must(repository.find(active.id()).await), Some(closed));
    assert!(stored_event_ids().await.contains(&event.id()));
}

/// A close from an old revision saves nothing, and stores no event.
pub async fn an_old_close_revision_saves_nothing<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (active, active_event) = created(project, organization, now(), SprintState::Active);
    must(repository.create(active.clone(), active_event).await);
    let (closed, event) = must(active.close(new_id(), AccountId::new(new_id()), later(), None));
    let before = stored_event_ids().await;

    assert_eq!(
        must(repository.close(closed, 0, None, event.clone()).await),
        SavedSprintClose::ChangedMeanwhile
    );
    assert_eq!(must(repository.find(active.id()).await), Some(active));
    assert_eq!(stored_event_ids().await, before);
}

/// Once the active sprint is closed, another one of the project starts: the
/// closed one no longer counts as active (D53, D56).
pub async fn a_closed_sprint_lets_another_one_start<R: SprintRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let actor = AccountId::new(new_id());
    let (active, active_event) = created(project, organization, now(), SprintState::Active);
    let (planned, planned_event) = created(project, organization, later(), SprintState::Planned);
    must(repository.create(active.clone(), active_event).await);
    must(repository.create(planned.clone(), planned_event).await);
    let (closed, event) = must(active.close(new_id(), actor, later(), Some(planned.id())));
    let destination = Some(planned.id());
    assert!(matches!(
        must(
            repository
                .close(closed, active.revision(), destination, event)
                .await
        ),
        SavedSprintClose::Saved(_)
    ));
    let (started, event) = must(planned.start(new_id(), actor, later()));

    assert_eq!(
        must(
            repository
                .start(started.clone(), planned.revision(), false, event)
                .await
        ),
        SavedSprintStart::Saved(Box::new(started))
    );
}

/// The unfinished issues only go to a planned sprint of the project (D56),
/// also when it started after whoever closes read it (D86): otherwise
/// nothing is saved.
pub async fn a_close_needs_a_planned_destination<R: SprintRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (active, event) = created(project, organization, now(), SprintState::Active);
    must(repository.create(active.clone(), event).await);
    let mut refused = vec![active.id(), SprintId::new(new_id())];
    for (project, state) in [
        (project, SprintState::Active),
        (project, SprintState::Closed),
        (ProjectId::new(new_id()), SprintState::Planned),
    ] {
        let (other, event) = created(project, organization, later(), state);
        must(repository.create(other.clone(), event).await);
        refused.push(other.id());
    }
    let before = stored_event_ids().await;
    for destination in refused {
        let actor = AccountId::new(new_id());
        let (closed, event) = must(active.close(new_id(), actor, later(), Some(destination)));
        assert_eq!(
            must(
                repository
                    .close(closed, active.revision(), Some(destination), event)
                    .await
            ),
            SavedSprintClose::DestinationNotPlanned
        );
    }
    assert_eq!(must(repository.find(active.id()).await), Some(active));
    assert_eq!(stored_event_ids().await, before);
}

/// With parallel sprints (E2-6, D86), one starts beside those active, and
/// an old revision is still refused.
pub async fn a_parallel_sprint_starts_beside_an_active_one<R: SprintRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    let organization = OrganizationId::new(new_id());
    let (active, active_event) = created(project, organization, now(), SprintState::Active);
    let (planned, planned_event) = created(project, organization, later(), SprintState::Planned);
    must(repository.create(active.clone(), active_event).await);
    must(repository.create(planned.clone(), planned_event).await);
    let (started, event) = must(planned.start(new_id(), AccountId::new(new_id()), later()));

    assert_eq!(
        must(
            repository
                .start(started.clone(), 0, true, event.clone())
                .await
        ),
        SavedSprintStart::ChangedMeanwhile
    );
    assert_eq!(
        must(
            repository
                .start(started.clone(), planned.revision(), true, event)
                .await
        ),
        SavedSprintStart::Saved(Box::new(started.clone()))
    );
    assert_eq!(must(repository.list(project).await), vec![active, started]);
}
