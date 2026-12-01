//! Steps of ordering the backlog (E6-4, D57).

use ceiba_issues::application::{RankIssue, RankIssueCommand};
use ceiba_issues::domain::{Issue, IssueType, Placement, SprintId};
use cucumber::{then, when};

use crate::sprints::sprint;
use crate::steps::{account, find_issue, issue_id, organization_of, project_of_key, quoted};
use crate::{IssuesWorld, LastOperation, Rejection, project_id};

async fn rank_and_keep(world: &mut IssuesWorld, username: &str, key: &str, placement: Placement) {
    let actor = account(world, username);
    world.rank_before_move = find_issue(world, key).map(|issue| issue.rank().clone());
    let project = project_of_key(key).to_owned();
    let command = RankIssueCommand {
        issue: issue_id(world, key),
        placement,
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
