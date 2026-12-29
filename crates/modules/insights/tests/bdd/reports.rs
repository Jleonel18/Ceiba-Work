//! Steps of the scenarios about the reports of a project (E10-1).

use ceiba_insights::application::{ViewReports, ViewReportsError};
use ceiba_insights::domain::{
    Burndown, Change, IssueId, IssueRef, IssueType, Progress, ProjectChange, ProjectId, Reports,
    SprintId, SprintPlan, Status, StatusGroup, StatusId,
};
use ceiba_kernel::Timestamp;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::support::{InsightsWorld, new_id};

/// `10:00`, of the only day of the scenarios.
fn at(hour: &str) -> Timestamp {
    Timestamp::parse_rfc3339(&format!("2026-12-29T{hour}:00Z")).unwrap()
}

fn group(word: &str) -> StatusGroup {
    match word {
        "to_do" => StatusGroup::ToDo,
        "in_progress" => StatusGroup::InProgress,
        "done" => StatusGroup::Done,
        other => panic!("unknown group {other:?}"),
    }
}

const TYPES: [(&str, IssueType); 5] = [
    ("epic", IssueType::Epic),
    ("story", IssueType::Story),
    ("task", IssueType::Task),
    ("bug", IssueType::Bug),
    ("subtask", IssueType::Subtask),
];

fn issue_type(word: &str) -> IssueType {
    TYPES.iter().find(|(name, _)| *name == word).unwrap().1
}

fn rows(step: &Step) -> &[Vec<String>] {
    &step.table.as_ref().expect("the step has a table").rows[1..]
}

fn number(cell: &str) -> u32 {
    cell.parse().unwrap()
}

impl InsightsWorld {
    fn change(&mut self, at: Timestamp, what: Change) {
        self.log
            .put_change(self.project, ProjectChange { at, what });
    }

    fn issue_id(&mut self, number: u32) -> IssueId {
        self.issues
            .entry(number)
            .or_insert_with(|| IssueRef {
                id: IssueId::new(new_id()),
                number,
            })
            .id
    }

    fn status(&mut self, name: &str) -> StatusId {
        *self
            .statuses
            .entry(name.to_owned())
            .or_insert_with(|| StatusId::new(new_id()))
    }

    fn sprint(&mut self, name: &str) -> SprintId {
        *self
            .sprints
            .entry(name.to_owned())
            .or_insert_with(|| SprintId::new(new_id()))
    }

    fn seen(&self) -> &Reports {
        self.reports
            .as_ref()
            .expect("the reports were looked at")
            .as_ref()
            .expect("the reports are seen")
    }

    fn burndown(&self) -> &Burndown {
        self.seen().burndown.as_ref().expect("there is a burndown")
    }
}

#[given("que el flujo del proyecto tiene los estados")]
fn workflow(world: &mut InsightsWorld, step: &Step) {
    let statuses = rows(step)
        .iter()
        .map(|row| Status {
            id: world.status(&row[0]),
            name: row[0].clone(),
            group: group(&row[1]),
        })
        .collect();
    world.change(at("08:00"), Change::WorkflowCreated(statuses));
}

#[given(expr = "que en {string} están estas tareas")]
fn issues(world: &mut InsightsWorld, name: String, step: &Step) {
    let status = world.status(&name);
    for row in rows(step) {
        let issue = world.issue_id(number(&row[0]));
        let created = Change::IssueCreated {
            issue,
            issue_type: issue_type(&row[1]),
            status,
        };
        world.change(at("09:00"), created);
        if row[2] != "-" {
            let points = Some(number(&row[2]));
            world.change(at("09:01"), Change::IssueEstimated { issue, points });
        }
        if row[3] != "-" {
            let sprint = Some(world.sprint(&row[3]));
            world.change(at("09:02"), Change::IssuePlanned { issue, sprint });
        }
        if row[4] != "-" {
            let assignee = Some(world.account(&row[4]));
            world.change(at("09:03"), Change::IssueAssigned { issue, assignee });
        }
    }
}

#[given(expr = "que a las {string} empezó el {string}, que acaba el {string}")]
fn sprint_starts(world: &mut InsightsWorld, hour: String, name: String, end: String) {
    let sprint = world.sprint(&name);
    let plan = SprintPlan { name, end };
    world.change(at(&hour), Change::SprintStarted { sprint, plan });
}

#[given(expr = "que a las {string} el {string} pasó a llamarse {string} y a acabar el {string}")]
fn sprint_edited(
    world: &mut InsightsWorld,
    hour: String,
    before: String,
    name: String,
    end: String,
) {
    let sprint = world.sprint(&before);
    let plan = SprintPlan { name, end };
    world.change(at(&hour), Change::SprintEdited { sprint, plan });
}

#[given(expr = "que a las {string} se cerró el {string}")]
fn sprint_closes(world: &mut InsightsWorld, hour: String, name: String) {
    let sprint = world.sprint(&name);
    world.change(at(&hour), Change::SprintClosed(sprint));
}

/// Editing one that has not started is the same event as one that has.
#[given(expr = "que existe el {string} sin empezar")]
fn sprint_planned(world: &mut InsightsWorld, name: String) {
    let sprint = world.sprint(&name);
    let end = "2027-01-22".to_owned();
    let plan = SprintPlan { name, end };
    world.change(at("09:30"), Change::SprintEdited { sprint, plan });
}

#[given(expr = "que se han cerrado {int} sprints, del {string} al {string}")]
fn many_sprints(world: &mut InsightsWorld, count: u32, _first: String, _last: String) {
    for index in 1..=count {
        let name = format!("Sprint {index}");
        let sprint = world.sprint(&name);
        let end = "2027-01-08".to_owned();
        let plan = SprintPlan { name, end };
        let hour = |minute: u32| at(&format!("{:02}:{minute:02}", 10 + index / 6));
        let started = Change::SprintStarted { sprint, plan };
        world.change(hour(index % 6 * 10), started);
        world.change(hour(index % 6 * 10 + 5), Change::SprintClosed(sprint));
    }
}

#[given(expr = "que en otro proyecto empezó el {string}")]
fn elsewhere(world: &mut InsightsWorld, name: String) {
    let what = Change::SprintStarted {
        sprint: world.sprint(&name),
        plan: SprintPlan {
            name,
            end: "2027-01-08".to_owned(),
        },
    };
    let at = at("10:00");
    world
        .log
        .put_change(ProjectId::new(new_id()), ProjectChange { at, what });
}

#[given(expr = "que a las {string} la tarea {int} pasó a {string}")]
fn moved(world: &mut InsightsWorld, hour: String, issue: u32, to: String) {
    let (issue, to) = (world.issue_id(issue), world.status(&to));
    world.change(at(&hour), Change::IssueMoved { issue, to });
}

#[given(expr = "que a las {string} la tarea {int} pasó a valer {int} puntos")]
fn estimated(world: &mut InsightsWorld, hour: String, issue: u32, points: u32) {
    let issue = world.issue_id(issue);
    let points = Some(points);
    world.change(at(&hour), Change::IssueEstimated { issue, points });
}

#[given(expr = "que a las {string} la tarea {int} entró en el {string}")]
fn planned(world: &mut InsightsWorld, hour: String, issue: u32, sprint: String) {
    let (issue, sprint) = (world.issue_id(issue), Some(world.sprint(&sprint)));
    world.change(at(&hour), Change::IssuePlanned { issue, sprint });
}

#[given(expr = "que a las {string} la tarea {int} salió del sprint")]
fn unplanned(world: &mut InsightsWorld, hour: String, issue: u32) {
    let issue = world.issue_id(issue);
    let sprint = None;
    world.change(at(&hour), Change::IssuePlanned { issue, sprint });
}

#[given(expr = "que a las {string} la tarea {int} se asignó a {string}")]
fn assigned(world: &mut InsightsWorld, hour: String, issue: u32, who: String) {
    let (issue, assignee) = (world.issue_id(issue), Some(world.account(&who)));
    world.change(at(&hour), Change::IssueAssigned { issue, assignee });
}

#[given(expr = "que a las {string} se eliminó la tarea {int}")]
fn deleted(world: &mut InsightsWorld, hour: String, issue: u32) {
    let issue = world.issue_id(issue);
    world.change(at(&hour), Change::IssueDeleted(issue));
}

#[given(expr = "que a las {string} el estado {string} pasó al grupo {string}")]
fn regrouped(world: &mut InsightsWorld, hour: String, status: String, to: String) {
    let status = world.status(&status);
    let group = group(&to);
    world.change(at(&hour), Change::StatusRegrouped { status, group });
}

#[given(expr = "que a las {string} se añadió el estado {string} al grupo {string}")]
fn status_added(world: &mut InsightsWorld, hour: String, name: String, to: String) {
    let status = Status {
        id: world.status(&name),
        name,
        group: group(&to),
    };
    world.change(at(&hour), Change::StatusAdded(status));
}

#[given(expr = "que a las {string} el estado {string} pasó a llamarse {string}")]
fn status_renamed(world: &mut InsightsWorld, hour: String, before: String, name: String) {
    let status = world.status(&before);
    world.statuses.insert(name.clone(), status);
    world.change(at(&hour), Change::StatusRenamed { status, name });
}

#[given(expr = "que a las {string} se quitó el estado {string}")]
fn status_removed(world: &mut InsightsWorld, hour: String, name: String) {
    let status = world.status(&name);
    world.change(at(&hour), Change::StatusRemoved(status));
}

#[given(expr = "que a las {string} los estados se ordenaron {string}")]
fn reordered(world: &mut InsightsWorld, hour: String, order: String) {
    let order = order.split(", ").map(|name| world.status(name)).collect();
    world.change(at(&hour), Change::StatusesReordered(order));
}

async fn look(world: &mut InsightsWorld, who: &str, sprint: Option<SprintId>) {
    let actor = world.account(who);
    let reports = ViewReports::new(&world.log, &world.access)
        .execute(actor, world.organization, world.project, sprint)
        .await;
    world.reports = Some(reports);
}

#[when(expr = "{string} mira los informes del proyecto")]
async fn looks(world: &mut InsightsWorld, who: String) {
    look(world, &who, None).await;
}

#[when(expr = "{string} mira los informes del {string}")]
async fn looks_at_sprint(world: &mut InsightsWorld, who: String, sprint: String) {
    let sprint = world.sprint(&sprint);
    look(world, &who, Some(sprint)).await;
}

#[then(regex = r#"^el burndown es del "([^"]+)", (abierto|cerrado), que acaba el "([^"]+)"$"#)]
fn burndown_of(world: &mut InsightsWorld, name: String, state: String, end: String) {
    let burndown = world.burndown();
    assert_eq!(burndown.name, name);
    assert_eq!(burndown.closed_at.is_some(), state == "cerrado");
    assert_eq!(burndown.end, end);
}

#[then("lo que queda del sprint es")]
fn left(world: &mut InsightsWorld, step: &Step) {
    let steps: Vec<_> = world
        .burndown()
        .steps
        .iter()
        .map(|step| (step.at, step.left.issues, step.left.points))
        .collect();
    let expected: Vec<_> = rows(step)
        .iter()
        .map(|row| (at(&row[0]), number(&row[1]), number(&row[2])))
        .collect();
    assert_eq!(steps, expected);
}

#[then(expr = "se puede elegir entre {string}")]
fn choices(world: &mut InsightsWorld, names: String) {
    let sprints: Vec<_> = world
        .seen()
        .sprints
        .iter()
        .map(|sprint| sprint.name.as_str())
        .collect();
    assert_eq!(sprints.join(", "), names);
}

#[then("la velocidad es")]
fn velocity(world: &mut InsightsWorld, step: &Step) {
    let velocity: Vec<_> = world
        .seen()
        .velocity
        .iter()
        .map(|sprint| {
            let (committed, completed) = (sprint.committed, sprint.completed);
            vec![
                sprint.name.clone(),
                committed.issues.to_string(),
                committed.points.to_string(),
                completed.issues.to_string(),
                completed.points.to_string(),
            ]
        })
        .collect();
    assert_eq!(velocity, rows(step));
}

#[then(expr = "la velocidad va del {string} al {string}")]
fn velocity_range(world: &mut InsightsWorld, first: String, last: String) {
    let velocity = &world.seen().velocity;
    assert_eq!(velocity.len(), 10);
    assert_eq!(velocity[0].name, first);
    assert_eq!(velocity[9].name, last);
}

#[then("no hay velocidad")]
fn no_velocity(world: &mut InsightsWorld) {
    assert_eq!(world.seen().velocity, []);
}

#[then("no hay burndown")]
fn no_burndown(world: &mut InsightsWorld) {
    assert_eq!(world.seen().burndown, None);
    assert_eq!(world.seen().sprints, []);
}

#[then("la distribución por estado es")]
fn by_status(world: &mut InsightsWorld, step: &Step) {
    let found: Vec<_> = world
        .seen()
        .distribution
        .by_status
        .iter()
        .map(|share| (share.name.as_str(), share.group, share.issues))
        .collect();
    let expected: Vec<_> = rows(step)
        .iter()
        .map(|row| (row[0].as_str(), group(&row[1]), number(&row[2])))
        .collect();
    assert_eq!(found, expected);
}

fn progress(row: &[String]) -> Progress {
    Progress {
        open: number(&row[1]),
        done: number(&row[2]),
    }
}

#[then("la distribución por persona es")]
fn by_assignee(world: &mut InsightsWorld, step: &Step) {
    let expected: Vec<_> = rows(step)
        .iter()
        .map(|row| {
            let who = (row[0] != "-").then(|| world.account(&row[0]));
            (who, progress(row))
        })
        .collect();
    assert_eq!(world.seen().distribution.by_assignee, expected);
}

#[then("la distribución por tipo es")]
fn by_type(world: &mut InsightsWorld, step: &Step) {
    let expected: Vec<_> = rows(step)
        .iter()
        .map(|row| (issue_type(&row[0]), progress(row)))
        .collect();
    assert_eq!(world.seen().distribution.by_type, expected);
}

#[then("no encuentra el sprint")]
fn sprint_not_found(world: &mut InsightsWorld) {
    assert_eq!(world.reports, Some(Err(ViewReportsError::SprintNotFound)));
}

#[then("no encuentra los informes del proyecto")]
fn not_found(world: &mut InsightsWorld) {
    assert_eq!(world.reports, Some(Err(ViewReportsError::NotFound)));
}

#[then("no se le permiten los informes")]
fn not_allowed(world: &mut InsightsWorld) {
    assert_eq!(world.reports, Some(Err(ViewReportsError::NotAllowed)));
}
