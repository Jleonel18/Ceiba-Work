//! Steps of the reports of a project (E10-1).

use axum::http::Method;
use ceiba_insights::domain::{
    AccountId, Change, IssueId, IssueType, ProjectChange, ProjectId, SprintId, SprintPlan, Status,
    StatusGroup, StatusId,
};
use ceiba_kernel::{Id, Timestamp};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::Value;

use crate::HttpWorld;
use crate::steps::{Call, account_id_text, last_json, project_path, send, send_without_body};

fn reports_path(world: &HttpWorld, key: &str) -> String {
    format!("{}/reports", project_path(world, key))
}

fn new_id() -> Id {
    Id::new_v7(Timestamp::UNIX_EPOCH)
}

#[given(
    expr = "que en el proyecto {string} se cerró el {string} con una tarea de {int} puntos hecha y empezó el {string} con otra sin puntos"
)]
async fn two_sprints(
    world: &mut HttpWorld,
    key: String,
    closed: String,
    points: u32,
    open: String,
) {
    let project = project_path(world, &key);
    let project = ProjectId::new(project.rsplit('/').next().unwrap().parse().unwrap());
    let sara = AccountId::new(account_id_text(world, "sara").await.parse().unwrap());
    let (to_do, done) = (StatusId::new(new_id()), StatusId::new(new_id()));
    let (first, second) = (SprintId::new(new_id()), SprintId::new(new_id()));
    let (story, bug) = (IssueId::new(new_id()), IssueId::new(new_id()));
    let status = |id, name: &str, group| Status {
        id,
        name: name.to_owned(),
        group,
    };
    let started = |sprint, name: &String, end: &str| Change::SprintStarted {
        sprint,
        plan: SprintPlan {
            name: name.clone(),
            end: end.to_owned(),
        },
    };
    let created = |issue, issue_type| Change::IssueCreated {
        issue,
        issue_type,
        status: to_do,
    };
    let planned = |issue, sprint| Change::IssuePlanned {
        issue,
        sprint: Some(sprint),
    };
    let estimated = Change::IssueEstimated {
        issue: story,
        points: Some(points),
    };
    let assigned = Change::IssueAssigned {
        issue: bug,
        assignee: Some(sara),
    };
    for (hour, what) in [
        (
            "09",
            Change::WorkflowCreated(vec![
                status(to_do, "Por hacer", StatusGroup::ToDo),
                status(done, "Hecho", StatusGroup::Done),
            ]),
        ),
        ("09", created(story, IssueType::Story)),
        ("09", estimated),
        ("09", planned(story, first)),
        ("10", started(first, &closed, "2027-01-08")),
        (
            "11",
            Change::IssueMoved {
                issue: story,
                to: done,
            },
        ),
        ("12", Change::SprintClosed(first)),
        ("12", created(bug, IssueType::Bug)),
        ("12", assigned),
        ("12", planned(bug, second)),
        ("13", started(second, &open, "2027-01-22")),
    ] {
        let at = Timestamp::parse_rfc3339(&format!("2026-12-29T{hour}:00:00Z")).unwrap();
        world
            .ports
            .project_log
            .put_change(project, ProjectChange { at, what });
    }
}

async fn ask(world: &mut HttpWorld, username: &str, key: &str, query: &str) {
    let path = format!("{}{query}", reports_path(world, key));
    world.last = Some(send_without_body(world, username, Method::GET, path).await);
}

#[when(expr = "{string} consulta los informes del proyecto {string}")]
async fn reads(world: &mut HttpWorld, username: String, key: String) {
    ask(world, &username, &key, "").await;
}

#[when(expr = "{string} consulta los informes del proyecto {string} del {string}")]
async fn reads_of_sprint(world: &mut HttpWorld, username: String, key: String, sprint: String) {
    ask(world, &username, &key, "").await;
    let sprints = last_json(world)["sprints"].as_array().unwrap();
    let id = sprints
        .iter()
        .find(|one| one["name"] == *sprint)
        .and_then(|one| one["sprint_id"].as_str())
        .unwrap();
    let query = format!("?sprint={id}");
    ask(world, &username, &key, &query).await;
}

#[when(expr = "{string} consulta los informes del proyecto {string} con la consulta {string}")]
async fn reads_raw(world: &mut HttpWorld, username: String, key: String, query: String) {
    ask(world, &username, &key, &format!("?{query}")).await;
}

#[when(expr = "alguien sin sesión consulta los informes del proyecto {string}")]
async fn anonymous_reads(world: &mut HttpWorld, key: String) {
    let path = reports_path(world, &key);
    world.last = Some(send(&world.app, Call::new(Method::GET, path)).await);
}

#[then("los informes traen:")]
async fn bring(world: &mut HttpWorld, step: &Step) {
    let reports = last_json(world);
    for row in &step.table.as_ref().unwrap().rows[1..] {
        // An empty cell: nothing there.
        let expected: Option<Value> =
            (!row[1].is_empty()).then(|| serde_json::from_str(&row[1]).unwrap());
        assert_eq!(
            reports.pointer(&row[0]),
            expected.as_ref(),
            "{} in {reports}",
            row[0]
        );
    }
}

#[then(expr = "la persona con más tareas sin terminar es {string}")]
async fn busiest(world: &mut HttpWorld, username: String) {
    let account = account_id_text(world, &username).await;
    let busiest = &last_json(world)["distribution"]["by_assignee"][0];
    assert_eq!(busiest["account_id"], *account);
}
