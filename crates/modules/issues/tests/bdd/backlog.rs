//! Steps of ordering the backlog (E6-4, D57).

use ceiba_issues::application::{RankIssue, RankIssueCommand};
use ceiba_issues::domain::{
    AccountId, Issue, IssueId, IssueNumber, IssueTitle, IssueType, Labels, Placement, Rank,
    SprintId,
};
use ceiba_kernel::Clock;
use cucumber::{given, then, when};

use crate::sprints::sprint;
use crate::steps::{
    account, find_issue, issue_id, organization_of, project_of_key, quoted, status_named,
};
use crate::{IssuesWorld, LastOperation, Rejection, project_id};

async fn rank_and_keep(world: &mut IssuesWorld, username: &str, key: &str, placement: Placement) {
    rank_seen_in(world, username, key, placement, None).await;
}

/// As [`rank_and_keep`], saying in which sprint the neighbour is seen.
async fn rank_seen_in(
    world: &mut IssuesWorld,
    username: &str,
    key: &str,
    placement: Placement,
    neighbour_sprint: Option<Option<SprintId>>,
) {
    let actor = account(world, username);
    world.rank_before_move = find_issue(world, key).map(|issue| issue.rank().clone());
    let project = project_of_key(key).to_owned();
    let command = RankIssueCommand {
        issue: issue_id(world, key),
        placement,
        neighbour_sprint,
    };
    let result = RankIssue::new(
        &world.issues,
        &world.access,
        &world.workflows,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        organization_of(world, actor),
        project_id(world, &project),
        command,
    )
    .await
    .map_err(Rejection::from);
    world.moved = Some(result);
    world.last = Some(LastOperation::Moved);
}

#[when(expr = "{string} ordena en el backlog la tarea {string} después de {string}")]
async fn ranks_after(world: &mut IssuesWorld, username: String, key: String, neighbour: String) {
    let placement = Placement::After(issue_id(world, &neighbour));
    rank_and_keep(world, &username, &key, placement).await;
}

#[when(expr = "{string} ordena en el backlog la tarea {string} antes de {string}")]
async fn ranks_before(world: &mut IssuesWorld, username: String, key: String, neighbour: String) {
    let placement = Placement::Before(issue_id(world, &neighbour));
    rank_and_keep(world, &username, &key, placement).await;
}

/// The keys of the stories, tasks and bugs of `project` in `sprint` (none
/// is the backlog) that are seen, in the order of the project (D57).
fn planned_in(world: &IssuesWorld, project: &str, sprint: Option<SprintId>) -> Vec<String> {
    let mut issues: Vec<Issue> = world
        .issues
        .issues_of(project_id(world, project))
        .into_iter()
        .filter(|issue| {
            !world.issues.is_deleted(issue.id())
                && issue.sprint_id() == sprint
                && !matches!(issue.issue_type(), IssueType::Epic | IssueType::Subtask)
        })
        .collect();
    issues.sort_by(|left, right| left.rank().cmp(right.rank()));
    issues
        .iter()
        .map(|issue| format!("{project}-{}", issue.number().get()))
        .collect()
}

#[then(regex = r#"^el backlog del proyecto "([^"]+)" tiene las tareas (.+)$"#)]
async fn backlog_has(world: &mut IssuesWorld, project: String, list: String) {
    assert_eq!(planned_in(world, &project, None), quoted(&list));
}

#[then(regex = r#"^el sprint "([^"]+)" tiene las tareas (.+)$"#)]
async fn sprint_has(world: &mut IssuesWorld, name: String, list: String) {
    let sprint = sprint(world, &name);
    let expected = quoted(&list);
    let project = project_of_key(expected.first().expect("at least one issue")).to_owned();
    assert_eq!(planned_in(world, &project, Some(sprint)), expected);
}

/// Two issues of the backlog with no rank left between them (D54): no
/// sequence of orders reaches that quickly, so they are stored directly.
#[given(
    regex = r#"^que en el backlog del proyecto "([^"]+)" las tareas "([^"]+)" y "([^"]+)" no dejan hueco entre ellas$"#
)]
async fn backlog_without_a_gap(world: &mut IssuesWorld, key: String, lower: String, upper: String) {
    let project = project_id(world, &key);
    let status = status_named(world, &key, "Por hacer");
    let now = world.clock.now();
    let lower_rank = Rank::parse(&"a".repeat(Rank::MAX_LEN)).unwrap();
    let upper_rank = Rank::parse(&format!("{}b", "a".repeat(Rank::MAX_LEN - 1))).unwrap();
    for (issue_key, rank) in [(lower, lower_rank), (upper, upper_rank)] {
        let number: u32 = issue_key.rsplit_once('-').unwrap().1.parse().unwrap();
        let issue = Issue::restore(
            IssueId::new(world.ids.fresh()),
            project,
            world.organization,
            IssueNumber::new(number).unwrap(),
            IssueType::Task,
            IssueTitle::new("Tarea sin hueco").unwrap(),
            None,
            status,
            None,
            None,
            None,
            None,
            Labels::default(),
            None,
            None,
            None,
            AccountId::new(world.ids.fresh()),
            now,
            now,
            1,
            rank,
        );
        world.issues.seed_issue(issue).unwrap();
    }
}

// The one list of the continuous board (E5-3, D100)

/// Where a scenario says the neighbour is seen: `el sprint "…"` or `ningún
/// sprint`.
fn seen_in(world: &IssuesWorld, words: &str) -> Option<SprintId> {
    match words {
        "ningún sprint" => None,
        named => Some(sprint(world, quoted(named).first().expect("a sprint"))),
    }
}

#[when(
    regex = r#"^"([^"]+)" ordena en la lista única la tarea "([^"]+)" (después de|antes de) "([^"]+)", que ve en (ningún sprint|el sprint "[^"]+")$"#
)]
async fn ranks_in_one_list(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    side: String,
    neighbour: String,
    place: String,
) {
    let neighbour = issue_id(world, &neighbour);
    let placement = match side.as_str() {
        "después de" => Placement::After(neighbour),
        _ => Placement::Before(neighbour),
    };
    let seen = seen_in(world, &place);
    rank_seen_in(world, &username, &key, placement, Some(seen)).await;
}

/// Every story, task and bug of the project that is seen, whatever its
/// sprint, in the order of the project.
#[then(regex = r#"^la lista única del proyecto "([^"]+)" tiene las tareas (.+)$"#)]
async fn one_list_has(world: &mut IssuesWorld, project: String, list: String) {
    let mut issues: Vec<Issue> = world
        .issues
        .issues_of(project_id(world, &project))
        .into_iter()
        .filter(|issue| {
            !world.issues.is_deleted(issue.id())
                && !matches!(issue.issue_type(), IssueType::Epic | IssueType::Subtask)
        })
        .collect();
    issues.sort_by(|left, right| left.rank().cmp(right.rank()));
    let keys: Vec<String> = issues
        .iter()
        .map(|issue| format!("{project}-{}", issue.number().get()))
        .collect();
    assert_eq!(keys, quoted(&list));
}
