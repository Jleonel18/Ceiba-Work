//! A search kept with a name and the columns it is shown with (E8-2).

use std::fmt;

use ceiba_kernel::{Id, Timestamp};

use super::query;
use super::{AccountId, Columns, FilterEvent, OrganizationId, ProjectId, Query};

/// Why the fields of a filter are invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterViolation {
    NameMissing,
    NameTooLong,
    /// A control character: a name is one line.
    NameInvalidCharacter,
    /// None, one twice or one that is not a column.
    ColumnsInvalid,
}

/// The name of a filter, trimmed and limited by characters rather than
/// bytes. Names may repeat.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FilterName(String);

impl FilterName {
    pub const MAX_CHARS: usize = 64;

    pub fn new(text: &str) -> Result<Self, FilterViolation> {
        let text = text.trim();
        if text.is_empty() {
            return Err(FilterViolation::NameMissing);
        }
        if text.chars().count() > Self::MAX_CHARS {
            return Err(FilterViolation::NameTooLong);
        }
        if text.chars().any(char::is_control) {
            return Err(FilterViolation::NameInvalidCharacter);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What the list of filters is ordered by: the name without telling
    /// apart capitals or accents.
    pub fn sort_key(&self) -> String {
        query::folded(&self.0)
    }
}

impl fmt::Display for FilterName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Identifier of a [`SavedFilter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FilterId(Id);

impl FilterId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// The values to create or replace on a filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterAttributes<'a> {
    pub name: &'a str,
    pub query: Query,
    pub columns: Columns,
    pub shared: bool,
}

/// Who changes a filter and when, with the identifier of its event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilterChange {
    pub event_id: Id,
    pub actor: AccountId,
    pub now: Timestamp,
}

/// A saved filter of a project, private unless its owner shares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedFilter {
    id: FilterId,
    organization_id: OrganizationId,
    project_id: ProjectId,
    owner_id: AccountId,
    name: FilterName,
    query: Query,
    columns: Columns,
    shared: bool,
    revision: u64,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl SavedFilter {
    /// Its owner is the one who saves it.
    pub fn create(
        id: FilterId,
        organization_id: OrganizationId,
        project_id: ProjectId,
        attributes: FilterAttributes<'_>,
        change: FilterChange,
    ) -> Result<(Self, FilterEvent), FilterViolation> {
        let filter = Self {
            id,
            organization_id,
            project_id,
            owner_id: change.actor,
            name: FilterName::new(attributes.name)?,
            query: attributes.query,
            columns: attributes.columns,
            shared: attributes.shared,
            revision: 1,
            created_at: change.now,
            updated_at: change.now,
        };
        let event = FilterEvent::FilterSaved {
            event_id: change.event_id,
            organization_id,
            project_id,
            filter_id: id,
            revision: filter.revision,
            shared: filter.shared,
            account_id: change.actor,
            occurred_at: change.now,
        };
        Ok((filter, event))
    }

    /// Replaces its fields. Without a change it keeps its revision and has
    /// no event.
    pub fn edit(
        &self,
        attributes: FilterAttributes<'_>,
        change: FilterChange,
    ) -> Result<(Self, Option<FilterEvent>), FilterViolation> {
        let name = FilterName::new(attributes.name)?;
        if self.name == name
            && self.query == attributes.query
            && self.columns == attributes.columns
            && self.shared == attributes.shared
        {
            return Ok((self.clone(), None));
        }
        let filter = Self {
            name,
            query: attributes.query,
            columns: attributes.columns,
            shared: attributes.shared,
            revision: self.revision + 1,
            // Never back in time, even if the clock was set back.
            updated_at: change.now.max(self.updated_at),
            ..self.clone()
        };
        let event = FilterEvent::FilterEdited {
            event_id: change.event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            filter_id: self.id,
            revision: filter.revision,
            shared: filter.shared,
            account_id: change.actor,
            occurred_at: filter.updated_at,
        };
        Ok((filter, Some(event)))
    }

    /// The event of deleting it.
    pub fn delete(&self, change: FilterChange) -> FilterEvent {
        FilterEvent::FilterDeleted {
            event_id: change.event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            filter_id: self.id,
            shared: self.shared,
            account_id: change.actor,
            occurred_at: change.now.max(self.updated_at),
        }
    }

    /// A private filter does not exist for anyone else.
    pub fn is_visible_to(&self, account: AccountId) -> bool {
        self.shared || self.owner_id == account
    }

    /// Only its owner edits it.
    pub fn may_be_edited_by(&self, account: AccountId) -> bool {
        self.owner_id == account
    }

    /// Its owner, and a shared one also who manages the shared ones.
    pub fn may_be_deleted_by(&self, account: AccountId, manages_shared: bool) -> bool {
        self.owner_id == account || (self.shared && manages_shared)
    }

    /// Rebuilds a filter already stored by an adapter.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: FilterId,
        organization_id: OrganizationId,
        project_id: ProjectId,
        owner_id: AccountId,
        name: FilterName,
        query: Query,
        columns: Columns,
        shared: bool,
        revision: u64,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            organization_id,
            project_id,
            owner_id,
            name,
            query,
            columns,
            shared,
            revision,
            created_at,
            updated_at,
        }
    }

    pub fn id(&self) -> FilterId {
        self.id
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn owner_id(&self) -> AccountId {
        self.owner_id
    }

    pub fn name(&self) -> &FilterName {
        &self.name
    }

    pub fn query(&self) -> &Query {
        &self.query
    }

    pub fn columns(&self) -> &Columns {
        &self.columns
    }

    pub fn is_shared(&self) -> bool {
        self.shared
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}
