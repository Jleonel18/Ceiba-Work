//! Shared contract of [`SavedFilterRepository`] (E8-2). The in-memory
//! adapter and each SQL adapter run these same cases.

use std::fmt::Debug;

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{FilterSave, SavedFilterRepository};
use crate::domain::{
    AccountId, Columns, FilterAttributes, FilterChange, FilterEvent, FilterId,
    MAX_FILTERS_PER_OWNER, OrganizationId, ProjectId, Query, SavedFilter,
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

fn change(actor: AccountId, now: Timestamp) -> FilterChange {
    FilterChange {
        event_id: new_id(),
        actor,
        now,
    }
}

/// A query with every kind of value and the characters that need quoting.
const QUERY: &str = "título ~ \"con \\\"comillas\\\" y ñandú\" O prioridad >= alta \
                     Y sprint = sprintActivo() Y creada >= hoy()-2s ORDENAR POR creada DESC";

fn attributes(name: &str, shared: bool) -> FilterAttributes<'_> {
    FilterAttributes {
        name,
        query: must(Query::parse(QUERY)),
        columns: must(Columns::parse(&["due", "title", "key"]).ok_or("columns")),
        shared,
    }
}

fn created(
    project: ProjectId,
    owner: AccountId,
    name: &str,
    shared: bool,
) -> (SavedFilter, FilterEvent) {
    must(SavedFilter::create(
        FilterId::new(new_id()),
        OrganizationId::new(new_id()),
        project,
        attributes(name, shared),
        change(owner, day(1)),
    ))
}

fn edited(filter: &SavedFilter, name: &str) -> (SavedFilter, FilterEvent) {
    let attributes = FilterAttributes {
        name,
        query: Query::default(),
        columns: Columns::default(),
        shared: !filter.is_shared(),
    };
    match must(filter.edit(attributes, change(filter.owner_id(), day(3)))) {
        (edited, Some(event)) => (edited, event),
        (_, None) => panic!("a changed filter must emit an event"),
    }
}

/// Stores a filter and answers it.
async fn stored<R: SavedFilterRepository>(
    repository: &R,
    project: ProjectId,
    owner: AccountId,
    name: &str,
    shared: bool,
) -> SavedFilter {
    let (filter, event) = created(project, owner, name, shared);
    assert_eq!(
        must(repository.create(filter.clone(), event).await),
        FilterSave::Saved(Box::new(filter.clone()))
    );
    filter
}

async fn listed<R: SavedFilterRepository>(
    repository: &R,
    project: ProjectId,
    viewer: AccountId,
) -> Vec<FilterId> {
    let mut ids: Vec<_> = must(repository.list(project, viewer).await)
        .iter()
        .map(SavedFilter::id)
        .collect();
    ids.sort_unstable();
    ids
}

pub async fn a_new_filter_is_found_as_it_was_saved<R: SavedFilterRepository>(repository: &R) {
    assert_eq!(must(repository.find(FilterId::new(new_id())).await), None);
    let owner = AccountId::new(new_id());
    for shared in [false, true] {
        let filter = stored(repository, ProjectId::new(new_id()), owner, "Ñandú", shared).await;
        assert_eq!(must(repository.find(filter.id()).await), Some(filter));
    }
}

pub async fn own_and_shared_filters_are_listed<R: SavedFilterRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    let marta = AccountId::new(new_id());
    let luis = AccountId::new(new_id());
    let private = stored(repository, project, marta, "Mío", false).await;
    let shared = stored(repository, project, marta, "De todos", true).await;
    let other = stored(repository, project, luis, "Suyo", false).await;
    stored(repository, ProjectId::new(new_id()), marta, "Otro", true).await;
    let mut expected = vec![private.id(), shared.id()];
    expected.sort_unstable();
    assert_eq!(listed(repository, project, marta).await, expected);
    let mut expected = vec![shared.id(), other.id()];
    expected.sort_unstable();
    assert_eq!(listed(repository, project, luis).await, expected);
}

pub async fn a_change_is_saved_from_its_revision<R: SavedFilterRepository>(repository: &R) {
    let filter = stored(
        repository,
        ProjectId::new(new_id()),
        AccountId::new(new_id()),
        "Errores",
        false,
    )
    .await;
    let (changed, event) = edited(&filter, "Fallos");
    assert_eq!(
        must(repository.save(changed.clone(), 1, event).await),
        FilterSave::Saved(Box::new(changed.clone()))
    );
    let (stale, event) = edited(&filter, "Otro");
    assert_eq!(
        must(repository.save(stale, 1, event).await),
        FilterSave::ChangedMeanwhile
    );
    assert_eq!(must(repository.find(filter.id()).await), Some(changed));
}

pub async fn a_filter_is_deleted_from_its_revision<R: SavedFilterRepository>(repository: &R) {
    let filter = stored(
        repository,
        ProjectId::new(new_id()),
        AccountId::new(new_id()),
        "Errores",
        false,
    )
    .await;
    let remove = change(filter.owner_id(), day(2));
    assert!(!must(
        repository
            .delete(filter.id(), 7, filter.delete(remove))
            .await
    ));
    assert_eq!(
        must(repository.find(filter.id()).await),
        Some(filter.clone())
    );
    assert!(must(
        repository
            .delete(filter.id(), 1, filter.delete(remove))
            .await
    ));
    assert_eq!(must(repository.find(filter.id()).await), None);
}

async fn fill<R: SavedFilterRepository>(
    repository: &R,
    project: ProjectId,
    owner: AccountId,
    count: usize,
) {
    for number in 0..count {
        stored(repository, project, owner, &format!("F{number}"), false).await;
    }
}

pub async fn each_owner_keeps_a_limited_number_in_a_project<R: SavedFilterRepository>(
    repository: &R,
) {
    let project = ProjectId::new(new_id());
    let owner = AccountId::new(new_id());
    fill(repository, project, owner, MAX_FILTERS_PER_OWNER).await;
    let (more, event) = created(project, owner, "Uno más", false);
    assert_eq!(
        must(repository.create(more.clone(), event).await),
        FilterSave::TooMany
    );
    assert_eq!(must(repository.find(more.id()).await), None);
    stored(
        repository,
        project,
        AccountId::new(new_id()),
        "De otro",
        false,
    )
    .await;
    stored(
        repository,
        ProjectId::new(new_id()),
        owner,
        "En otro",
        false,
    )
    .await;
}

pub async fn two_saves_at_once_do_not_pass_the_limit<R: SavedFilterRepository>(repository: &R) {
    let project = ProjectId::new(new_id());
    let owner = AccountId::new(new_id());
    fill(repository, project, owner, MAX_FILTERS_PER_OWNER - 1).await;
    let (first, first_event) = created(project, owner, "Uno", false);
    let (second, second_event) = created(project, owner, "Dos", false);
    let (first, second) = futures::join!(
        repository.create(first, first_event),
        repository.create(second, second_event)
    );
    let refused = [must(first), must(second)]
        .into_iter()
        .filter(|answer| *answer == FilterSave::TooMany)
        .count();
    assert_eq!(refused, 1);
    assert_eq!(
        listed(repository, project, owner).await.len(),
        MAX_FILTERS_PER_OWNER
    );
}

/// Every change stores its event, and one that is refused stores none.
pub async fn events_are_stored_with_their_change<R: SavedFilterRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let project = ProjectId::new(new_id());
    let owner = AccountId::new(new_id());
    let (filter, first) = created(project, owner, "Errores", false);
    must(repository.create(filter.clone(), first.clone()).await);
    let (changed, refused) = edited(&filter, "Fallos");
    must(repository.save(changed.clone(), 9, refused.clone()).await);
    let (changed, second) = edited(&filter, "Fallos");
    must(repository.save(changed.clone(), 1, second.clone()).await);
    let deleted = changed.delete(change(owner, day(4)));
    must(repository.delete(changed.id(), 2, deleted.clone()).await);
    let ids = stored_event_ids().await;
    for event in [first, second, deleted] {
        assert!(ids.contains(&event.id()), "{}", event.name());
    }
    assert!(!ids.contains(&refused.id()));
}
