//! Steps of the reports of a project (E10-1, D97).

use ceiba_ui::gateway::{
    Burndown, BurndownStep, GatewayError, Progress, ProjectId, ReportedSprint, Reports,
    SprintVelocity, Work,
};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::reports::{Measure, ReportsTab};
use ceiba_ui::{Msg, Route};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, account_of};
use crate::versions::page;

fn tab(world: &UiWorld) -> &ReportsTab {
    page(world).reports()
}

fn shown(world: &UiWorld) -> &Reports {
    match tab(world).shown() {
        Loadable::Loaded(reports) => reports,
        other => panic!("the reports are not loaded: {other:?}"),
    }
}

fn measure(word: &str) -> Measure {
    match word {
        "puntos" => Measure::Points,
        "tareas" => Measure::Issues,
        other => panic!("unknown measure {other:?}"),
    }
}

/// Starts a sprint in the project, with that work in it, and says who it is.
fn start(world: &UiWorld, key: &str, name: &str, left: Work, closed: bool) -> ReportedSprint {
    let sprint = ReportedSprint {
        id: world.server.new_id(),
        name: name.to_owned(),
    };
    let at = "2026-12-29T10:00:00Z".to_owned();
    let burndown = Burndown {
        sprint: sprint.clone(),
        end_date: "2027-01-08".to_owned(),
        closed_at: closed.then(|| at.clone()),
        steps: vec![BurndownStep { at, left }],
    };
    world.server.with_project(key, |project| {
        project.reports.sprints.insert(0, sprint.clone());
        project.burndowns.push(burndown);
    });
    sprint
}

#[given(expr = "que en el proyecto {string} se han hecho estos sprints:")]
fn sprints_done(world: &mut UiWorld, key: String, step: &Step) {
    for row in &step.table.as_ref().unwrap().rows[1..] {
        let number = |index: usize| row[index].parse().unwrap();
        let work = |issues, points| Work {
            issues: number(issues),
            points: number(points),
        };
        let committed = work(1, 2);
        let sprint = start(world, &key, &row[0], committed, true);
        let velocity = SprintVelocity {
            sprint,
            committed,
            completed: work(3, 4),
        };
        world
            .server
            .with_project(&key, |project| project.reports.velocity.push(velocity));
    }
}

#[given(
    expr = "que en el proyecto {string} el {string} está abierto con {int} tareas y {int} puntos"
)]
fn sprint_open(world: &mut UiWorld, key: String, name: String, issues: u32, points: u32) {
    start(world, &key, &name, Work { issues, points }, false);
}

#[given(
    expr = "que en el proyecto {string} {string} tiene {int} tareas sin terminar y {int} hechas"
)]
fn busy(world: &mut UiWorld, key: String, who: String, open: u32, done: u32) {
    let share = (Some(account_of(&who)), Progress { open, done });
    world
        .server
        .with_project(&key, |project| project.reports.by_assignee.push(share));
}

#[given(expr = "que el servidor ya no conoce el {string} del proyecto {string}")]
fn forgotten(world: &mut UiWorld, name: String, key: String) {
    world.server.with_project(&key, |project| {
        project.burndowns.retain(|one| one.sprint.name != name);
        project.reports.sprints.retain(|one| one.name != name);
    });
}

#[given("que el servidor falla una vez al dar los informes")]
fn fails_once(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::Reports, GatewayError::Unreachable);
}

#[given(expr = "que abre la pestaña «Informes» del proyecto {string}")]
#[when(expr = "abre la pestaña «Informes» del proyecto {string}")]
async fn opens(world: &mut UiWorld, key: String) {
    let project: ProjectId = world
        .server
        .with_project(&key, |project| project.id.clone());
    world.go(Route::ProjectReports(project)).await;
}

#[given(expr = "que elige el burndown del {string}")]
#[when(expr = "elige el burndown del {string}")]
async fn chooses_sprint(world: &mut UiWorld, name: String) {
    let sprints = &shown(world).sprints;
    let id = sprints
        .iter()
        .find(|sprint| sprint.name == name)
        .map(|sprint| sprint.id.clone())
        .unwrap();
    world.send(Msg::ReportedSprintChosen(id)).await;
}

#[given(regex = "^que elige ver los informes en (puntos|tareas)$")]
#[when(regex = "^elige ver los informes en (puntos|tareas)$")]
async fn chooses_measure(world: &mut UiWorld, word: String) {
    world.send(Msg::MeasureChosen(measure(&word))).await;
}

#[when("reintenta cargar los informes")]
async fn retries(world: &mut UiWorld) {
    world.send(Msg::RetryReportsPressed).await;
}

#[then(expr = "ve el burndown del {string}")]
fn sees_burndown(world: &mut UiWorld, name: String) {
    let burndown = shown(world).burndown.as_ref().unwrap();
    assert_eq!(burndown.sprint.name, name);
    assert_eq!(
        tab(world).selected_sprint(),
        Some(burndown.sprint.id.as_str())
    );
}

#[then(regex = r"^lo que queda es (\d+) en (puntos|tareas)$")]
fn left(world: &mut UiWorld, expected: u32, word: String) {
    assert_eq!(tab(world).measure(), measure(&word));
    let burndown = shown(world).burndown.as_ref().unwrap();
    let left = burndown.steps.last().unwrap().left;
    assert_eq!(tab(world).measure().of(left), expected);
}

#[then(expr = "puede elegir el burndown de {string}")]
fn choices(world: &mut UiWorld, names: String) {
    let sprints: Vec<_> = shown(world)
        .sprints
        .iter()
        .map(|sprint| sprint.name.as_str())
        .collect();
    assert_eq!(sprints.join(", "), names);
}

#[then(regex = r"^la velocidad media es ([\d.]+) en (puntos|tareas)$")]
fn average(world: &mut UiWorld, expected: String, word: String) {
    assert_eq!(tab(world).measure(), measure(&word));
    let average = tab(world).average_velocity().unwrap();
    assert_eq!(average.to_string(), expected);
}

#[then("no ve ningún burndown")]
fn no_burndown(world: &mut UiWorld) {
    assert_eq!(shown(world).burndown, None);
    assert_eq!(tab(world).selected_sprint(), None);
}

#[then("no ve la velocidad")]
fn no_velocity(world: &mut UiWorld) {
    assert_eq!(tab(world).average_velocity(), None);
}

#[then(expr = "ve que {string} tiene {int} tareas sin terminar y {int} hechas")]
fn share(world: &mut UiWorld, who: String, open: u32, done: u32) {
    let (account, progress) = &shown(world).by_assignee[0];
    let name = page(world).person_name(account.as_ref().unwrap());
    assert_eq!(name, Some(who.as_str()));
    assert_eq!(*progress, Progress { open, done });
}

#[then("los informes avisan de que no se pudieron cargar")]
fn says_failed(world: &mut UiWorld) {
    assert_eq!(tab(world).shown(), &Loadable::Failed);
}

#[then("los informes avisan de que no se pudieron poner al día")]
fn says_stale(world: &mut UiWorld) {
    assert!(tab(world).is_stale());
}

#[then("los informes no avisan de nada")]
fn says_nothing(world: &mut UiWorld) {
    assert!(!tab(world).is_stale());
}
