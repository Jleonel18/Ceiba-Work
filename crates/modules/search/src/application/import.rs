use std::collections::HashMap;

use super::ports::{
    CreateOutcome, CreateStatusOutcome, ImportTarget, ProjectAccess, ProjectPermission,
    SearchAction, StorageError,
};
use crate::domain::{
    AccountId, FileError, ImportFile, ImportLookup, IssueId, IssueToImport, NewStatus,
    OrganizationId, ParentRef, ProjectId, RowProblem, StatusId, distinct_names, distinct_statuses,
    plan_import, read_import,
};

/// Why a file was not looked at or imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
    File(FileError),
    /// What was already created stays.
    Storage(StorageError),
}

impl From<StorageError> for ImportError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<FileError> for ImportError {
    fn from(error: FileError) -> Self {
        Self::File(error)
    }
}

/// A row that was not created, or was created without all it asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowFailure {
    pub row: u32,
    pub problem: RowProblem,
    /// The issue is there, though a step after creating it was refused.
    pub created: bool,
}

/// What importing a file would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreview {
    pub rows: usize,
    /// Those that would be created.
    pub ready: usize,
    /// The statuses those name and the project does not have.
    pub missing_statuses: Vec<String>,
    pub can_create_statuses: bool,
    /// The people those name who cannot be given issues here.
    pub unknown_people: Vec<String>,
    /// The sprints those name that are not open here: they end without one.
    pub unknown_sprints: Vec<String>,
    /// The same for the versions.
    pub unknown_versions: Vec<String>,
    pub ignored_columns: Vec<String>,
    /// By row.
    pub problems: Vec<RowFailure>,
}

/// What an import did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub created: usize,
    /// By row: those not created, and those created without all they asked
    /// for, which count in `created` too.
    pub failed: Vec<RowFailure>,
}

/// A row of the plan, matched with the project and checked.
struct Prepared {
    issue: IssueToImport,
    parent: Option<ParentRef>,
    new_status: Option<NewStatus>,
    unknown_person: Option<String>,
    unknown_sprint: Option<String>,
    unknown_version: Option<String>,
    problem: Option<RowProblem>,
}

/// What looking at a file and importing it share: everything but storing.
struct Preparation {
    /// Parents before children.
    rows: Vec<Prepared>,
    ignored_columns: Vec<String>,
}

/// Who asks, and where.
type Asked = (AccountId, OrganizationId, ProjectId);

async fn may<A: ProjectAccess>(
    access: &A,
    (actor, organization, project): Asked,
    action: SearchAction,
) -> Result<(), ImportError> {
    match access
        .permission(actor, organization, project, action)
        .await?
    {
        ProjectPermission::Allowed => Ok(()),
        ProjectPermission::NotAllowed => Err(ImportError::NotAllowed),
        ProjectPermission::NotFound => Err(ImportError::NotFound),
    }
}

/// A file that who asks may import, read and not yet checked against the
/// project. Only [`ImportIssues::read`] and looking make one, so the
/// permission was asked before.
#[derive(Debug)]
pub struct FileToImport {
    asked: Asked,
    file: ImportFile,
}

impl FileToImport {
    /// How many rows it has, so that whoever limits how much is written can
    /// charge for them before anything is.
    pub fn rows(&self) -> usize {
        self.file.rows.len()
    }
}

/// Asks the permission first, then reads the file.
async fn read<A: ProjectAccess>(
    access: &A,
    asked: Asked,
    file: &[u8],
) -> Result<FileToImport, ImportError> {
    may(access, asked, SearchAction::Import).await?;
    Ok(FileToImport {
        asked,
        file: read_import(file)?,
    })
}

/// Checks each row of a file against the project.
async fn prepare<T: ImportTarget>(
    target: &T,
    FileToImport { asked, file }: FileToImport,
    create_statuses: bool,
) -> Result<Preparation, ImportError> {
    let (actor, organization, project) = asked;
    let context = target.context(actor, organization, project).await?;
    let lookup = ImportLookup::new(&context);
    let planned = plan_import(file.rows, &context.issues);
    let mut rows: Vec<Prepared> = Vec::with_capacity(planned.len());
    for planned in planned {
        let resolved = lookup.resolve(&planned.issue);
        let (parent_type, parent_problem) = match planned.parent {
            // In a row without problem the parent is an earlier one.
            Some(ParentRef::Row(position)) => rows.get(position).map_or((None, None), |row| {
                let failed = row.problem.map(|_| RowProblem::ParentFailed);
                (Some(row.issue.issue_type), failed)
            }),
            Some(ParentRef::Existing(_, issue_type)) => (Some(issue_type), None),
            None => (None, None),
        };
        let problem = planned
            .problem
            .or(parent_problem)
            .or_else(|| {
                let status = resolved.new_status.as_ref().filter(|_| create_statuses)?;
                target.check_status(&status.name)
            })
            .or_else(|| target.check(&resolved.issue, parent_type));
        rows.push(Prepared {
            issue: resolved.issue,
            parent: planned.parent,
            new_status: resolved.new_status,
            unknown_person: resolved.unknown_person,
            unknown_sprint: resolved.unknown_sprint,
            unknown_version: resolved.unknown_version,
            problem,
        });
    }
    Ok(Preparation {
        rows,
        ignored_columns: file.ignored_columns,
    })
}

impl Preparation {
    /// The rows that can be created, in the order of the file.
    fn ready(&self) -> Vec<&Prepared> {
        let mut ready: Vec<&Prepared> = self
            .rows
            .iter()
            .filter(|row| row.problem.is_none())
            .collect();
        ready.sort_by_key(|row| row.issue.row);
        ready
    }

    fn missing_statuses(&self) -> Vec<NewStatus> {
        distinct_statuses(
            self.ready()
                .into_iter()
                .filter_map(|row| row.new_status.as_ref()),
        )
    }
}

/// Query use case: what importing a file would do, without storing anything
/// (E8-5).
pub struct LookAtImport<'a, T, A> {
    target: &'a T,
    access: &'a A,
}

impl<'a, T: ImportTarget, A: ProjectAccess> LookAtImport<'a, T, A> {
    pub fn new(target: &'a T, access: &'a A) -> Self {
        Self { target, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        file: &[u8],
        create_statuses: bool,
    ) -> Result<ImportPreview, ImportError> {
        let file = read(self.access, (actor, organization, project), file).await?;
        let prepared = prepare(self.target, file, create_statuses).await?;
        let can_create_statuses = self
            .access
            .permission(actor, organization, project, SearchAction::CreateStatuses)
            .await?
            == ProjectPermission::Allowed;
        let ready = prepared.ready();
        let unknown = |name: fn(&Prepared) -> Option<&str>| {
            distinct_names(ready.iter().filter_map(|row| name(row)))
        };
        let unknown_people = unknown(|row| row.unknown_person.as_deref());
        let unknown_sprints = unknown(|row| row.unknown_sprint.as_deref());
        let unknown_versions = unknown(|row| row.unknown_version.as_deref());
        let mut problems: Vec<RowFailure> = prepared
            .rows
            .iter()
            .filter_map(|row| {
                row.problem.map(|problem| RowFailure {
                    row: row.issue.row,
                    problem,
                    created: false,
                })
            })
            .collect();
        problems.sort_by_key(|failure| failure.row);
        let missing_statuses = prepared
            .missing_statuses()
            .into_iter()
            .map(|status| status.name)
            .collect();
        Ok(ImportPreview {
            rows: prepared.rows.len(),
            ready: ready.len(),
            missing_statuses,
            can_create_statuses,
            unknown_people,
            unknown_sprints,
            unknown_versions,
            ignored_columns: prepared.ignored_columns,
            problems,
        })
    }
}

/// Use case: creates the issues of a CSV file (E8-5). Not all or nothing:
/// the report says which rows were not created. Nothing is overwritten.
pub struct ImportIssues<'a, T, A> {
    target: &'a T,
    access: &'a A,
}

impl<'a, T: ImportTarget, A: ProjectAccess> ImportIssues<'a, T, A> {
    pub fn new(target: &'a T, access: &'a A) -> Self {
        Self { target, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        file: &[u8],
        create_statuses: bool,
    ) -> Result<ImportReport, ImportError> {
        let file = self.read(actor, organization, project, file).await?;
        self.import(file, create_statuses).await
    }

    /// The first half of [`Self::execute`], for who has to know the size of
    /// the file before anything is created.
    pub async fn read(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        file: &[u8],
    ) -> Result<FileToImport, ImportError> {
        read(self.access, (actor, organization, project), file).await
    }

    /// The second half: creates the issues of a file already read.
    pub async fn import(
        &self,
        file: FileToImport,
        create_statuses: bool,
    ) -> Result<ImportReport, ImportError> {
        let asked = file.asked;
        let (actor, organization, project) = asked;
        let prepared = prepare(self.target, file, create_statuses).await?;
        // By the key of each name: the new status, or why it is not there.
        let mut statuses: HashMap<String, Result<StatusId, RowProblem>> = HashMap::new();
        if create_statuses {
            let missing = prepared.missing_statuses();
            if !missing.is_empty() {
                // Before anything is created.
                may(self.access, asked, SearchAction::CreateStatuses).await?;
            }
            for status in missing {
                let group = status.group_to_create();
                let outcome = match self
                    .target
                    .create_status(actor, organization, project, &status.name, group)
                    .await?
                {
                    CreateStatusOutcome::Created(id) => Ok(id),
                    CreateStatusOutcome::Refused(problem) => Err(problem),
                };
                statuses.insert(status.key, outcome);
            }
        }

        // The issue of each row, by its position in the plan.
        let mut created: Vec<Option<IssueId>> = Vec::with_capacity(prepared.rows.len());
        let mut failed = Vec::new();
        for row in prepared.rows {
            let number = row.issue.row;
            let mut failure = |problem, created| {
                failed.push(RowFailure {
                    row: number,
                    problem,
                    created,
                });
            };
            let status = row
                .new_status
                .and_then(|status| statuses.get(&status.key).copied())
                .transpose();
            let parent = match row.parent {
                Some(ParentRef::Row(position)) => created
                    .get(position)
                    .copied()
                    .flatten()
                    .map(Some)
                    .ok_or(RowProblem::ParentFailed),
                Some(ParentRef::Existing(id, _)) => Ok(Some(id)),
                None => Ok(None),
            };
            let (status, parent) = match (row.problem, status, parent) {
                (None, Ok(status), Ok(parent)) => (status, parent),
                (Some(problem), _, _) | (None, Err(problem), _) | (None, _, Err(problem)) => {
                    failure(problem, false);
                    created.push(None);
                    continue;
                }
            };
            let mut issue = row.issue;
            // Without a new one it keeps the one it was matched with, or
            // none: the first one.
            issue.status = status.or(issue.status);
            let outcome = self
                .target
                .create(actor, organization, project, &issue, parent)
                .await?;
            created.push(match outcome {
                CreateOutcome::Created { id, problem } => {
                    if let Some(problem) = problem {
                        failure(problem, true);
                    }
                    Some(id)
                }
                CreateOutcome::Refused(problem) => {
                    failure(problem, false);
                    None
                }
            });
        }
        failed.sort_by_key(|failure| failure.row);
        Ok(ImportReport {
            created: created.iter().flatten().count(),
            failed,
        })
    }
}
