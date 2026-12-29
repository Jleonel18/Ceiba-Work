//! How a project is going (E10-1, D97): the burndown of a sprint, the
//! velocity of the last ones and where every issue is. All of it comes from
//! going again over what happened, so a closed sprint is told as it was
//! when it was closed.

use std::cmp::Reverse;
use std::collections::HashMap;

use ceiba_kernel::Timestamp;

use super::activity::{IssueType, StatusGroup};
use super::change::{Change, ProjectChange, SprintPlan, Status};
use super::references::{AccountId, IssueId, SprintId, StatusId};

/// The closed sprints the velocity looks at.
pub const VELOCITY_SPRINTS: usize = 10;

/// How much work: how many issues, and the points of those that have them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Work {
    pub issues: u32,
    pub points: u32,
}

/// A sprint that has started, to choose whose burndown to see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedSprint {
    pub id: SprintId,
    pub name: String,
}

/// What was left of a sprint from a moment on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BurndownStep {
    pub at: Timestamp,
    pub left: Work,
}

/// What was left of a sprint at each moment, from its start until it was
/// closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Burndown {
    pub sprint: SprintId,
    pub name: String,
    /// Its last day, as `2027-01-08`.
    pub end: String,
    pub closed_at: Option<Timestamp>,
    /// One for each time it changed; the first one is its start.
    pub steps: Vec<BurndownStep>,
}

/// What a closed sprint took on and what it finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintVelocity {
    pub sprint: SprintId,
    pub name: String,
    /// Everything in it when it started.
    pub committed: Work,
    /// What was done in it when it was closed, also what was added later.
    pub completed: Work,
}

/// The issues in a status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusShare {
    pub status: StatusId,
    pub name: String,
    pub group: StatusGroup,
    pub issues: u32,
}

/// The issues still open, and those done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub open: u32,
    pub done: u32,
}

/// Where every issue of the project is now, whatever its type.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Distribution {
    /// Every status, in the order of the workflow.
    pub by_status: Vec<StatusShare>,
    /// Whoever has the most open first; the ones of nobody at the end.
    pub by_assignee: Vec<(Option<AccountId>, Progress)>,
    /// The types there are issues of.
    pub by_type: Vec<(IssueType, Progress)>,
}

/// The reports of a project.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reports {
    /// The sprints that have started, the last one first.
    pub sprints: Vec<StartedSprint>,
    /// None while no sprint has started.
    pub burndown: Option<Burndown>,
    /// The last closed sprints, the oldest first.
    pub velocity: Vec<SprintVelocity>,
    pub distribution: Distribution,
}

/// The sprint asked for has not started, or is not of the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SprintNotStarted;

impl Reports {
    /// Goes over the changes of a project, in the order they happened. The
    /// burndown is of the sprint asked for or, without one, of the open one
    /// that started last and, failing that, of the last one closed.
    pub fn from_changes(
        changes: impl IntoIterator<Item = ProjectChange>,
        sprint: Option<SprintId>,
    ) -> Result<Self, SprintNotStarted> {
        // What is unfinished leaves a sprint right after it is closed (D56):
        // if it was within the same instant, the closing still goes first.
        let mut changes: Vec<_> = changes.into_iter().collect();
        changes.sort_by_key(|change| {
            let closing = matches!(change.what, Change::SprintClosed(_));
            (change.at, !closing)
        });
        let mut project = Replay::default();
        for change in changes {
            project.apply(change);
        }
        project.reports(sprint)
    }
}

impl Work {
    fn of(points: Option<u32>) -> Self {
        Self {
            issues: 1,
            points: points.unwrap_or(0),
        }
    }

    fn plus(self, other: Self) -> Self {
        Self {
            issues: self.issues.saturating_add(other.issues),
            points: self.points.saturating_add(other.points),
        }
    }

    fn minus(self, other: Self) -> Self {
        Self {
            issues: self.issues.saturating_sub(other.issues),
            points: self.points.saturating_sub(other.points),
        }
    }
}

/// An issue at a moment. What it is and where are known from its creation,
/// which may come after another change of the same instant.
#[derive(Debug, Default)]
struct IssueState {
    issue_type: Option<IssueType>,
    status: Option<StatusId>,
    points: Option<u32>,
    sprint: Option<SprintId>,
    assignee: Option<AccountId>,
}

/// The work planned in a sprint at a moment.
#[derive(Debug, Clone, Copy, Default)]
struct Planned {
    left: Work,
    done: Work,
}

/// A sprint that has started.
#[derive(Debug)]
struct Run {
    sprint: SprintId,
    plan: SprintPlan,
    committed: Work,
    steps: Vec<BurndownStep>,
    /// When it was closed, and what was done then.
    closed: Option<(Timestamp, Work)>,
}

/// The project as it was after each change.
#[derive(Debug, Default)]
struct Replay {
    /// In the order of the workflow.
    statuses: Vec<Status>,
    issues: HashMap<IssueId, IssueState>,
    planned: HashMap<SprintId, Planned>,
    /// In the order they started.
    runs: Vec<Run>,
}

impl Replay {
    fn apply(&mut self, change: ProjectChange) {
        let at = change.at;
        match change.what {
            Change::WorkflowCreated(statuses) => self.statuses = statuses,
            Change::StatusAdded(status) => self.statuses.push(status),
            Change::StatusRenamed { status, name } => {
                if let Some(status) = self.status_mut(status) {
                    status.name = name;
                }
            }
            Change::StatusRegrouped { status, group } => {
                if let Some(status) = self.status_mut(status) {
                    status.group = group;
                }
                self.count_again();
            }
            Change::StatusesReordered(order) => self.statuses.sort_by_key(|status| {
                order
                    .iter()
                    .position(|id| *id == status.id)
                    .unwrap_or(order.len())
            }),
            Change::StatusRemoved(status) => self.statuses.retain(|one| one.id != status),
            Change::IssueCreated {
                issue,
                issue_type,
                status,
            } => self.edit(issue, |state| {
                state.issue_type = Some(issue_type);
                state.status.get_or_insert(status);
            }),
            Change::IssueMoved { issue, to } => {
                self.edit(issue, |state| state.status = Some(to));
            }
            Change::IssueEstimated { issue, points } => {
                self.edit(issue, |state| state.points = points);
            }
            Change::IssuePlanned { issue, sprint } => {
                self.edit(issue, |state| state.sprint = sprint);
            }
            Change::IssueAssigned { issue, assignee } => {
                self.edit(issue, |state| state.assignee = assignee);
            }
            Change::IssueDeleted(issue) => {
                self.edit(issue, |state| *state = IssueState::default());
                self.issues.remove(&issue);
            }
            Change::SprintStarted { sprint, plan } => {
                let planned = self.planned_in(sprint);
                self.runs.push(Run {
                    sprint,
                    plan,
                    committed: planned.left.plus(planned.done),
                    steps: vec![BurndownStep {
                        at,
                        left: planned.left,
                    }],
                    closed: None,
                });
            }
            Change::SprintEdited { sprint, plan } => {
                if let Some(run) = self.runs.iter_mut().find(|run| run.sprint == sprint) {
                    run.plan = plan;
                }
            }
            Change::SprintClosed(sprint) => {
                let done = self.planned_in(sprint).done;
                if let Some(run) = self.runs.iter_mut().find(|run| run.sprint == sprint) {
                    run.closed.get_or_insert((at, done));
                }
            }
        }
        self.write_steps(at);
    }

    fn status_mut(&mut self, id: StatusId) -> Option<&mut Status> {
        self.statuses.iter_mut().find(|status| status.id == id)
    }

    fn is_done(&self, status: Option<StatusId>) -> bool {
        self.statuses
            .iter()
            .any(|one| Some(one.id) == status && one.group == StatusGroup::Done)
    }

    fn planned_in(&self, sprint: SprintId) -> Planned {
        self.planned.get(&sprint).copied().unwrap_or_default()
    }

    /// What an issue adds to its sprint: only stories, tasks and bugs are
    /// planned in one (D55).
    fn work_of(&self, issue: &IssueState) -> Option<(SprintId, bool, Work)> {
        match issue.issue_type? {
            IssueType::Story | IssueType::Task | IssueType::Bug => {}
            IssueType::Epic | IssueType::Subtask => return None,
        }
        Some((
            issue.sprint?,
            self.is_done(issue.status),
            Work::of(issue.points),
        ))
    }

    /// What is done of a sprint, or what is left.
    fn side(&mut self, sprint: SprintId, done: bool) -> &mut Work {
        let planned = self.planned.entry(sprint).or_default();
        if done {
            &mut planned.done
        } else {
            &mut planned.left
        }
    }

    /// Changes an issue, and what its sprints have in them.
    fn edit(&mut self, id: IssueId, change: impl FnOnce(&mut IssueState)) {
        let mut issue = self.issues.remove(&id).unwrap_or_default();
        if let Some((sprint, done, work)) = self.work_of(&issue) {
            let side = self.side(sprint, done);
            *side = side.minus(work);
        }
        change(&mut issue);
        self.count(&issue);
        self.issues.insert(id, issue);
    }

    fn count(&mut self, issue: &IssueState) {
        if let Some((sprint, done, work)) = self.work_of(issue) {
            let side = self.side(sprint, done);
            *side = side.plus(work);
        }
    }

    /// Counts every sprint again: a status changed what it means.
    fn count_again(&mut self) {
        self.planned.clear();
        let issues = std::mem::take(&mut self.issues);
        for issue in issues.values() {
            self.count(issue);
        }
        self.issues = issues;
    }

    /// Writes what is left of each open sprint, if it changed.
    fn write_steps(&mut self, at: Timestamp) {
        for run in self.runs.iter_mut().filter(|run| run.closed.is_none()) {
            let planned = self.planned.get(&run.sprint).copied();
            let left = planned.unwrap_or_default().left;
            match run.steps.last_mut() {
                Some(last) if last.left == left => {}
                // What happens at one instant is one step.
                Some(last) if last.at == at => last.left = left,
                _ => run.steps.push(BurndownStep { at, left }),
            }
        }
    }

    fn reports(self, sprint: Option<SprintId>) -> Result<Reports, SprintNotStarted> {
        let run = match sprint {
            Some(sprint) => Some(
                self.runs
                    .iter()
                    .find(|run| run.sprint == sprint)
                    .ok_or(SprintNotStarted)?,
            ),
            // An open one goes before any closed; the last of each.
            None => self.runs.iter().max_by_key(|run| {
                let closed = run.closed.map(|(at, _)| at);
                (closed.is_none(), closed)
            }),
        };
        let burndown = run.map(|run| Burndown {
            sprint: run.sprint,
            name: run.plan.name.clone(),
            end: run.plan.end.clone(),
            closed_at: run.closed.map(|(at, _)| at),
            steps: run.steps.clone(),
        });
        let sprints = self
            .runs
            .iter()
            .rev()
            .map(|run| StartedSprint {
                id: run.sprint,
                name: run.plan.name.clone(),
            })
            .collect();
        Ok(Reports {
            sprints,
            burndown,
            velocity: self.velocity(),
            distribution: self.distribution(),
        })
    }

    fn velocity(&self) -> Vec<SprintVelocity> {
        let mut closed: Vec<_> = self
            .runs
            .iter()
            .filter_map(|run| run.closed.map(|(at, done)| (at, run, done)))
            .collect();
        closed.sort_by_key(|(at, ..)| *at);
        let old = closed.len().saturating_sub(VELOCITY_SPRINTS);
        closed
            .into_iter()
            .skip(old)
            .map(|(_, run, completed)| SprintVelocity {
                sprint: run.sprint,
                name: run.plan.name.clone(),
                committed: run.committed,
                completed,
            })
            .collect()
    }

    fn distribution(&self) -> Distribution {
        let mut in_status: HashMap<StatusId, u32> = HashMap::new();
        let mut assignees: HashMap<Option<AccountId>, Progress> = HashMap::new();
        let mut types: HashMap<IssueType, Progress> = HashMap::new();
        for issue in self.issues.values() {
            let (Some(issue_type), Some(status)) = (issue.issue_type, issue.status) else {
                continue;
            };
            *in_status.entry(status).or_default() += 1;
            let done = self.is_done(issue.status);
            for progress in [
                assignees.entry(issue.assignee).or_default(),
                types.entry(issue_type).or_default(),
            ] {
                if done {
                    progress.done += 1;
                } else {
                    progress.open += 1;
                }
            }
        }
        let by_status = self
            .statuses
            .iter()
            .map(|status| StatusShare {
                status: status.id,
                name: status.name.clone(),
                group: status.group,
                issues: in_status.get(&status.id).copied().unwrap_or(0),
            })
            .collect();
        let mut by_assignee: Vec<_> = assignees.into_iter().collect();
        by_assignee.sort_by_key(|(who, progress)| {
            let most = Reverse((progress.open, progress.done));
            (who.is_none(), most, *who)
        });
        let by_type = [
            IssueType::Epic,
            IssueType::Story,
            IssueType::Task,
            IssueType::Bug,
            IssueType::Subtask,
        ]
        .into_iter()
        .filter_map(|one| types.get(&one).map(|progress| (one, *progress)))
        .collect();
        Distribution {
            by_status,
            by_assignee,
            by_type,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_kernel::Id;

    use super::*;

    fn new_id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }

    fn at(second: u64) -> Timestamp {
        Timestamp::UNIX_EPOCH.saturating_add(std::time::Duration::from_secs(second))
    }

    fn started(sprint: SprintId) -> Change {
        Change::SprintStarted {
            sprint,
            plan: SprintPlan {
                name: "Sprint 1".to_owned(),
                end: "2027-01-08".to_owned(),
            },
        }
    }

    #[test]
    fn what_leaves_a_sprint_as_it_closes_was_still_in_it() {
        let (issue, sprint) = (IssueId::new(new_id()), SprintId::new(new_id()));
        let plan = |to| Change::IssuePlanned { issue, sprint: to };
        let created = Change::IssueCreated {
            issue,
            issue_type: IssueType::Bug,
            status: StatusId::new(new_id()),
        };
        let changes = [
            (0, created),
            (0, plan(Some(sprint))),
            (1, started(sprint)),
            (2, plan(None)),
            (2, Change::SprintClosed(sprint)),
        ]
        .map(|(second, what)| ProjectChange {
            at: at(second),
            what,
        });
        let reports = Reports::from_changes(changes, None).unwrap();
        let steps = reports.burndown.unwrap().steps;
        assert_eq!(
            steps,
            [BurndownStep {
                at: at(1),
                left: Work::of(None)
            }]
        );
    }

    #[test]
    fn what_comes_with_the_creation_counts_whichever_goes_first() {
        let (issue, sprint) = (IssueId::new(new_id()), SprintId::new(new_id()));
        let (first, done) = (StatusId::new(new_id()), StatusId::new(new_id()));
        let status = |id, group| Status {
            id,
            name: "Un estado".to_owned(),
            group,
        };
        let changes = [
            Change::WorkflowCreated(vec![
                status(first, StatusGroup::ToDo),
                status(done, StatusGroup::Done),
            ]),
            Change::IssueMoved { issue, to: done },
            Change::IssuePlanned {
                issue,
                sprint: Some(sprint),
            },
            Change::IssueCreated {
                issue,
                issue_type: IssueType::Task,
                status: first,
            },
            started(sprint),
        ]
        .map(|what| ProjectChange { at: at(0), what });
        let closed = ProjectChange {
            at: at(1),
            what: Change::SprintClosed(sprint),
        };
        let changes = changes.into_iter().chain([closed]);
        let reports = Reports::from_changes(changes, None).unwrap();
        assert_eq!(reports.velocity[0].committed, Work::of(None));
        assert_eq!(reports.velocity[0].completed, Work::of(None));
        assert_eq!(
            reports.distribution.by_type[0].1,
            Progress { open: 0, done: 1 }
        );
    }
}
