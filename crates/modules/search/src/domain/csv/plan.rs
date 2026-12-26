//! The order the rows of a file are created in: parents before children.

use std::collections::HashMap;

use super::context::ExistingIssue;
use super::import::{ImportedIssue, ImportedRow};
use super::problem::RowProblem;
use crate::domain::query::folded;
use crate::domain::{IssueId, IssueType};

/// What a row hangs from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentRef {
    /// The row at that position of the plan: an earlier one, unless both are
    /// in a cycle.
    Row(usize),
    /// An issue the project already has.
    Existing(IssueId, IssueType),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedIssue {
    pub issue: ImportedIssue,
    pub parent: Option<ParentRef>,
    pub problem: Option<RowProblem>,
}

/// Puts every parent before its children and marks the rows whose parent is
/// not found, those in a cycle and those under a row with a problem. A
/// parent is looked for in the file, by key or identifier, and then in the
/// project by key.
pub fn plan_import(rows: Vec<ImportedRow>, existing: &[ExistingIssue]) -> Vec<PlannedIssue> {
    let mut in_file: HashMap<String, usize> = HashMap::new();
    for (position, row) in rows.iter().enumerate() {
        for name in row.issue.key.iter().chain(&row.issue.file_id) {
            in_file.entry(folded(name)).or_insert(position);
        }
    }
    let in_project: HashMap<String, &ExistingIssue> = existing
        .iter()
        .map(|issue| (folded(&issue.key), issue))
        .collect();

    let mut planned: Vec<PlannedIssue> = rows
        .into_iter()
        .map(|row| {
            let names: Vec<String> = row.issue.parents.iter().map(|name| folded(name)).collect();
            let parent = names
                .iter()
                .find_map(|name| in_file.get(name))
                .map(|position| ParentRef::Row(*position))
                .or_else(|| {
                    let found = names.iter().find_map(|name| in_project.get(name))?;
                    Some(ParentRef::Existing(found.id, found.issue_type))
                });
            let not_found =
                (parent.is_none() && !names.is_empty()).then_some(RowProblem::ParentNotFound);
            PlannedIssue {
                problem: row.problem.or(not_found),
                issue: row.issue,
                parent,
            }
        })
        .collect();

    let order = parents_first(&mut planned);
    let mut new_position = vec![0; order.len()];
    for (new, old) in order.iter().enumerate() {
        new_position[*old] = new;
    }
    let mut rows: Vec<Option<PlannedIssue>> = planned.into_iter().map(Some).collect();
    let mut ordered: Vec<PlannedIssue> = Vec::with_capacity(rows.len());
    for old in order {
        // Every position is once in the order.
        let Some(mut row) = rows[old].take() else {
            continue;
        };
        if let Some(ParentRef::Row(parent)) = &mut row.parent {
            *parent = new_position[*parent];
            let failed = ordered
                .get(*parent)
                .is_some_and(|parent| parent.problem.is_some());
            if failed {
                row.problem = row.problem.or(Some(RowProblem::ParentFailed));
            }
        }
        ordered.push(row);
    }
    ordered
}

/// The positions of the rows with every parent before its children, keeping
/// the order of the file otherwise. Each row is walked once, however long
/// its chain of parents is. Rows in a cycle are marked.
fn parents_first(rows: &mut [PlannedIssue]) -> Vec<usize> {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        New,
        OnPath,
        Placed,
    }
    let mut states = vec![State::New; rows.len()];
    let mut order = Vec::with_capacity(rows.len());
    let mut path = Vec::new();
    for start in 0..rows.len() {
        let mut next = Some(start);
        while let Some(position) = next.filter(|position| states[*position] == State::New) {
            states[position] = State::OnPath;
            path.push(position);
            next = match rows[position].parent {
                Some(ParentRef::Row(parent)) => Some(parent),
                _ => None,
            };
        }
        // The walk came back to a row of its own path.
        if let Some(back) = next.filter(|position| states[*position] == State::OnPath) {
            let from = path.iter().position(|position| *position == back);
            for position in &path[from.unwrap_or(0)..] {
                let row = &mut rows[*position];
                row.problem = row.problem.or(Some(RowProblem::ParentCycle));
            }
        }
        while let Some(position) = path.pop() {
            states[position] = State::Placed;
            order.push(position);
        }
    }
    order
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::domain::read_import;

    /// The plan of a file of `Summary,Issue id,Parent` rows, as title and
    /// problem.
    fn plan(rows: &str) -> Vec<(String, Option<RowProblem>)> {
        let file = format!("Summary,Issue id,Parent\n{rows}");
        let read = read_import(file.as_bytes()).unwrap();
        plan_import(read.rows, &[])
            .into_iter()
            .map(|row| (row.issue.title, row.problem))
            .collect()
    }

    fn titles(plan: &[(String, Option<RowProblem>)]) -> String {
        let titles: Vec<_> = plan.iter().map(|(title, _)| title.as_str()).collect();
        titles.join(" ")
    }

    #[test]
    fn parents_go_first_and_the_rest_keeps_its_order() {
        let plan = plan("a,1,\nchild,2,3\nparent,3,4\nb,5,\ngrandparent,4,");
        assert_eq!(titles(&plan), "a grandparent parent child b");
        assert!(plan.iter().all(|(_, problem)| problem.is_none()));
    }

    #[test]
    fn a_cycle_and_what_hangs_from_it() {
        let plan = plan("under,1,2\none,2,3\ntwo,3,2\nitself,4,4");
        let problem = |wanted: &str| plan.iter().find(|(title, _)| title == wanted).unwrap().1;
        assert_eq!(problem("one"), Some(RowProblem::ParentCycle));
        assert_eq!(problem("two"), Some(RowProblem::ParentCycle));
        assert_eq!(problem("itself"), Some(RowProblem::ParentCycle));
        assert_eq!(problem("under"), Some(RowProblem::ParentFailed));
    }

    #[test]
    fn five_hundred_in_one_chain() {
        let rows: String = (1..=500)
            .map(|id| format!("t{id},{id},{}\n", id + 1))
            .collect();
        let plan = plan(&rows);
        assert_eq!(plan.first().unwrap().0, "t500");
        assert_eq!(plan.first().unwrap().1, Some(RowProblem::ParentNotFound));
        assert_eq!(plan.last().unwrap().1, Some(RowProblem::ParentFailed));
    }
}
