//! How a saved filter is rebuilt from the columns shared by both SQL
//! dialects, and how its columns are written.

use ceiba_kernel::{Id, Timestamp};
use ceiba_search::application::ports::StorageError;
use ceiba_search::domain::{
    AccountId, Columns, FilterId, FilterName, OrganizationId, ProjectId, Query, SavedFilter,
};

use crate::error::search_storage_error;

/// The values of a `saved_filter` row, after dialect-specific column reads.
pub(crate) struct SavedFilterColumns {
    pub id: String,
    pub organization_id: String,
    pub project_id: String,
    pub owner_id: String,
    pub name: String,
    pub query: String,
    pub columns: String,
    pub shared: bool,
    pub revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The names of its columns, as a row keeps them.
pub(crate) fn columns_to_text(columns: &Columns) -> String {
    let names: Vec<_> = columns
        .as_slice()
        .iter()
        .map(|column| column.as_str())
        .collect();
    names.join(",")
}

fn id_from_text(value: &str, what: &str) -> Result<Id, StorageError> {
    value
        .parse()
        .map_err(|_| search_storage_error(format!("stored {what} id {value:?} is not a UUID")))
}

/// A row that does not read is a storage error. Neither the name nor the
/// query are said in it: it reaches the logs.
pub(crate) fn filter_from_columns(
    columns: SavedFilterColumns,
) -> Result<SavedFilter, StorageError> {
    let invalid = |what: &str| {
        search_storage_error(format!(
            "stored saved filter {} {what} is not valid",
            columns.id
        ))
    };
    let name = FilterName::new(&columns.name).map_err(|_| invalid("name"))?;
    let query = Query::parse(&columns.query).map_err(|_| invalid("query"))?;
    let names: Vec<_> = columns.columns.split(',').collect();
    let shown = Columns::parse(&names).ok_or_else(|| invalid("columns"))?;
    let revision = u64::try_from(columns.revision)
        .ok()
        .filter(|revision| *revision >= 1)
        .ok_or_else(|| invalid("revision"))?;
    Ok(SavedFilter::restore(
        FilterId::new(id_from_text(&columns.id, "saved filter")?),
        OrganizationId::new(id_from_text(&columns.organization_id, "organization")?),
        ProjectId::new(id_from_text(&columns.project_id, "project")?),
        AccountId::new(id_from_text(&columns.owner_id, "account")?),
        name,
        query,
        shown,
        columns.shared,
        revision,
        columns.created_at,
        columns.updated_at,
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn row() -> SavedFilterColumns {
        let id = Id::new_v7(Timestamp::UNIX_EPOCH).to_string();
        SavedFilterColumns {
            id: id.clone(),
            organization_id: id.clone(),
            project_id: id.clone(),
            owner_id: id,
            name: "Errores".to_owned(),
            query: "type = bug".to_owned(),
            columns: "key,title".to_owned(),
            shared: false,
            revision: 1,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
        }
    }

    #[test]
    fn a_row_that_does_not_read_is_an_error_that_does_not_say_what_it_holds() {
        let filter = filter_from_columns(row()).unwrap();
        assert_eq!(columns_to_text(filter.columns()), "key,title");
        for broken in [
            SavedFilterColumns {
                name: String::new(),
                ..row()
            },
            SavedFilterColumns {
                query: "secreto = ".to_owned(),
                ..row()
            },
            SavedFilterColumns {
                columns: "key,secreto".to_owned(),
                ..row()
            },
            SavedFilterColumns {
                revision: 0,
                ..row()
            },
            SavedFilterColumns {
                owner_id: "secreto".to_owned(),
                ..row()
            },
        ] {
            let error = filter_from_columns(broken).unwrap_err();
            assert!(!error.message.contains("secreto = "), "{}", error.message);
        }
    }
}
