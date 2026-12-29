use ceiba_kernel::IdGenerator;
use ceiba_planning::application::ports::SprintRepository as _;
use ceiba_planning::application::{
    CreateSprint, EditSprint, ListSprints, SprintDraft, SprintEdit, SprintStart, StartSprint,
};
use ceiba_planning::domain::{
    AccountId, Sprint, SprintEvent, SprintId, SprintState, SprintViolation,
};
use cucumber::{given, then, when};

use crate::support::{PlanningWorld, Rejection, project_id, role, seed_sprint, timestamp};

fn account(world: &mut PlanningWorld, username: &str) -> AccountId {
    world.account(username)
}

async fn create_sprint(
    world: &mut PlanningWorld,
    username: &str,
    key: &str,
    name: String,
    goal: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
) {
    let actor = account(world, username);
    let project = project_id(world, key);
    let result = CreateSprint::new(&world.sprints, &world.access, &world.clock, &world.ids)
        .execute(
            actor,
            world.organization,
            project,
            SprintDraft {
                name,
                goal,
                start_date,
                end_date,
            },
        )
        .await
        .map_err(Into::into);
    world.last = Some(result);
}

fn current_sprint(world: &PlanningWorld) -> &Sprint {
    match &world.last {
        Some(Ok(sprint)) => sprint,
        other => panic!("the last sprint operation did not succeed: {other:?}"),
    }
}

#[allow(clippy::too_many_arguments)]
async fn edit_sprint(
    world: &mut PlanningWorld,
    username: &str,
    key: &str,
    sprint_id: SprintId,
    revision: u64,
    name: String,
    goal: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
) {
    let actor = account(world, username);
    let project = project_id(world, key);
    let result = EditSprint::new(&world.sprints, &world.access, &world.clock, &world.ids)
        .execute(
            actor,
            world.organization,
            project,
            sprint_id,
            SprintEdit {
                revision,
                name,
                goal,
                start_date,
                end_date,
            },
        )
        .await
        .map_err(Into::into);
    world.last = Some(result);
}

#[allow(clippy::too_many_arguments)]
async fn edit_current(
    world: &mut PlanningWorld,
    username: &str,
    key: &str,
    revision: u64,
    name: String,
    goal: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
) {
    let sprint_id = current_sprint(world).id();
    edit_sprint(
        world, username, key, sprint_id, revision, name, goal, start_date, end_date,
    )
    .await;
}

pub(crate) async fn start_sprint(
    world: &mut PlanningWorld,
    username: &str,
    key: &str,
    sprint_id: SprintId,
    revision: u64,
) {
    let actor = account(world, username);
    let result = StartSprint::new(
        &world.sprints,
        &world.access,
        &world.rules,
        &world.rules,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        world.organization,
        project_id(world, key),
        sprint_id,
        SprintStart { revision },
    )
    .await
    .map_err(Into::into);
    world.last_sprint_id = Some(sprint_id);
    world.last = Some(result);
}

fn last_error(world: &PlanningWorld) -> &Rejection {
    match &world.last {
        Some(Err(error)) => error,
        other => panic!("the last sprint operation was not rejected: {other:?}"),
    }
}

fn event_named<'a>(events: &'a [SprintEvent], name: &str) -> Vec<&'a SprintEvent> {
    events.iter().filter(|event| event.name() == name).collect()
}

#[given(regex = r#"^que "([^"]+)" creó el proyecto "([^"]+)" con la plantilla Scrum en español$"#)]
async fn created_project(world: &mut PlanningWorld, username: String, key: String) {
    let actor = account(world, &username);
    let project = ceiba_planning::domain::ProjectId::new(world.ids.generate());
    world.access.create(project, world.organization);
    world.access.grant(actor, project, role("admin"));
    world.projects.insert(key, project);
}

#[given(regex = r#"^que "([^"]+)" es (admin|miembro|solo lectura) del proyecto "([^"]+)"$"#)]
async fn project_member(
    world: &mut PlanningWorld,
    username: String,
    role_name: String,
    key: String,
) {
    let actor = account(world, &username);
    let project = project_id(world, &key);
    world.access.grant(actor, project, role(&role_name));
}

#[given(expr = "que {string} no es miembro del proyecto {string}")]
async fn not_project_member(world: &mut PlanningWorld, username: String, _key: String) {
    account(world, &username);
}

#[given(regex = r#"^que "([^"]+)" expulsa a "([^"]+)" de la organización del proyecto "([^"]+)"$"#)]
async fn expelled_from_organization(
    world: &mut PlanningWorld,
    _owner: String,
    username: String,
    _key: String,
) {
    let actor = account(world, &username);
    world.access.expel(actor);
}

#[given(
    regex = r#"^que "([^"]+)" creó en el proyecto "([^"]+)" un sprint con nombre "([^"]+)" y revisión 1$"#
)]
async fn created_sprint_revision_one(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
) {
    create_sprint(world, &username, &key, name, None, None, None).await;
    assert!(matches!(world.last, Some(Ok(_))));
    assert_eq!(current_sprint(world).revision(), 1);
}

#[given(expr = "que el sprint ya se editó y quedó en la revisión 2")]
async fn sprint_already_edited(world: &mut PlanningWorld) {
    let sprint = current_sprint(world).clone();
    edit_sprint(
        world,
        "luis",
        "PC",
        sprint.id(),
        1,
        "Nombre de revisión 2".to_owned(),
        sprint.goal().map(|goal| goal.as_str().to_owned()),
        sprint.start_date().map(|date| date.to_string()),
        sprint.end_date().map(|date| date.to_string()),
    )
    .await;
    assert_eq!(current_sprint(world).revision(), 2);
}

#[given(regex = r#"^que "([^"]+)" creó en el proyecto "([^"]+)" el sprint "([^"]+)"$"#)]
async fn created_named_sprint(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
) {
    create_sprint(world, &username, &key, name, None, None, None).await;
}

#[given(
    regex = r#"^que "([^"]+)" creó en el proyecto "([^"]+)" un sprint con nombre "([^"]+)", inicio "([^"]+)" y fin "([^"]+)"$"#
)]
async fn created_sprint_with_dates(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
    start_date: String,
    end_date: String,
) {
    create_sprint(
        world,
        &username,
        &key,
        name,
        None,
        Some(start_date),
        Some(end_date),
    )
    .await;
}

#[given(expr = "que el proyecto {string} tiene el sprint activo {string} con fechas")]
async fn project_has_active_sprint(world: &mut PlanningWorld, key: String, name: String) {
    let sprint = seed_sprint(
        world,
        project_id(world, &key),
        &name,
        SprintState::Active,
        timestamp("2026-11-20T10:00:00Z"),
    )
    .await;
    world.last = Some(Ok(sprint.clone()));
    world.last_sprint_id = Some(sprint.id());
    world.named.insert(name, sprint.id());
}

#[given(
    expr = "que {string} creó en el proyecto {string} un sprint con solo fecha de fin {string}"
)]
async fn created_sprint_with_only_end_date(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    end_date: String,
) {
    create_sprint(
        world,
        &username,
        &key,
        "Sprint sin inicio".to_owned(),
        None,
        None,
        Some(end_date),
    )
    .await;
}

#[given(
    expr = "que el proyecto {string} tiene sprints planificados y activos con instantes de creación distintos"
)]
async fn project_has_planned_and_active_sprints(world: &mut PlanningWorld, key: String) {
    let project = project_id(world, &key);
    seed_sprint(
        world,
        project,
        "Planificado primero",
        SprintState::Planned,
        timestamp("2026-11-20T10:00:00Z"),
    )
    .await;
    seed_sprint(
        world,
        project,
        "Activo después",
        SprintState::Active,
        timestamp("2026-11-21T10:00:00Z"),
    )
    .await;
}

#[given(expr = "que también tiene un sprint cerrado")]
async fn project_has_closed_sprint(world: &mut PlanningWorld) {
    seed_sprint(
        world,
        project_id(world, "PC"),
        "Sprint cerrado",
        SprintState::Closed,
        timestamp("2026-11-22T10:00:00Z"),
    )
    .await;
}

#[when(regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con nombre "([^"]+)"$"#)]
async fn creates_sprint(world: &mut PlanningWorld, username: String, key: String, name: String) {
    create_sprint(world, &username, &key, name, None, None, None).await;
}

#[when(
    regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con nombre "([^"]+)", objetivo "([^"]+)", inicio "([^"]+)" y fin "([^"]+)"$"#
)]
async fn creates_sprint_with_fields(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
    goal: String,
    start_date: String,
    end_date: String,
) {
    create_sprint(
        world,
        &username,
        &key,
        name,
        Some(goal),
        Some(start_date),
        Some(end_date),
    )
    .await;
}

#[when(
    regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con nombre "([^"]+)" sin objetivo ni fechas$"#
)]
async fn creates_sprint_without_optional_fields(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
) {
    create_sprint(world, &username, &key, name, None, None, None).await;
}

#[when(regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" dos sprints con el nombre "([^"]+)"$"#)]
async fn creates_two_same_name_sprints(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
) {
    for _ in 0..2 {
        create_sprint(world, &username, &key, name.clone(), None, None, None).await;
        assert!(matches!(world.last, Some(Ok(_))));
    }
}

#[when(
    regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con un nombre de 65 caracteres$"#
)]
async fn creates_sprint_with_long_name(world: &mut PlanningWorld, username: String, key: String) {
    create_sprint(world, &username, &key, "a".repeat(65), None, None, None).await;
}

#[when(
    regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con un nombre de 64 caracteres Unicode$"#
)]
async fn creates_sprint_with_unicode_name(
    world: &mut PlanningWorld,
    username: String,
    key: String,
) {
    create_sprint(world, &username, &key, "é".repeat(64), None, None, None).await;
}

#[when(
    regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con nombre "([^"]+)" y objetivo "([^"]+)"$"#
)]
async fn creates_sprint_with_goal(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
    goal: String,
) {
    create_sprint(world, &username, &key, name, Some(goal), None, None).await;
}

#[when(
    regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con nombre "([^"]+)" y un objetivo de 1001 caracteres$"#
)]
async fn creates_sprint_with_long_goal(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
) {
    create_sprint(
        world,
        &username,
        &key,
        name,
        Some("a".repeat(1001)),
        None,
        None,
    )
    .await;
}

#[when(
    regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con nombre "([^"]+)", inicio "([^"]+)" y fin "([^"]+)"$"#
)]
async fn creates_sprint_with_dates(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
    start_date: String,
    end_date: String,
) {
    create_sprint(
        world,
        &username,
        &key,
        name,
        None,
        Some(start_date),
        Some(end_date),
    )
    .await;
}

#[when(
    regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" un sprint con nombre "([^"]+)" e inicio "([^"]+)"$"#
)]
async fn creates_sprint_with_malformed_date(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
    start_date: String,
) {
    create_sprint(world, &username, &key, name, None, Some(start_date), None).await;
}

#[when(
    regex = r#"^"([^\"]+)" inicia el sprint actual en el proyecto "([^\"]+)" con revisión (\d+)$"#
)]
async fn starts_current_sprint(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    revision: u64,
) {
    let sprint_id = current_sprint(world).id();
    start_sprint(world, &username, &key, sprint_id, revision).await;
}

#[when(regex = r#"^"([^\"]+)" inicia ese sprint en el proyecto "([^\"]+)" con revisión (\d+)$"#)]
async fn starts_sprint_from_another_project(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    revision: u64,
) {
    let sprint_id = current_sprint(world).id();
    start_sprint(world, &username, &key, sprint_id, revision).await;
}

#[when(expr = "{string} edita el sprint activo quitando la fecha de inicio")]
async fn edits_active_sprint_without_start_date(world: &mut PlanningWorld, username: String) {
    let sprint = current_sprint(world).clone();
    edit_sprint(
        world,
        &username,
        "PC",
        sprint.id(),
        sprint.revision(),
        sprint.name().as_str().to_owned(),
        sprint.goal().map(|goal| goal.as_str().to_owned()),
        None,
        sprint.end_date().map(|date| date.to_string()),
    )
    .await;
}

#[when(expr = "{string} edita el nombre del sprint activo a {string}")]
async fn edits_active_sprint_name(world: &mut PlanningWorld, username: String, name: String) {
    let sprint = current_sprint(world).clone();
    edit_sprint(
        world,
        &username,
        "PC",
        sprint.id(),
        sprint.revision(),
        name,
        sprint.goal().map(|goal| goal.as_str().to_owned()),
        sprint.start_date().map(|date| date.to_string()),
        sprint.end_date().map(|date| date.to_string()),
    )
    .await;
}

#[when(
    regex = r#"^"([^"]+)" edita el sprint con nombre "([^"]+)", revisión (\d+), nuevo nombre "([^"]+)", objetivo "([^"]+)", inicio "([^"]+)" y fin "([^"]+)"$"#
)]
#[allow(clippy::too_many_arguments)]
async fn edits_all_sprint_fields(
    world: &mut PlanningWorld,
    username: String,
    original_name: String,
    revision: u64,
    name: String,
    goal: String,
    start_date: String,
    end_date: String,
) {
    assert_eq!(current_sprint(world).name().as_str(), original_name);
    edit_current(
        world,
        &username,
        "PC",
        revision,
        name,
        Some(goal),
        Some(start_date),
        Some(end_date),
    )
    .await;
}

#[when(regex = r#"^"([^"]+)" edita el sprint con los mismos cuatro campos y revisión (\d+)$"#)]
async fn edits_sprint_without_changes(world: &mut PlanningWorld, username: String, revision: u64) {
    let sprint = current_sprint(world).clone();
    edit_current(
        world,
        &username,
        "PC",
        revision,
        sprint.name().as_str().to_owned(),
        sprint.goal().map(|goal| goal.as_str().to_owned()),
        sprint.start_date().map(|date| date.to_string()),
        sprint.end_date().map(|date| date.to_string()),
    )
    .await;
}

#[when(regex = r#"^"([^"]+)" edita el sprint con revisión (\d+) y nombre "([^"]+)"$"#)]
async fn edits_sprint_at_revision(
    world: &mut PlanningWorld,
    username: String,
    revision: u64,
    name: String,
) {
    edit_current(world, &username, "PC", revision, name, None, None, None).await;
}

#[when(
    regex = r#"^"([^"]+)" edita en el proyecto "([^"]+)" ese sprint con revisión (\d+) y nombre "([^"]+)"$"#
)]
async fn edits_sprint_from_another_project(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    revision: u64,
    name: String,
) {
    let sprint_id = current_sprint(world).id();
    edit_sprint(
        world, &username, &key, sprint_id, revision, name, None, None, None,
    )
    .await;
}

#[when(expr = "{string} lista los sprints del proyecto {string}")]
async fn lists_sprints(world: &mut PlanningWorld, username: String, key: String) {
    let actor = account(world, &username);
    let result = ListSprints::new(&world.sprints, &world.access)
        .execute(actor, world.organization, project_id(world, &key))
        .await
        .map_err(Into::into);
    world.listed = Some(result);
}

#[when(
    regex = r#"^"([^"]+)" crea y edita un sprint en el proyecto "([^"]+)" con el objetivo "([^"]+)"$"#
)]
async fn creates_and_edits_sprint_goal(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    goal: String,
) {
    create_sprint(
        world,
        &username,
        &key,
        "Sprint con objetivo".to_owned(),
        Some(goal.clone()),
        None,
        None,
    )
    .await;
    let sprint_id = current_sprint(world).id();
    edit_sprint(
        world,
        &username,
        &key,
        sprint_id,
        1,
        "Sprint editado".to_owned(),
        Some(goal),
        None,
        None,
    )
    .await;
}

#[then(expr = "el sprint tiene el nombre {string}")]
async fn sprint_has_name(world: &mut PlanningWorld, expected: String) {
    assert_eq!(current_sprint(world).name().as_str(), expected);
}

#[then(expr = "el sprint tiene el objetivo {string}")]
async fn sprint_has_goal(world: &mut PlanningWorld, expected: String) {
    assert_eq!(
        current_sprint(world).goal().map(|goal| goal.as_str()),
        Some(expected.as_str())
    );
}

#[then(expr = "el sprint tiene las fechas {string} y {string}")]
async fn sprint_has_dates(world: &mut PlanningWorld, start: String, end: String) {
    assert_eq!(
        current_sprint(world)
            .start_date()
            .map(|date| date.to_string()),
        Some(start)
    );
    assert_eq!(
        current_sprint(world)
            .end_date()
            .map(|date| date.to_string()),
        Some(end)
    );
}

#[then(regex = r#"^el sprint está en estado "([^"]+)" y revisión (\d+)$"#)]
async fn sprint_has_state_and_revision(world: &mut PlanningWorld, state: String, revision: u64) {
    assert_eq!(current_sprint(world).state().as_str(), state.to_lowercase());
    assert_eq!(current_sprint(world).revision(), revision);
}

#[then(regex = r#"^el sprint está en estado "([^"]+)"$"#)]
async fn sprint_has_state(world: &mut PlanningWorld, state: String) {
    assert_eq!(current_sprint(world).state().as_str(), state.to_lowercase());
}

#[then(expr = "el sprint sigue en estado {string}")]
async fn sprint_still_has_state(world: &mut PlanningWorld, state: String) {
    let sprint_id = world
        .last_sprint_id
        .unwrap_or_else(|| panic!("no sprint was just started"));
    let sprint = world
        .sprints
        .find(sprint_id)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("the sprint was not stored"));
    assert_eq!(sprint.state().as_str(), state.to_lowercase());
}

#[then(expr = "el sprint tiene el nombre {string} y sigue en estado {string}")]
async fn sprint_has_name_and_state(world: &mut PlanningWorld, name: String, state: String) {
    assert_eq!(current_sprint(world).name().as_str(), name);
    assert_eq!(current_sprint(world).state().as_str(), state.to_lowercase());
}

#[then(expr = "el sprint no tiene objetivo ni fechas")]
async fn sprint_has_no_optional_fields(world: &mut PlanningWorld) {
    assert_eq!(current_sprint(world).goal(), None);
    assert_eq!(current_sprint(world).start_date(), None);
    assert_eq!(current_sprint(world).end_date(), None);
}

#[then(expr = "se emite {string} sin el objetivo")]
async fn created_event_has_no_goal(world: &mut PlanningWorld, name: String) {
    let events = world.stored_events();
    let matching = event_named(&events, &name);
    assert_eq!(matching.len(), 1);
    assert!(!format!("{:?}", matching[0]).contains("goal"));
}

#[then(expr = "existen dos sprints con el nombre {string} en el proyecto {string}")]
async fn two_sprints_have_the_same_name(world: &mut PlanningWorld, name: String, key: String) {
    let sprints = world.sprints.list(project_id(world, &key)).await.unwrap();
    assert_eq!(
        sprints
            .iter()
            .filter(|sprint| sprint.name().as_str() == name)
            .count(),
        2
    );
}

#[then(expr = "el sprint se crea con esos 64 caracteres")]
async fn sprint_is_created_with_64_unicode_characters(world: &mut PlanningWorld) {
    assert_eq!(current_sprint(world).name().as_str(), "é".repeat(64));
}

#[then(expr = "el sprint no tiene objetivo")]
async fn sprint_has_no_goal(world: &mut PlanningWorld) {
    assert_eq!(current_sprint(world).goal(), None);
}

#[then(regex = r"^la operación se rechaza porque (.+)$")]
async fn operation_is_rejected_for(world: &mut PlanningWorld, reason: String) {
    match reason.as_str() {
        "no tiene permiso" => assert_eq!(last_error(world), &Rejection::NotAllowed),
        "el proyecto no se encuentra" => assert_eq!(last_error(world), &Rejection::NotFound),
        "el nombre del sprint está vacío" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::NameMissing)
        ),
        "el nombre del sprint es demasiado largo" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::NameTooLong)
        ),
        "el objetivo es demasiado largo" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::GoalTooLong)
        ),
        "las fechas del sprint están invertidas" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::DatesReversed)
        ),
        "la fecha del sprint no es válida" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::DateMalformed)
        ),
        "el tablero no usa sprints" => {
            assert_eq!(last_error(world), &Rejection::BoardWithoutSprints)
        }
        "el sprint cambió mientras tanto" => {
            assert_eq!(last_error(world), &Rejection::ChangedMeanwhile)
        }
        "faltan las fechas del sprint" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::DatesRequired)
        ),
        "el sprint ya está activo" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::SprintAlreadyActive)
        ),
        "ya hay otro sprint activo" => {
            assert_eq!(last_error(world), &Rejection::AnotherSprintActive)
        }
        "un sprint activo necesita sus dos fechas" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::DatesRequired)
        ),
        "el sprint no se encuentra" => assert_eq!(last_error(world), &Rejection::SprintNotFound),
        // E6-3, D56.
        "el sprint no está activo" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::SprintNotActive)
        ),
        "el sprint ya está cerrado" => assert_eq!(
            last_error(world),
            &Rejection::Violation(SprintViolation::SprintClosed)
        ),
        "el sprint de destino no está planificado" => {
            assert_eq!(last_error(world), &Rejection::DestinationNotPlanned)
        }
        other => panic!("unknown rejection reason {other:?}"),
    }
}

#[then(expr = "el sprint tiene el nombre {string} y el objetivo {string}")]
async fn edited_sprint_has_name_and_goal(world: &mut PlanningWorld, name: String, goal: String) {
    assert_eq!(current_sprint(world).name().as_str(), name);
    assert_eq!(
        current_sprint(world).goal().map(|value| value.as_str()),
        Some(goal.as_str())
    );
}

#[then(expr = "el sprint está en la revisión {int}")]
async fn sprint_has_revision(world: &mut PlanningWorld, revision: u64) {
    assert_eq!(current_sprint(world).revision(), revision);
}

#[then(expr = "el sprint sigue en la revisión {int}")]
async fn sprint_still_has_revision(world: &mut PlanningWorld, revision: u64) {
    assert_eq!(current_sprint(world).revision(), revision);
}

#[then(expr = "se emite {string} en la revisión {int} sin el objetivo")]
async fn edited_event_has_revision_without_goal(
    world: &mut PlanningWorld,
    name: String,
    revision: u64,
) {
    let events = world.stored_events();
    let matching = event_named(&events, &name);
    assert_eq!(matching.len(), 1);
    assert!(matches!(
        matching[0],
        SprintEvent::SprintEdited { revision: stored, .. } if *stored == revision
    ));
    assert!(!format!("{:?}", matching[0]).contains("goal"));
}

#[then(expr = "no se emite el evento {string}")]
async fn event_is_not_emitted(world: &mut PlanningWorld, name: String) {
    assert!(event_named(&world.stored_events(), &name).is_empty());
}

#[then(expr = "el nombre guardado sigue siendo el de la revisión 2")]
async fn stored_name_is_from_revision_two(world: &mut PlanningWorld) {
    let project = project_id(world, "PC");
    let sprints = world.sprints.list(project).await.unwrap();
    assert_eq!(sprints.len(), 1);
    assert_eq!(sprints[0].name().as_str(), "Nombre de revisión 2");
    assert_eq!(sprints[0].revision(), 2);
}

#[then(expr = "recibe los sprints planificados y activos ordenados por instante de creación")]
async fn listed_sprints_are_planned_and_active_in_order(world: &mut PlanningWorld) {
    let listed = world.listed.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|sprint| sprint.name().as_str())
            .collect::<Vec<_>>(),
        vec!["Planificado primero", "Activo después"]
    );
    assert!(
        listed
            .iter()
            .all(|sprint| matches!(sprint.state(), SprintState::Planned | SprintState::Active))
    );
}

#[then(expr = "no recibe el sprint cerrado")]
async fn closed_sprint_is_not_listed(world: &mut PlanningWorld) {
    let listed = world.listed.as_ref().unwrap().as_ref().unwrap();
    assert!(
        listed
            .iter()
            .all(|sprint| sprint.state() != SprintState::Closed)
    );
}

#[then(expr = "los eventos {string} y {string} no contienen {string}")]
async fn event_goal_is_not_retained(
    world: &mut PlanningWorld,
    created_name: String,
    edited_name: String,
    text: String,
) {
    let events = world.stored_events();
    for name in [created_name, edited_name] {
        let matching = event_named(&events, &name);
        assert_eq!(matching.len(), 1);
        assert!(!format!("{:?}", matching[0]).contains(&text));
    }
}
