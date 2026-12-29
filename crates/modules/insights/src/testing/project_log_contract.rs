//! Shared contract of [`ProjectLog`] (E10-2, E10-1). The in-memory adapter and
//! each SQL adapter run these same cases.

use std::fmt::Debug;
use std::future::Future;

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::ProjectLog;
use crate::domain::{
    AccountId, Activity, BoardMode, Change, Happening, IssueId, IssueRef, IssueType, ProjectChange,
    ProjectId, Role, SprintId, SprintPlan, Status, StatusGroup, StatusId,
};

/// Writes down what happened, as the modules do in their own way: the port
/// itself only reads.
pub trait Recorder {
    fn record(&self, project: ProjectId, entry: &Activity) -> impl Future<Output = ()>;

    fn record_change(&self, project: ProjectId, change: &ProjectChange)
    -> impl Future<Output = ()>;
}

fn must<T, E: Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("contract setup or log operation failed: {error:?}"),
    }
}

fn at(minute: u8) -> Timestamp {
    must(Timestamp::parse_rfc3339(&format!(
        "2026-12-29T10:{minute:02}:00Z"
    )))
}

fn new_id() -> Id {
    Id::new_v7(at(0))
}

fn project() -> ProjectId {
    ProjectId::new(new_id())
}

fn issue(number: u32) -> IssueRef {
    IssueRef {
        id: IssueId::new(new_id()),
        number,
    }
}

fn entry(minute: u8, what: Happening) -> Activity {
    Activity {
        id: new_id(),
        actor: AccountId::new(new_id()),
        at: at(minute),
        what,
    }
}

fn created(issue: IssueRef) -> Happening {
    Happening::IssueCreated {
        issue,
        issue_type: IssueType::Task,
        title: "Preparar el servidor".to_owned(),
    }
}

/// Everything that is news, once.
fn everything() -> Vec<Happening> {
    let issue = issue(7);
    let account = AccountId::new(new_id());
    let name = || "Sprint «1», ñ \"x\"".to_owned();
    vec![
        Happening::ProjectCreated,
        Happening::ProjectEdited,
        Happening::ProjectRulesChanged,
        Happening::MemberAdded {
            account,
            role: Role::Member,
        },
        Happening::MemberRoleChanged {
            account,
            role: Role::ReadOnly,
        },
        Happening::MemberRemoved { account },
        Happening::StatusAdded { name: name() },
        Happening::StatusRenamed {
            from: name(),
            to: "Otro".to_owned(),
        },
        Happening::StatusRegrouped {
            name: name(),
            group: StatusGroup::InProgress,
        },
        Happening::StatusRemoved { name: name() },
        Happening::BoardModeChanged {
            mode: BoardMode::Kanban,
        },
        Happening::BoardModeChanged {
            mode: BoardMode::Sprint,
        },
        created(issue),
        Happening::IssueChanged {
            issue,
            field: "points".to_owned(),
            old: None,
            new: Some("5".to_owned()),
        },
        Happening::IssueMoved {
            issue,
            from: "Por hacer".to_owned(),
            to: "En curso".to_owned(),
        },
        Happening::IssueCommented { issue },
        Happening::FileAttached {
            issue,
            file_name: "plano.png".to_owned(),
        },
        Happening::FileRemoved {
            issue,
            file_name: "plano.png".to_owned(),
        },
        Happening::SprintCreated { name: name() },
        Happening::SprintEdited { name: name() },
        Happening::SprintStarted { name: name() },
        Happening::SprintClosed { name: name() },
        Happening::VersionCreated { name: name() },
        Happening::VersionEdited { name: name() },
        Happening::VersionReleased { name: name() },
    ]
}

/// Every kind of entry comes back as it was, the newest first.
pub async fn everything_comes_back_newest_first<L: ProjectLog + Recorder>(log: &L) {
    let project = project();
    let mut expected: Vec<Activity> = everything()
        .into_iter()
        .zip(0..)
        .map(|(what, minute)| entry(minute, what))
        .collect();
    for entry in &expected {
        log.record(project, entry).await;
    }
    expected.reverse();
    assert_eq!(must(log.activity(project, None, 100).await), expected);
}

/// Two of the same instant go by their identifier.
pub async fn entries_of_one_instant_go_by_identifier<L: ProjectLog + Recorder>(log: &L) {
    let project = project();
    let mut entries: Vec<Activity> = (0..5).map(|_| entry(1, Happening::ProjectEdited)).collect();
    for entry in entries.iter().rev() {
        log.record(project, entry).await;
    }
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.id));
    assert_eq!(must(log.activity(project, None, 10).await), entries);
    let first = must(log.activity(project, None, 2).await);
    assert_eq!(first, entries[..2]);
    let rest = must(log.activity(project, Some(first[1].id), 10).await);
    assert_eq!(rest, entries[2..]);
}

/// A page starts after its cursor, and a cursor that is not of the project
/// gives nothing.
pub async fn a_page_starts_after_its_cursor<L: ProjectLog + Recorder>(log: &L) {
    let (project, other) = (project(), project());
    let entries: Vec<Activity> = (0..4)
        .map(|minute| entry(minute, Happening::ProjectEdited))
        .collect();
    for entry in &entries {
        log.record(project, entry).await;
    }
    let elsewhere = entry(9, Happening::ProjectEdited);
    log.record(other, &elsewhere).await;

    let page = must(log.activity(project, Some(entries[2].id), 1).await);
    assert_eq!(page, [entries[1].clone()]);
    let last = must(log.activity(project, Some(entries[0].id), 10).await);
    assert_eq!(last, []);
    for unknown in [new_id(), elsewhere.id] {
        let page = must(log.activity(project, Some(unknown), 10).await);
        assert_eq!(page, [], "a cursor that is not of the project");
    }
}

/// What happened in a project stays in it.
pub async fn each_project_has_its_own<L: ProjectLog + Recorder>(log: &L) {
    let (one, other) = (project(), project());
    let mine = entry(1, created(issue(1)));
    let theirs = entry(2, created(issue(1)));
    log.record(one, &mine).await;
    log.record(other, &theirs).await;
    assert_eq!(must(log.activity(one, None, 10).await), [mine]);
    assert_eq!(must(log.activity(other, None, 10).await), [theirs]);
    assert_eq!(must(log.activity(project(), None, 10).await), []);
}

/// Of a deleted issue only its deletion is there, and a cursor of one of
/// its other entries still works.
pub async fn a_deleted_issue_leaves_only_its_deletion<L: ProjectLog + Recorder>(log: &L) {
    let project = project();
    let (gone, stays) = (issue(1), issue(2));
    let first = entry(0, Happening::ProjectCreated);
    let entries = [
        first.clone(),
        entry(1, created(gone)),
        entry(2, created(stays)),
        entry(3, Happening::IssueCommented { issue: gone }),
    ];
    for entry in &entries {
        log.record(project, entry).await;
    }
    let deletion = entry(
        4,
        Happening::IssueDeleted {
            issue: gone,
            title: "Preparar el servidor".to_owned(),
        },
    );
    log.record(project, &deletion).await;

    assert_eq!(
        must(log.activity(project, None, 10).await),
        [deletion, entries[2].clone(), first.clone()]
    );
    assert_eq!(
        must(log.activity(project, Some(entries[3].id), 10).await),
        [entries[2].clone(), first.clone()]
    );
    // The page is full of what is seen, not of what is left out.
    assert_eq!(
        must(log.activity(project, Some(entries[2].id), 1).await),
        [first]
    );
}

/// Everything the reports count, once or twice where it may say nothing.
fn every_change() -> Vec<Change> {
    let (issue, status) = (IssueId::new(new_id()), StatusId::new(new_id()));
    let (other, sprint) = (StatusId::new(new_id()), SprintId::new(new_id()));
    let of = |id, name: &str, group| Status {
        id,
        name: name.to_owned(),
        group,
    };
    let plan = |name: &str, end: &str| SprintPlan {
        name: name.to_owned(),
        end: end.to_owned(),
    };
    vec![
        Change::WorkflowCreated(vec![
            of(status, "Por hacer", StatusGroup::ToDo),
            of(other, "Hecho, «ñ»", StatusGroup::Done),
        ]),
        Change::StatusAdded(of(
            StatusId::new(new_id()),
            "En curso",
            StatusGroup::InProgress,
        )),
        Change::StatusRenamed {
            status,
            name: "Pendiente".to_owned(),
        },
        Change::StatusRegrouped {
            status,
            group: StatusGroup::InProgress,
        },
        Change::StatusesReordered(vec![other, status]),
        Change::IssueCreated {
            issue,
            issue_type: IssueType::Bug,
            status,
        },
        Change::IssueMoved { issue, to: other },
        Change::IssueEstimated {
            issue,
            points: Some(8),
        },
        Change::IssueEstimated {
            issue,
            points: None,
        },
        Change::IssuePlanned {
            issue,
            sprint: Some(sprint),
        },
        Change::IssuePlanned {
            issue,
            sprint: None,
        },
        Change::IssueAssigned {
            issue,
            assignee: Some(AccountId::new(new_id())),
        },
        Change::IssueAssigned {
            issue,
            assignee: None,
        },
        Change::SprintStarted {
            sprint,
            plan: plan("Sprint 1", "2027-01-08"),
        },
        Change::SprintEdited {
            sprint,
            plan: plan("Entrega", "2027-01-15"),
        },
        Change::SprintClosed(sprint),
        Change::IssueDeleted(issue),
        Change::StatusRemoved(status),
    ]
}

/// Every change reads back as it was, the oldest first, whatever the order
/// they were written in, also those of an issue deleted since.
pub async fn every_change_reads_back_in_order<L: ProjectLog + Recorder>(log: &L) {
    let project = project();
    let changes: Vec<ProjectChange> = (0_u8..)
        .zip(every_change())
        .map(|(minute, what)| ProjectChange {
            at: at(minute),
            what,
        })
        .collect();
    for change in changes.iter().rev() {
        log.record_change(project, change).await;
    }
    assert_eq!(must(log.changes(project).await), changes);
}

/// The changes of a project stay in it.
pub async fn each_project_counts_its_own_changes<L: ProjectLog + Recorder>(log: &L) {
    let (one, other) = (project(), project());
    let change = |minute| ProjectChange {
        at: at(minute),
        what: Change::IssueDeleted(IssueId::new(new_id())),
    };
    let (mine, theirs) = (change(1), change(2));
    log.record_change(one, &mine).await;
    log.record_change(other, &theirs).await;
    assert_eq!(must(log.changes(one).await), [mine]);
    assert_eq!(must(log.changes(other).await), [theirs]);
    assert_eq!(must(log.changes(project()).await), []);
}
