//! What an import knows of the project it writes in, and how the words of a
//! row become the things of that project.

use ceiba_kernel::Id;
use time::Date;

use super::import::ImportedIssue;
use crate::domain::{AccountId, IssueId, IssueType, Priority, StatusGroup};

macro_rules! reference {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Id);

        impl $name {
            pub fn new(id: Id) -> Self {
                Self(id)
            }

            pub fn as_id(&self) -> Id {
                self.0
            }
        }
    };
}

reference!(
    /// Identifier of a status in the workflow module.
    StatusId
);
reference!(
    /// Identifier of a sprint in the planning module.
    SprintId
);
reference!(
    /// Identifier of a version in the planning module.
    VersionId
);

/// Something of the project that a file refers to by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named<T> {
    pub id: T,
    pub name: String,
}

/// An issue of the project that a row may hang from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingIssue {
    pub id: IssueId,
    /// Such as `PC-12`.
    pub key: String,
    pub issue_type: IssueType,
}

/// What a file may refer to in the project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportContext {
    /// In the order of the workflow.
    pub statuses: Vec<Named<StatusId>>,
    /// Only who may be given issues.
    pub people: Vec<Named<AccountId>>,
    /// Only the sprints that are not closed, the active ones first: of two
    /// with one name, the first one is taken.
    pub sprints: Vec<Named<SprintId>>,
    /// Only the versions that are not released.
    pub versions: Vec<Named<VersionId>>,
    pub issues: Vec<ExistingIssue>,
}

/// A status a row names and the project does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewStatus {
    pub name: String,
    /// What the row says its group is, if it says.
    pub group: Option<StatusGroup>,
}

/// An issue ready to be created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueToImport {
    /// The number of its row in the file.
    pub row: u32,
    pub issue_type: IssueType,
    pub title: String,
    pub description: Option<String>,
    /// `None`: the status new issues start in.
    pub status: Option<StatusId>,
    pub assignee: Option<AccountId>,
    pub priority: Option<Priority>,
    pub points: Option<u32>,
    pub labels: Vec<String>,
    pub sprint: Option<SprintId>,
    pub version: Option<VersionId>,
    pub start: Option<Date>,
    pub due: Option<Date>,
}

/// A row turned into what the project has, and what it does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub issue: IssueToImport,
    pub new_status: Option<NewStatus>,
    pub unknown_person: Option<String>,
}

/// The names of a project, folded once to look many rows up.
pub struct ImportLookup;

impl ImportLookup {
    pub fn new(_context: &ImportContext) -> Self {
        Self
    }

    pub fn resolve(&self, issue: &ImportedIssue) -> Resolved {
        Resolved {
            issue: IssueToImport {
                row: issue.row,
                issue_type: IssueType::Task,
                title: String::new(),
                description: None,
                status: None,
                assignee: None,
                priority: None,
                points: None,
                labels: Vec::new(),
                sprint: None,
                version: None,
                start: None,
                due: None,
            },
            new_status: None,
            unknown_person: None,
        }
    }
}
