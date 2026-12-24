//! Shared contract of [`VersionRepository`] (E7-1, D84). The in-memory
//! adapter and each SQL adapter run these same cases.

use std::fmt::Debug;

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{SavedVersion, VersionRepository};
use crate::domain::{
    AccountId, OrganizationId, ProjectId, Version, VersionAttributes, VersionChange, VersionEvent,
    VersionId,
};

fn must<T, E: Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("contract setup or repository operation failed: {error:?}"),
    }
}

fn day(day: u8) -> Timestamp {
    must(Timestamp::parse_rfc3339(&format!(
        "2026-12-{day:02}T10:00:00Z"
    )))
}

fn new_id() -> Id {
    Id::new_v7(day(1))
}

fn change(now: Timestamp) -> VersionChange {
    VersionChange {
        event_id: new_id(),
        actor: AccountId::new(new_id()),
        now,
    }
}

fn attributes(name: &str) -> VersionAttributes<'_> {
    VersionAttributes {
        name,
        description: Some("Lo que trae"),
        release_date: Some("2027-01-15"),
    }
}

fn created(project: ProjectId, name: &str, at: Timestamp) -> (Version, VersionEvent) {
    must(Version::create(
        VersionId::new(new_id()),
        OrganizationId::new(new_id()),
        project,
        attributes(name),
        change(at),
    ))
}

fn edited(version: &Version, name: &str) -> (Version, VersionEvent) {
    match must(version.edit(
        VersionAttributes {
            name,
            description: None,
            release_date: None,
        },
        change(day(3)),
    )) {
        (edited, Some(event)) => (edited, event),
        (_, None) => panic!("a changed version must emit an event"),
    }
}

/// Stores a version of the project and answers it.
async fn stored<R: VersionRepository>(
    repository: &R,
    project: ProjectId,
    name: &str,
    at: Timestamp,
) -> Version {
    let (version, event) = created(project, name, at);
    assert_eq!(
        must(repository.create(version.clone(), event).await),
        SavedVersion::Saved(Box::new(version.clone()))
    );
    version
}

pub async fn a_new_version_is_found<R: VersionRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    assert_eq!(must(repository.find(VersionId::new(new_id())).await), None);
    let version = stored(repository, project, "1.0", day(1)).await;
    assert_eq!(must(repository.find(version.id()).await), Some(version));
}

pub async fn versions_are_listed_by_creation_time<R: VersionRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    let last = stored(repository, project, "1.0", day(2)).await;
    let first = stored(repository, project, "2.0", day(1)).await;
    // The same name in another project, which is not in the list.
    stored(repository, ProjectId::new(new_id()), "1.0", day(1)).await;
    assert_eq!(must(repository.list(project).await), [first, last]);
}

pub async fn a_name_is_taken_once_per_project<R: VersionRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    let beta = stored(repository, project, "Edición Ñandú", day(1)).await;
    let (repeated, event) = created(project, "EDICIÓN ÑANDÚ", day(2));
    assert_eq!(
        must(repository.create(repeated, event).await),
        SavedVersion::NameTaken
    );
    let other = stored(repository, project, "1.0", day(2)).await;
    let (renamed, event) = edited(&other, "edición ñandú");
    assert_eq!(
        must(repository.save(renamed, 1, event).await),
        SavedVersion::NameTaken
    );
    assert_eq!(must(repository.list(project).await), [beta.clone(), other]);
    // Its own name in another case is not taken.
    let (renamed, event) = edited(&beta, "EDICIÓN ÑANDÚ");
    assert_eq!(
        must(repository.save(renamed.clone(), 1, event).await),
        SavedVersion::Saved(Box::new(renamed))
    );
}

pub async fn a_change_is_saved_from_its_revision<R: VersionRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    let version = stored(repository, project, "1.0", day(1)).await;
    let (changed, event) = edited(&version, "1.0.1");
    assert_eq!(
        must(repository.save(changed.clone(), 1, event).await),
        SavedVersion::Saved(Box::new(changed.clone()))
    );
    let (stale, event) = edited(&version, "Otra");
    assert_eq!(
        must(repository.save(stale, 1, event).await),
        SavedVersion::ChangedMeanwhile
    );
    let (released, event) = must(changed.release(None, change(day(4))));
    assert_eq!(
        must(repository.save(released.clone(), 2, event).await),
        SavedVersion::Saved(Box::new(released.clone()))
    );
    assert_eq!(released.released_at(), Some(day(4)));
    assert_eq!(must(repository.find(version.id()).await), Some(released));
}

/// Every change stores its event, and one that is refused stores none.
pub async fn events_are_stored_with_their_change<R: VersionRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let (version, first) = created(project, "1.0", day(1));
    must(repository.create(version.clone(), first.clone()).await);
    let (repeated, refused) = created(project, "1.0", day(1));
    must(repository.create(repeated, refused.clone()).await);
    let (released, last) = must(version.release(None, change(day(2))));
    must(repository.save(released.clone(), 9, last.clone()).await);
    let ids = stored_event_ids().await;
    assert!(ids.contains(&first.id()));
    assert!(!ids.contains(&refused.id()));
    assert!(!ids.contains(&last.id()));
    must(repository.save(released, 1, last.clone()).await);
    assert!(stored_event_ids().await.contains(&last.id()));
}
