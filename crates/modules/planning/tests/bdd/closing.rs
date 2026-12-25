//! Steps of closing a sprint (E6-3, D56).

use ceiba_kernel::{Clock as _, IdGenerator};
use ceiba_planning::application::ports::SprintRepository as _;
use ceiba_planning::application::{CloseSprint, SprintClose};
use ceiba_planning::domain::{Sprint, SprintEvent, SprintId, SprintState};
use cucumber::{given, then, when};

use crate::steps::start_sprint;
use crate::support::{PlanningWorld, project_id, seed_sprint, timestamp};

fn named(world: &PlanningWorld, name: &str) -> SprintId {
    *world
        .named
        .get(name)
        .unwrap_or_else(|| panic!("no sprint named {name:?}"))
}

async fn stored(world: &PlanningWorld, name: &str) -> Sprint {
    world
        .sprints
        .find(named(world, name))
        .await
        .unwrap()
        .expect("the sprint is stored")
}

async fn close(
    world: &mut PlanningWorld,
    username: &str,
    name: &str,
    key: &str,
    revision: u64,
    move_to: Option<SprintId>,
) {
    let actor = world.account(username);
    let sprint = named(world, name);
    let result = CloseSprint::new(
        &world.sprints,
        &world.access,
        &world.published,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        world.organization,
        project_id(world, key),
        sprint,
        SprintClose { revision, move_to },
    )
    .await
    .map_err(Into::into);
    world.last_sprint_id = Some(sprint);
    world.last = Some(result);
}

#[given(expr = "que el proyecto {string} tiene el sprint planificado {string}")]
async fn planned_sprint(world: &mut PlanningWorld, key: String, name: String) {
    let sprint = seed_sprint(
        world,
        project_id(world, &key),
        &name,
        SprintState::Planned,
        timestamp("2026-11-21T10:00:00Z"),
    )
    .await;
    world.named.insert(name, sprint.id());
}

#[given(expr = "que el proyecto {string} tiene un sprint cerrado llamado {string}")]
async fn closed_sprint(world: &mut PlanningWorld, key: String, name: String) {
    let sprint = seed_sprint(
        world,
        project_id(world, &key),
        &name,
        SprintState::Closed,
        timestamp("2026-11-19T10:00:00Z"),
    )
    .await;
    world.named.insert(name, sprint.id());
}

#[given(expr = "que el sprint {string} tiene fechas")]
async fn sprint_with_dates(world: &mut PlanningWorld, name: String) {
    let sprint = stored(world, &name).await;
    let edited = Sprint::restore(
        sprint.id(),
        sprint.organization_id(),
        sprint.project_id(),
        sprint.name().clone(),
        sprint.goal().cloned(),
        Some(ceiba_planning::domain::SprintDate::parse("2026-12-15").unwrap()),
        Some(ceiba_planning::domain::SprintDate::parse("2026-12-28").unwrap()),
        sprint.state(),
        sprint.revision() + 1,
        sprint.created_at(),
        sprint.updated_at(),
    );
    let event = SprintEvent::SprintEdited {
        event_id: world.ids.generate(),
        organization_id: sprint.organization_id(),
        project_id: sprint.project_id(),
        sprint_id: sprint.id(),
        revision: edited.revision(),
        name: sprint.name().clone(),
        start_date: edited.start_date(),
        end_date: edited.end_date(),
        account_id: world.account("luis"),
        occurred_at: sprint.updated_at(),
    };
    world
        .sprints
        .edit(edited, sprint.revision(), event)
        .await
        .unwrap();
}

#[given(
    regex = r#"^que "([^"]+)" cerró el sprint "([^"]+)" del proyecto "([^"]+)" llevando lo pendiente (al backlog|a "([^"]+)")$"#
)]
async fn closed_before(
    world: &mut PlanningWorld,
    username: String,
    name: String,
    key: String,
    _destination: String,
    move_to: String,
) {
    let move_to = (!move_to.is_empty()).then(|| named(world, &move_to));
    let revision = stored(world, &name).await.revision();
    close(world, &username, &name, &key, revision, move_to).await;
    assert!(matches!(world.last, Some(Ok(_))), "{:?}", world.last);
}

/// The race of D86: the destination is still planned for whoever closes, and
/// someone starts it before the close is saved.
#[given(expr = "que {string} inicia el sprint {string} justo antes de que se guarde el cierre")]
async fn started_before_the_close(world: &mut PlanningWorld, username: String, name: String) {
    let actor = world.account(&username);
    let (started, event) = stored(world, &name)
        .await
        .start(world.ids.generate(), actor, world.clock.now())
        .unwrap();
    world.sprints.start_before_the_next_close(started, event);
}

#[when(
    regex = r#"^"([^"]+)" cierra el sprint "([^"]+)" del proyecto "([^"]+)" con revisión (\d+) y lleva lo pendiente (al backlog|a un sprint que no existe|a "([^"]+)")$"#
)]
async fn closes(
    world: &mut PlanningWorld,
    username: String,
    name: String,
    key: String,
    revision: u64,
    destination: String,
    move_to: String,
) {
    let move_to = match destination.as_str() {
        "al backlog" => None,
        "a un sprint que no existe" => Some(SprintId::new(world.ids.generate())),
        _ => Some(named(world, &move_to)),
    };
    close(world, &username, &name, &key, revision, move_to).await;
}

#[when(expr = "{string} inicia el sprint {string} del proyecto {string}")]
async fn starts(world: &mut PlanningWorld, username: String, name: String, key: String) {
    let sprint = stored(world, &name).await;
    start_sprint(world, &username, &key, sprint.id(), sprint.revision()).await;
}

#[then(expr = "el sprint {string} está cerrado en la revisión {int}")]
async fn is_closed(world: &mut PlanningWorld, name: String, revision: u64) {
    let sprint = stored(world, &name).await;
    assert_eq!(sprint.state(), SprintState::Closed);
    assert_eq!(sprint.revision(), revision);
}

#[then(expr = "el sprint {string} sigue activo")]
async fn still_active(world: &mut PlanningWorld, name: String) {
    assert_eq!(stored(world, &name).await.state(), SprintState::Active);
}

#[then(expr = "el sprint {string} está activo")]
async fn is_active(world: &mut PlanningWorld, name: String) {
    assert!(matches!(world.last, Some(Ok(_))), "{:?}", world.last);
    assert_eq!(stored(world, &name).await.state(), SprintState::Active);
}

fn closed_events(world: &PlanningWorld) -> Vec<SprintEvent> {
    world
        .stored_events()
        .into_iter()
        .filter(|event| event.name() == "SprintClosed")
        .collect()
}

#[then(regex = r#"^se emite "SprintClosed" que lleva lo pendiente (al backlog|a "([^"]+)")$"#)]
async fn closed_event(world: &mut PlanningWorld, _destination: String, move_to: String) {
    let expected = (!move_to.is_empty()).then(|| named(world, &move_to));
    let events = closed_events(world);
    assert_eq!(events.len(), 1, "{events:?}");
    let SprintEvent::SprintClosed {
        move_to, revision, ..
    } = &events[0]
    else {
        unreachable!()
    };
    assert_eq!(*move_to, expected);
    assert_eq!(*revision, 2);
    // Without the goal, as every event of a sprint (D52).
    assert!(!format!("{:?}", events[0]).contains("goal"));
}

#[then(expr = "se avisa a los demás del evento {string}")]
async fn published(world: &mut PlanningWorld, name: String) {
    let published: Vec<&'static str> = world
        .published
        .published()
        .iter()
        .map(SprintEvent::name)
        .collect();
    assert_eq!(published, [name.as_str()]);
}

#[then(expr = "no se emite ningún {string}")]
async fn none(world: &mut PlanningWorld, name: String) {
    let events = world.stored_events();
    assert!(
        events.iter().all(|event| event.name() != name),
        "{events:?}"
    );
}

#[then(expr = "no se emite otro {string}")]
async fn no_other(world: &mut PlanningWorld, _name: String) {
    assert_eq!(closed_events(world).len(), 1);
}
