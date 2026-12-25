//! The saved filters of a project (E8-2): list, save, edit and delete them.

use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    FilterEventPublisher, FilterSave, ProjectAccess, ProjectPermission, SavedFilterRepository,
    SearchAction, StorageError,
};
use crate::domain::{
    AccountId, Columns, FilterAttributes, FilterChange, FilterId, FilterViolation, OrganizationId,
    ProjectId, Query, QueryError, SavedFilter,
};

/// Why what was asked of the saved filters was not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterError {
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
    /// No such filter for the actor: a private one of someone else included.
    FilterNotFound,
    Violation(FilterViolation),
    /// The text is not a query.
    Query(QueryError),
    /// The owner already has as many filters as may be kept in the project.
    TooMany,
    ChangedMeanwhile,
    Storage(StorageError),
}

impl From<StorageError> for FilterError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<FilterViolation> for FilterError {
    fn from(violation: FilterViolation) -> Self {
        Self::Violation(violation)
    }
}

impl From<QueryError> for FilterError {
    fn from(error: QueryError) -> Self {
        Self::Query(error)
    }
}

/// The fields a member gives to a filter, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterDraft {
    pub name: String,
    pub query: String,
    /// `None` is the default ones for a new filter, and those it has for an
    /// edit.
    pub columns: Option<Vec<String>>,
    pub shared: bool,
}

/// Asks projects whether the actor may do something in it.
async fn authorize<A: ProjectAccess>(
    access: &A,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
    action: SearchAction,
) -> Result<(), FilterError> {
    match access
        .permission(actor, organization, project, action)
        .await?
    {
        ProjectPermission::Allowed => Ok(()),
        ProjectPermission::NotAllowed => Err(FilterError::NotAllowed),
        ProjectPermission::NotFound => Err(FilterError::NotFound),
    }
}

/// The filter of the project that the actor sees. A private one of someone
/// else does not exist for them.
async fn visible<R: SavedFilterRepository>(
    filters: &R,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
    filter: FilterId,
) -> Result<SavedFilter, FilterError> {
    filters
        .find(filter)
        .await?
        .filter(|found| {
            found.project_id() == project
                && found.organization_id() == organization
                && found.is_visible_to(actor)
        })
        .ok_or(FilterError::FilterNotFound)
}

fn saved(answer: FilterSave) -> Result<SavedFilter, FilterError> {
    match answer {
        FilterSave::Saved(filter) => Ok(*filter),
        FilterSave::TooMany => Err(FilterError::TooMany),
        FilterSave::ChangedMeanwhile => Err(FilterError::ChangedMeanwhile),
    }
}

/// The columns a draft names, or else `otherwise`.
fn columns(draft: &FilterDraft, otherwise: Columns) -> Result<Columns, FilterViolation> {
    match &draft.columns {
        None => Ok(otherwise),
        Some(names) => Columns::parse(names).ok_or(FilterViolation::ColumnsInvalid),
    }
}

/// Lists the filters the actor sees: theirs and the shared ones.
pub struct ListFilters<'a, R, A> {
    filters: &'a R,
    access: &'a A,
}

impl<'a, R, A> ListFilters<'a, R, A>
where
    R: SavedFilterRepository,
    A: ProjectAccess,
{
    pub fn new(filters: &'a R, access: &'a A) -> Self {
        Self { filters, access }
    }

    /// By name, without telling apart capitals or accents, then by
    /// identifier.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Vec<SavedFilter>, FilterError> {
        authorize(
            self.access,
            actor,
            organization,
            project,
            SearchAction::View,
        )
        .await?;
        let mut filters = self.filters.list(project, actor).await?;
        filters.sort_by_cached_key(|filter| (filter.name().sort_key(), filter.id()));
        Ok(filters)
    }
}

/// Saves a new filter of the actor.
pub struct SaveFilter<'a, R, A, E, C, G> {
    filters: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> SaveFilter<'a, R, A, E, C, G>
where
    R: SavedFilterRepository,
    A: ProjectAccess,
    E: FilterEventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(filters: &'a R, access: &'a A, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            filters,
            access,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        draft: FilterDraft,
    ) -> Result<SavedFilter, FilterError> {
        authorize(
            self.access,
            actor,
            organization,
            project,
            SearchAction::View,
        )
        .await?;
        if draft.shared {
            authorize(
                self.access,
                actor,
                organization,
                project,
                SearchAction::Share,
            )
            .await?;
        }
        let attributes = FilterAttributes {
            name: &draft.name,
            columns: columns(&draft, Columns::default())?,
            query: Query::parse(&draft.query)?,
            shared: draft.shared,
        };
        let (filter, event) = SavedFilter::create(
            FilterId::new(self.ids.generate()),
            organization,
            project,
            attributes,
            FilterChange {
                event_id: self.ids.generate(),
                actor,
                now: self.clock.now(),
            },
        )?;
        let filter = saved(self.filters.create(filter, event.clone()).await?)?;
        // Already stored with the filter; telling the others is best effort,
        // as in the other modules.
        let _ = self.events.publish(event).await;
        Ok(filter)
    }
}

/// Edits a filter still at the revision the actor read.
pub struct EditFilter<'a, R, A, E, C, G> {
    filters: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> EditFilter<'a, R, A, E, C, G>
where
    R: SavedFilterRepository,
    A: ProjectAccess,
    E: FilterEventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(filters: &'a R, access: &'a A, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            filters,
            access,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        filter: FilterId,
        revision: u64,
        draft: FilterDraft,
    ) -> Result<SavedFilter, FilterError> {
        authorize(
            self.access,
            actor,
            organization,
            project,
            SearchAction::View,
        )
        .await?;
        let current = visible(self.filters, actor, organization, project, filter).await?;
        if !current.may_be_edited_by(actor) {
            return Err(FilterError::NotAllowed);
        }
        if draft.shared {
            authorize(
                self.access,
                actor,
                organization,
                project,
                SearchAction::Share,
            )
            .await?;
        }
        if current.revision() != revision {
            return Err(FilterError::ChangedMeanwhile);
        }
        let attributes = FilterAttributes {
            name: &draft.name,
            columns: columns(&draft, current.columns().clone())?,
            query: Query::parse(&draft.query)?,
            shared: draft.shared,
        };
        let (edited, event) = current.edit(
            attributes,
            FilterChange {
                event_id: self.ids.generate(),
                actor,
                now: self.clock.now(),
            },
        )?;
        let Some(event) = event else {
            return Ok(edited);
        };
        let edited = saved(self.filters.save(edited, revision, event.clone()).await?)?;
        let _ = self.events.publish(event).await;
        Ok(edited)
    }
}

/// Deletes a filter.
pub struct DeleteFilter<'a, R, A, E, C, G> {
    filters: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> DeleteFilter<'a, R, A, E, C, G>
where
    R: SavedFilterRepository,
    A: ProjectAccess,
    E: FilterEventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(filters: &'a R, access: &'a A, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            filters,
            access,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        filter: FilterId,
    ) -> Result<(), FilterError> {
        authorize(
            self.access,
            actor,
            organization,
            project,
            SearchAction::View,
        )
        .await?;
        let current = visible(self.filters, actor, organization, project, filter).await?;
        let manages_shared = !current.may_be_deleted_by(actor, false)
            && self
                .access
                .permission(actor, organization, project, SearchAction::ManageShared)
                .await?
                == ProjectPermission::Allowed;
        if !current.may_be_deleted_by(actor, manages_shared) {
            return Err(FilterError::NotAllowed);
        }
        let event = current.delete(FilterChange {
            event_id: self.ids.generate(),
            actor,
            now: self.clock.now(),
        });
        if !self
            .filters
            .delete(filter, current.revision(), event.clone())
            .await?
        {
            return Err(FilterError::ChangedMeanwhile);
        }
        let _ = self.events.publish(event).await;
        Ok(())
    }
}
