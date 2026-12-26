//! What the rows of an imported file say.

use std::collections::{HashMap, HashSet};

use time::Date;

use super::codec;
use super::columns::Column;
use super::dates;
use super::problem::{
    FileError, MAX_IMPORT_BYTES, MAX_IMPORT_ROWS, MAX_IMPORTED_DESCRIPTION, RowProblem,
};
use super::words;
use crate::domain::query::folded;
use crate::domain::{IssueType, Priority, StatusGroup};

/// An issue as a row of a file says it, not yet matched with the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedIssue {
    /// The number of its row as a spreadsheet shows it: the header is 1.
    pub row: u32,
    /// The key and the identifier it had where it comes from, which the
    /// parents of other rows may name.
    pub key: Option<String>,
    pub file_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub issue_type: IssueType,
    pub status: Option<String>,
    pub status_group: Option<StatusGroup>,
    pub priority: Option<Priority>,
    pub points: Option<u32>,
    pub assignee: Option<String>,
    pub labels: Vec<String>,
    /// Names, in the order of the file.
    pub sprints: Vec<String>,
    pub versions: Vec<String>,
    /// The ways the row names its parent, by key or identifier.
    pub parents: Vec<String>,
    pub start: Option<Date>,
    pub due: Option<Date>,
}

/// A row, with why it cannot be imported as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedRow {
    pub issue: ImportedIssue,
    pub problem: Option<RowProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFile {
    pub rows: Vec<ImportedRow>,
    /// The headers that are not imported, each one once.
    pub ignored_columns: Vec<String>,
}

/// Where each column is. Jira repeats some.
type Columns = HashMap<Column, Vec<usize>>;

/// Reads a CSV file, ours or Jira's.
pub fn read_import(bytes: &[u8]) -> Result<ImportFile, FileError> {
    if bytes.len() > MAX_IMPORT_BYTES {
        return Err(FileError::TooLarge);
    }
    let (header, records) = codec::read(bytes, MAX_IMPORT_ROWS)?;
    let mut columns = Columns::new();
    let mut ignored_columns = Vec::new();
    let mut ignored = HashSet::new();
    for (position, name) in header.cells.iter().enumerate() {
        match Column::imported(name) {
            Some(column) => columns.entry(column).or_default().push(position),
            None if !name.trim().is_empty() && ignored.insert(folded(name.trim())) => {
                ignored_columns.push(name.trim().to_owned());
            }
            None => {}
        }
    }
    if !columns.contains_key(&Column::Title) {
        return Err(FileError::NoTitleColumn);
    }
    let ours = Column::all_exported(&header.cells);
    let rows = records
        .into_iter()
        .map(|mut record| {
            // Only an export of ours has marks inside its cells: elsewhere
            // they are part of the text, such as `['a','-']`.
            for cell in &mut record.cells {
                *cell = if ours {
                    codec::unguarded(cell)
                } else {
                    codec::unguarded_start(cell).to_owned()
                };
            }
            row(record.number, &record.cells, &columns)
        })
        .collect();
    Ok(ImportFile {
        rows,
        ignored_columns,
    })
}

fn row(number: u32, cells: &[String], columns: &Columns) -> ImportedRow {
    // The cells of a column that say something.
    let all = |column| {
        columns
            .get(&column)
            .into_iter()
            .flatten()
            .filter_map(|position| cells.get(*position))
            .filter(|cell| !cell.trim().is_empty())
    };
    let first = |column| all(column).next().map(|cell| cell.trim().to_owned());
    let list = |column| all(column).map(|cell| cell.trim().to_owned()).collect();

    let mut problem = None;
    let points = first(Column::Points).and_then(|text| {
        let points = words::points(&text);
        if points.is_none() {
            problem = Some(RowProblem::InvalidPoints);
        }
        points
    });
    let mut day = |column| {
        let text = first(column)?;
        let day = dates::day(&text);
        if day.is_none() {
            problem = problem.or(Some(RowProblem::InvalidDate));
        }
        day
    };
    let (start, due) = (day(Column::Start), day(Column::Due));

    // As it was written, spaces and all.
    let description = all(Column::Description).next().cloned();
    if description
        .as_ref()
        .is_some_and(|text| text.len() > MAX_IMPORTED_DESCRIPTION)
    {
        problem = problem.or(Some(RowProblem::DescriptionTooLong));
    }

    let mut seen = HashSet::new();
    let labels = all(Column::Labels)
        .flat_map(|cell| cell.split(','))
        .map(str::trim)
        .filter(|label| !label.is_empty() && seen.insert(label.to_lowercase()))
        .map(str::to_owned)
        .collect();

    let issue = ImportedIssue {
        row: number,
        key: first(Column::Key),
        file_id: first(Column::Id),
        title: first(Column::Title).unwrap_or_default(),
        description,
        issue_type: first(Column::Type)
            .and_then(|word| words::issue_type(&word))
            .unwrap_or(IssueType::Task),
        status: first(Column::Status),
        status_group: first(Column::Group).and_then(|word| words::group_of_category(&word)),
        priority: first(Column::Priority).and_then(|word| words::priority(&word)),
        points,
        assignee: first(Column::Assignee),
        labels,
        sprints: list(Column::Sprint),
        versions: list(Column::Version),
        parents: list(Column::Parent),
        start,
        due,
    };
    ImportedRow { issue, problem }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn repeated_columns_are_read_together_and_others_listed_once() {
        let file =
            "Summary,Labels,Sprint,Labels,Sprint,Watchers,Watchers,\nA,\"x, y\",S1,X,S2,a,b,c";
        let read = read_import(file.as_bytes()).unwrap();
        let issue = &read.rows[0].issue;
        assert_eq!(issue.labels, ["x", "y"]);
        assert_eq!(issue.sprints, ["S1", "S2"]);
        assert_eq!(read.ignored_columns, ["Watchers"]);
    }

    #[test]
    fn an_empty_cell_says_nothing() {
        let read = read_import(b"Summary,Type,Points,Due date\n x ,,  ,").unwrap();
        let row = &read.rows[0];
        assert_eq!(row.issue.title, "x");
        assert_eq!(row.issue.issue_type, IssueType::Task);
        assert_eq!(
            (row.issue.points, row.issue.due, row.problem),
            (None, None, None)
        );
    }
}
