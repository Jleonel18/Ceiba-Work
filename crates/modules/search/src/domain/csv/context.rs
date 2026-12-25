//! What an import knows of the project it writes in, and how the words of a
//! row become the things of that project.

use std::collections::{HashMap, HashSet};

use ceiba_kernel::Id;
use time::Date;

use super::import::ImportedIssue;
use super::words;
use crate::domain::query::folded;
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
    /// The name folded: what makes two of them one.
    pub key: String,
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
    /// The sprint the row names, when the issue ends without one: none of
    /// them is open here, or its type has none.
    pub unknown_sprint: Option<String>,
    /// The same for the version.
    pub unknown_version: Option<String>,
}

/// The names of a project, folded once to look many rows up.
pub struct ImportLookup {
    statuses: HashMap<String, StatusId>,
    people: HashMap<String, AccountId>,
    sprints: HashMap<String, SprintId>,
    versions: HashMap<String, VersionId>,
}

impl ImportLookup {
    pub fn new(context: &ImportContext) -> Self {
        Self {
            statuses: by_name(&context.statuses),
            people: by_name(&context.people),
            sprints: by_name(&context.sprints),
            versions: by_name(&context.versions),
        }
    }

    /// What a row asks for in this project. A person it does not have leaves
    /// the issue unassigned; a sprint or a version, without it. An epic and
    /// a subtask have no sprint, and a subtask no version (D55, D84): what a
    /// file says of those is left out.
    pub fn resolve(&self, issue: &ImportedIssue) -> Resolved {
        let status = issue
            .status
            .as_deref()
            .map(|name| (name, self.statuses.get(&folded(name)).copied()));
        let assignee = issue
            .assignee
            .as_deref()
            .map(|name| (name, self.people.get(&folded(name)).copied()));
        let sprint = match issue.issue_type {
            IssueType::Epic | IssueType::Subtask => None,
            _ => first_known(&self.sprints, &issue.sprints),
        };
        let version = match issue.issue_type {
            IssueType::Subtask => None,
            _ => first_known(&self.versions, &issue.versions),
        };
        // Never lost in silence, whatever left the issue without it.
        let unknown_sprint = match sprint {
            None => issue.sprints.first().cloned(),
            Some(_) => None,
        };
        let unknown_version = match version {
            None => issue.versions.first().cloned(),
            Some(_) => None,
        };
        Resolved {
            unknown_sprint,
            unknown_version,
            new_status: match status {
                Some((name, None)) => Some(NewStatus {
                    name: name.to_owned(),
                    key: folded(name),
                    group: issue.status_group,
                }),
                _ => None,
            },
            unknown_person: match assignee {
                Some((name, None)) => Some(name.to_owned()),
                _ => None,
            },
            issue: IssueToImport {
                row: issue.row,
                issue_type: issue.issue_type,
                title: issue.title.clone(),
                description: issue.description.clone(),
                status: status.and_then(|(_, id)| id),
                assignee: assignee.and_then(|(_, id)| id),
                priority: issue.priority,
                points: issue.points,
                labels: issue.labels.clone(),
                sprint,
                version,
                start: issue.start,
                due: issue.due,
            },
        }
    }
}

/// By folded name; of two with one name, the first.
fn by_name<T: Copy>(list: &[Named<T>]) -> HashMap<String, T> {
    let mut names = HashMap::with_capacity(list.len());
    for named in list {
        names.entry(folded(&named.name)).or_insert(named.id);
    }
    names
}

fn first_known<T: Copy>(known: &HashMap<String, T>, names: &[String]) -> Option<T> {
    names
        .iter()
        .find_map(|name| known.get(&folded(name)).copied())
}

impl NewStatus {
    /// The group it is created in: what the file says, or what its name
    /// tells.
    pub fn group_to_create(&self) -> StatusGroup {
        self.group
            .unwrap_or_else(|| words::group_of_status(&self.name))
    }
}

/// Each status once, however it is written: as the first one is, with the
/// group of the first that says one.
pub fn distinct_statuses<'a>(statuses: impl IntoIterator<Item = &'a NewStatus>) -> Vec<NewStatus> {
    let mut positions: HashMap<&str, usize> = HashMap::new();
    let mut distinct: Vec<NewStatus> = Vec::new();
    for status in statuses {
        let position = *positions.entry(&status.key).or_insert(distinct.len());
        match distinct.get_mut(position) {
            Some(known) => known.group = known.group.or(status.group),
            None => distinct.push(status.clone()),
        }
    }
    distinct
}

/// Each name once, however it is written, as the first one is.
pub fn distinct_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    names
        .into_iter()
        .filter(|name| seen.insert(folded(name)))
        .map(str::to_owned)
        .collect()
}
