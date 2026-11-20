//! Step definitions of the scenarios of the workflow module (E5-1).

use ceiba_kernel::{IdGenerator, Language, Timestamp};
use ceiba_workflow::application::ports::WorkflowRepository as _;
use ceiba_workflow::application::{
    ConfigureWorkflow, PrepareProjectWorkflow, ProjectCreatedNotice, ViewWorkflow, WorkflowChange,
};
use ceiba_workflow::domain::{
    AccountId, BoardMode, ProjectId, StatusCategory, StatusId, Workflow, WorkflowEvent,
    WorkflowTemplate,
};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::support::Role;
use crate::{Rejection, WorkflowWorld, project_id};

fn account(world: &mut WorkflowWorld, username: &str) -> AccountId {
    let id = world.ids.generate();
    *world
        .accounts
        .entry(username.to_owned())
        .or_insert_with(|| AccountId::new(id))
}

/// Every quoted text of a list such as `"A", "B" y "C"`, in order.
fn quoted(list: &str) -> Vec<String> {
    list.split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, text)| text.to_owned())
        .collect()
}

fn category(words: &str) -> StatusCategory {
    match words {
        "por hacer" => StatusCategory::ToDo,
        "en curso" => StatusCategory::InProgress,
        "hecho" => StatusCategory::Done,
        other => panic!("unknown group {other:?}"),
    }
}

/// The workflow as it is stored now.
async fn stored(world: &WorkflowWorld, key: &str) -> Workflow {
    use ceiba_workflow::application::ports::WorkflowRepository;
    world
        .workflows
        .find(project_id(world, key))
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("the project {key:?} has no workflow"))
}

/// The identifier of the status with that exact name, or a new one when the
/// workflow has none: a status that does not exist.
async fn status_named(world: &WorkflowWorld, key: &str, name: &str) -> StatusId {
    stored(world, key)
        .await
        .statuses()
        .iter()
        .find(|status| status.name().as_str() == name)
        .map_or_else(|| StatusId::new(world.ids.generate()), |status| status.id())
}

fn names(workflow: &Workflow) -> Vec<String> {
    workflow
        .statuses()
        .iter()
        .map(|status| status.name().as_str().to_owned())
        .collect()
}

async fn prepare(world: &WorkflowWorld, notice: ProjectCreatedNotice) {
    PrepareProjectWorkflow::new(&world.workflows, &world.events, &world.clock, &world.ids)
        .execute(notice)
        .await
        .unwrap();
}

async fn create_project(
    world: &mut WorkflowWorld,
    username: &str,
    key: &str,
    language: Option<Language>,
) {
    let creator = account(world, username);
    let project = ProjectId::new(world.ids.generate());
    world.access.create(project, world.organization);
    world.access.grant(creator, project, Role::Admin);
    let notice = ProjectCreatedNotice {
        project,
        organization: world.organization,
        template: WorkflowTemplate::Scrum,
        language,
        creator,
    };
    world.projects.insert(key.to_owned(), notice);
    prepare(world, notice).await;
}

async fn view(world: &mut WorkflowWorld, username: &str, key: &str) -> Result<Workflow, Rejection> {
    let actor = account(world, username);
    let project = project_id(world, key);
    ViewWorkflow::new(&world.workflows, &world.access)
        .execute(actor, world.organization, project)
        .await
        .map_err(Rejection::from)
}

async fn configure_as(
    world: &WorkflowWorld,
    actor: AccountId,
    project: ProjectId,
    change: WorkflowChange,
) -> Result<Workflow, Rejection> {
    ConfigureWorkflow::new(
        &world.workflows,
        &world.access,
        &world.issues,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, world.organization, project, change)
    .await
    .map_err(Rejection::from)
}

async fn configure(
    world: &mut WorkflowWorld,
    username: &str,
    key: &str,
    change: WorkflowChange,
) -> Result<Workflow, Rejection> {
    let actor = account(world, username);
    let project = project_id(world, key);
    configure_as(world, actor, project, change).await
}

fn only_event(world: &WorkflowWorld, name: &str) -> WorkflowEvent {
    let mut matching: Vec<WorkflowEvent> = world
        .events
        .published()
        .into_iter()
        .filter(|event| event.name() == name)
        .collect();
    assert_eq!(matching.len(), 1, "expected exactly one {name:?} event");
    matching.remove(0)
}

/// The event, checked to be about the project and by the actor.
fn event_by(world: &WorkflowWorld, name: &str, key: &str, username: &str) -> WorkflowEvent {
    let event = only_event(world, name);
    assert_eq!(event.project_id(), project_id(world, key));
    assert_eq!(event.actor(), world.accounts[username]);
    event
}

// The project and its members

#[given(
    regex = r#"^que "([^"]+)" creó el proyecto "([^"]+)" con la plantilla Scrum en (español|inglés)$"#
)]
async fn created(world: &mut WorkflowWorld, username: String, key: String, language: String) {
    let language = match language.as_str() {
        "español" => Language::Spanish,
        _ => Language::English,
    };
    create_project(world, &username, &key, Some(language)).await;
}

#[given(
    expr = "que {string} creó el proyecto {string} con la plantilla Scrum antes de que se guardara el idioma"
)]
async fn created_without_language(world: &mut WorkflowWorld, username: String, key: String) {
    create_project(world, &username, &key, None).await;
}

#[given(regex = r#"^que "([^"]+)" es (miembro|solo lectura) del proyecto "([^"]+)"$"#)]
async fn member_of(world: &mut WorkflowWorld, username: String, role: String, key: String) {
    let account = account(world, &username);
    let role = if role == "miembro" {
        Role::Member
    } else {
        Role::ReadOnly
    };
    let project = project_id(world, &key);
    world.access.grant(account, project, role);
}

#[given(expr = "que {string} no es miembro del proyecto {string}")]
async fn not_member(world: &mut WorkflowWorld, username: String, _key: String) {
    account(world, &username);
}

#[given(expr = "que el reloj marca {string}")]
async fn clock_at(world: &mut WorkflowWorld, instant: String) {
    world.clock.set(Timestamp::parse_rfc3339(&instant).unwrap());
}

#[when(expr = "se recibe otra vez el evento {string} del proyecto {string}")]
async fn project_created_again(world: &mut WorkflowWorld, _name: String, key: String) {
    let notice = world.projects[&key];
    prepare(world, notice).await;
}

// Seeing the workflow

#[when(expr = "{string} consulta el flujo del proyecto {string}")]
async fn views(world: &mut WorkflowWorld, username: String, key: String) {
    let result = view(world, &username, &key).await;
    world.viewed = Some(result);
}

fn viewed(world: &WorkflowWorld) -> &Workflow {
    match &world.viewed {
        Some(Ok(workflow)) => workflow,
        other => panic!("the workflow was not seen: {other:?}"),
    }
}

#[then(expr = "ve estos estados:")]
async fn sees_statuses(world: &mut WorkflowWorld, step: &Step) {
    let workflow = viewed(world).clone();
    let table = step.table.as_ref().expect("a table");
    let expected: Vec<(String, StatusCategory, bool)> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| (row[0].clone(), category(&row[1]), row[2] == "sí"))
        .collect();
    let actual: Vec<(String, StatusCategory, bool)> = workflow
        .statuses()
        .iter()
        .map(|status| {
            (
                status.name().as_str().to_owned(),
                status.category(),
                status.id() == workflow.default_done(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
}

#[then(expr = "ve {int} estados")]
async fn sees_count(world: &mut WorkflowWorld, count: usize) {
    assert_eq!(viewed(world).statuses().len(), count);
}

#[then(regex = r"^ve los estados (.+)$")]
async fn sees_names(world: &mut WorkflowWorld, list: String) {
    assert_eq!(names(viewed(world)), quoted(&list));
}

#[then(regex = r#"^el tablero del proyecto "([^"]+)" es por sprints con las columnas (.+)$"#)]
async fn sprint_board(world: &mut WorkflowWorld, key: String, list: String) {
    let board = stored(world, &key).await.board();
    assert_eq!(board.mode, BoardMode::Sprint);
    let columns: Vec<String> = board
        .columns
        .iter()
        .map(|column| column.name.as_str().to_owned())
        .collect();
    assert_eq!(columns, quoted(&list));
}

#[then(regex = r#"^el tablero del proyecto "([^"]+)" tiene las columnas (.+)$"#)]
async fn board_columns(world: &mut WorkflowWorld, key: String, list: String) {
    let workflow = stored(world, &key).await;
    let board = workflow.board();
    let columns: Vec<String> = board
        .columns
        .iter()
        .map(|column| column.name.as_str().to_owned())
        .collect();
    assert_eq!(columns, quoted(&list));
    // One column per status, holding that status.
    for (column, status) in board.columns.iter().zip(workflow.statuses()) {
        assert_eq!(column.statuses, [status.id()]);
    }
}

#[then(expr = "el flujo del proyecto {string} tiene {int} estados")]
async fn status_count(world: &mut WorkflowWorld, key: String, count: usize) {
    assert_eq!(stored(world, &key).await.statuses().len(), count);
}

#[then(expr = "el flujo del proyecto {string} tiene estos estados:")]
async fn has_statuses(world: &mut WorkflowWorld, key: String, step: &Step) {
    let workflow = stored(world, &key).await;
    let table = step.table.as_ref().expect("a table");
    let expected: Vec<(String, StatusCategory)> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| (row[0].clone(), category(&row[1])))
        .collect();
    let actual: Vec<(String, StatusCategory)> = workflow
        .statuses()
        .iter()
        .map(|status| (status.name().as_str().to_owned(), status.category()))
        .collect();
    assert_eq!(actual, expected);
}

#[then(regex = r#"^el flujo del proyecto "([^"]+)" tiene el estado "([^"]*)"$"#)]
async fn has_status(world: &mut WorkflowWorld, key: String, name: String) {
    assert!(
        names(&stored(world, &key).await).contains(&name),
        "no status {name:?}"
    );
}

#[then(
    regex = r#"^el flujo del proyecto "([^"]+)" tiene el estado "([^"]*)" en el grupo (por hacer|en curso|hecho)$"#
)]
async fn has_status_in(world: &mut WorkflowWorld, key: String, name: String, group: String) {
    let workflow = stored(world, &key).await;
    let status = workflow
        .statuses()
        .iter()
        .find(|status| status.name().as_str() == name)
        .unwrap_or_else(|| panic!("no status {name:?}"));
    assert_eq!(status.category(), category(&group));
}

#[then(expr = "el estado hecho por defecto del proyecto {string} es {string}")]
async fn default_done_is(world: &mut WorkflowWorld, key: String, name: String) {
    let workflow = stored(world, &key).await;
    let done = workflow.status(workflow.default_done()).unwrap();
    assert_eq!(done.name().as_str(), name);
}

// Changing the workflow

#[given(
    regex = r#"^que "([^"]+)" añadió al proyecto "([^"]+)" el estado "([^"]*)" en el grupo (por hacer|en curso|hecho)$"#
)]
async fn added(
    world: &mut WorkflowWorld,
    username: String,
    key: String,
    name: String,
    group: String,
) {
    let change = WorkflowChange::AddStatus {
        name,
        category: category(&group),
    };
    configure(world, &username, &key, change).await.unwrap();
}

#[when(
    regex = r#"^"([^"]+)" añade al proyecto "([^"]+)" el estado "([^"]*)" en el grupo (por hacer|en curso|hecho)$"#
)]
async fn adds(
    world: &mut WorkflowWorld,
    username: String,
    key: String,
    name: String,
    group: String,
) {
    let change = WorkflowChange::AddStatus {
        name,
        category: category(&group),
    };
    world.changed = Some(configure(world, &username, &key, change).await);
}

#[when(regex = r#"^"([^"]+)" renombra el estado "([^"]*)" del proyecto "([^"]+)" a "([^"]*)"$"#)]
async fn renames(
    world: &mut WorkflowWorld,
    username: String,
    from: String,
    key: String,
    to: String,
) {
    let status = status_named(world, &key, &from).await;
    let change = WorkflowChange::RenameStatus { status, name: to };
    world.changed = Some(configure(world, &username, &key, change).await);
}

#[when(
    regex = r#"^"([^"]+)" pasa el estado "([^"]*)" del proyecto "([^"]+)" al grupo (por hacer|en curso|hecho)$"#
)]
async fn regroups(
    world: &mut WorkflowWorld,
    username: String,
    name: String,
    key: String,
    group: String,
) {
    let status = status_named(world, &key, &name).await;
    let change = WorkflowChange::ChangeCategory {
        status,
        category: category(&group),
    };
    world.changed = Some(configure(world, &username, &key, change).await);
}

#[given(regex = r#"^que "([^"]+)" ordenó los estados del proyecto "([^"]+)" así: (.+)$"#)]
#[when(regex = r#"^"([^"]+)" ordena los estados del proyecto "([^"]+)" así: (.+)$"#)]
async fn reorders(world: &mut WorkflowWorld, username: String, key: String, list: String) {
    let mut order = Vec::new();
    for name in quoted(&list) {
        order.push(status_named(world, &key, &name).await);
    }
    let change = WorkflowChange::Reorder { order };
    world.changed = Some(configure(world, &username, &key, change).await);
}

#[when(regex = r#"^"([^"]+)" quita el estado "([^"]*)" del proyecto "([^"]+)"$"#)]
async fn removes(world: &mut WorkflowWorld, username: String, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    world.removing = Some((project_id(world, &key), status, name));
    let change = WorkflowChange::RemoveStatus { status };
    world.changed = Some(configure(world, &username, &key, change).await);
}

#[when(
    regex = r#"^"([^"]+)" marca el estado "([^"]*)" del proyecto "([^"]+)" como hecho por defecto$"#
)]
async fn marks_default_done(
    world: &mut WorkflowWorld,
    username: String,
    name: String,
    key: String,
) {
    let status = status_named(world, &key, &name).await;
    let change = WorkflowChange::SetDefaultDone { status };
    world.changed = Some(configure(world, &username, &key, change).await);
}

#[when(expr = "{string} y otro admin cambian a la vez el flujo del proyecto {string}")]
async fn change_at_once(world: &mut WorkflowWorld, username: String, key: String) {
    let one = account(world, &username);
    let other = account(world, "otro admin");
    let project = project_id(world, &key);
    world.access.grant(other, project, Role::Admin);
    // Both read the workflow before either saves.
    let (first, second) = futures::join!(
        configure_as(
            world,
            one,
            project,
            WorkflowChange::AddStatus {
                name: "Uno".to_owned(),
                category: StatusCategory::InProgress,
            },
        ),
        configure_as(
            world,
            other,
            project,
            WorkflowChange::AddStatus {
                name: "Dos".to_owned(),
                category: StatusCategory::InProgress,
            },
        ),
    );
    world.simultaneous = vec![first, second];
}

// Outcomes

#[then(regex = r"^la operación se rechaza porque (.+)$")]
async fn rejected(world: &mut WorkflowWorld, reason: String) {
    let outcome = world
        .changed
        .as_ref()
        .or(world.viewed.as_ref())
        .expect("no operation was attempted");
    match outcome {
        Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
        Ok(_) => panic!("the operation was accepted; expected: {reason}"),
    }
}

#[then(expr = "una de las dos operaciones se guarda")]
async fn one_saved(world: &mut WorkflowWorld) {
    let saved = world
        .simultaneous
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(saved, 1, "{:?}", world.simultaneous);
}

#[then(expr = "la otra operación se rechaza porque el flujo cambió mientras tanto")]
async fn other_changed(world: &mut WorkflowWorld) {
    let refused: Vec<&Rejection> = world
        .simultaneous
        .iter()
        .filter_map(|result| result.as_ref().err())
        .collect();
    assert_eq!(refused, [&Rejection::Changed]);
}

// Events

#[then(
    regex = r#"^se emite el evento "StatusAdded" del proyecto "([^"]+)" por "([^"]+)" para "([^"]*)" en el grupo (por hacer|en curso|hecho)$"#
)]
async fn status_added(
    world: &mut WorkflowWorld,
    key: String,
    username: String,
    name: String,
    group: String,
) {
    let event = event_by(world, "StatusAdded", &key, &username);
    let WorkflowEvent::StatusAdded {
        name: event_name,
        category: event_category,
        status_id,
        ..
    } = event
    else {
        panic!("expected StatusAdded: {event:?}");
    };
    assert_eq!(event_name.as_str(), name);
    assert_eq!(event_category, category(&group));
    assert_eq!(status_id, status_named(world, &key, &name).await);
}

#[then(
    regex = r#"^se emite el evento "StatusRenamed" del proyecto "([^"]+)" por "([^"]+)" de "([^"]*)" a "([^"]*)"$"#
)]
async fn status_renamed(
    world: &mut WorkflowWorld,
    key: String,
    username: String,
    from: String,
    to: String,
) {
    let event = event_by(world, "StatusRenamed", &key, &username);
    let WorkflowEvent::StatusRenamed {
        from: event_from,
        to: event_to,
        ..
    } = event
    else {
        panic!("expected StatusRenamed: {event:?}");
    };
    assert_eq!(event_from.as_str(), from);
    assert_eq!(event_to.as_str(), to);
}

#[then(
    regex = r#"^se emite el evento "StatusCategoryChanged" del proyecto "([^"]+)" por "([^"]+)" para "([^"]*)" al grupo (por hacer|en curso|hecho)$"#
)]
async fn category_changed(
    world: &mut WorkflowWorld,
    key: String,
    username: String,
    name: String,
    group: String,
) {
    let event = event_by(world, "StatusCategoryChanged", &key, &username);
    let WorkflowEvent::StatusCategoryChanged {
        name: event_name,
        category: event_category,
        ..
    } = event
    else {
        panic!("expected StatusCategoryChanged: {event:?}");
    };
    assert_eq!(event_name.as_str(), name);
    assert_eq!(event_category, category(&group));
}

#[then(regex = r#"^se emite el evento "StatusesReordered" del proyecto "([^"]+)" por "([^"]+)"$"#)]
async fn reordered(world: &mut WorkflowWorld, key: String, username: String) {
    let event = event_by(world, "StatusesReordered", &key, &username);
    let WorkflowEvent::StatusesReordered { order, .. } = event else {
        panic!("expected StatusesReordered: {event:?}");
    };
    let workflow = stored(world, &key).await;
    let current: Vec<StatusId> = workflow
        .statuses()
        .iter()
        .map(|status| status.id())
        .collect();
    assert_eq!(order, current);
}

#[then(
    regex = r#"^se emite el evento "(StatusRemoved|DefaultDoneStatusChanged)" del proyecto "([^"]+)" por "([^"]+)" para "([^"]*)"$"#
)]
async fn status_event(
    world: &mut WorkflowWorld,
    name: String,
    key: String,
    username: String,
    status: String,
) {
    let event = event_by(world, &name, &key, &username);
    let event_name = match event {
        WorkflowEvent::StatusRemoved { name, .. }
        | WorkflowEvent::DefaultDoneStatusChanged { name, .. } => name,
        other => panic!("expected {name}: {other:?}"),
    };
    assert_eq!(event_name.as_str(), status);
}

#[then(expr = "el evento {string} lleva el momento {string}")]
async fn event_instant(world: &mut WorkflowWorld, name: String, instant: String) {
    let event = only_event(world, &name);
    assert_eq!(
        event.occurred_at(),
        Timestamp::parse_rfc3339(&instant).unwrap()
    );
}

#[then(expr = "no se emite ningún evento del flujo del proyecto {string}")]
async fn no_change_event(world: &mut WorkflowWorld, key: String) {
    let project = project_id(world, &key);
    let changes: Vec<WorkflowEvent> = world
        .events
        .published()
        .into_iter()
        .filter(|event| {
            event.project_id() == project && !matches!(event, WorkflowEvent::WorkflowCreated { .. })
        })
        .collect();
    assert!(changes.is_empty(), "{changes:?}");
}

// Statuses with issues (D40, D41)

#[given(
    regex = r#"^que "([^"]+)" creó en el proyecto "([^"]+)" una tarea de tipo \S+ con el título "[^"]*"$"#
)]
async fn created_issue(world: &mut WorkflowWorld, _username: String, key: String) {
    // A new issue starts in the first status of the to-do group (D40).
    let project = project_id(world, &key);
    let workflow = world.workflows.find(project).await.unwrap().unwrap();
    world
        .issues
        .add_issue(project, workflow.initial_status().id());
}

#[given(
    expr = "que issues tiene reservado el estado {string} del proyecto {string} por otra operación"
)]
async fn reserved_elsewhere(world: &mut WorkflowWorld, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    let project = project_id(world, &key);
    world.issues.reserved_by_someone_else(project, status);
}

#[given(
    expr = "que issues concede la reserva del estado {string} del proyecto {string} hasta el {string}"
)]
async fn grants_until(world: &mut WorkflowWorld, _name: String, _key: String, until: String) {
    world
        .issues
        .grant_next_until(Timestamp::parse_rfc3339(&until).unwrap());
}

#[given(expr = "que el reloj marca {string} al guardar")]
async fn clock_at_save(world: &mut WorkflowWorld, instant: String) {
    world.clock.set(Timestamp::parse_rfc3339(&instant).unwrap());
}

#[given(
    expr = "que otro admin cambia el flujo del proyecto {string} justo después de que {string} reserve el estado {string}"
)]
async fn changed_after_reserving(
    world: &mut WorkflowWorld,
    key: String,
    _username: String,
    _name: String,
) {
    let project = project_id(world, &key);
    world.issues.change_workflow_after_reserving(project);
}

#[given(
    expr = "que la transacción de guardar el flujo del proyecto {string} tardaría 31 segundos sin el límite"
)]
async fn save_too_slow(world: &mut WorkflowWorld, _key: String) {
    // The adapter rolls back a transaction that is not committed within its
    // limit of 10 seconds (D41); its own contract checks the limit.
    world
        .workflows
        .fail_next_save("the transaction went past its time limit");
}

#[given(expr = "que la base falla al guardar el flujo del proyecto {string}")]
async fn save_fails(world: &mut WorkflowWorld, _key: String) {
    world.workflows.fail_next_save("the database is down");
}

#[then(expr = "la operación falla por la base")]
async fn storage_failed(world: &mut WorkflowWorld) {
    let outcome = world.changed.as_ref().expect("no operation was attempted");
    assert_eq!(outcome.as_ref().err(), Some(&Rejection::Storage));
}

#[then(expr = "se pidió a issues retirar el estado {string} del proyecto {string}")]
async fn asked_to_retire(world: &mut WorkflowWorld, name: String, key: String) {
    let (project, status, removed) = world.removing.clone().expect("no status was removed");
    assert_eq!(
        (removed.as_str(), project),
        (name.as_str(), project_id(world, &key))
    );
    assert_eq!(world.issues.asked(), [(project, status)]);
}

#[then(expr = "no se pidió a issues retirar ningún estado")]
async fn nothing_asked(world: &mut WorkflowWorld) {
    let asked = world.issues.asked();
    assert!(asked.is_empty(), "{asked:?}");
}

#[then(expr = "no se liberó la reserva")]
async fn not_released(world: &mut WorkflowWorld) {
    assert_eq!(
        world.issues.granted().len(),
        1,
        "no reservation was granted"
    );
    let released = world.issues.released();
    assert!(released.is_empty(), "{released:?}");
}

#[then(expr = "se liberó la reserva del estado {string} del proyecto {string}")]
async fn released(world: &mut WorkflowWorld, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    let project = project_id(world, &key);
    let granted = world.issues.granted();
    assert_eq!(granted.len(), 1, "{granted:?}");
    assert_eq!(world.issues.released(), [(project, status, granted[0])]);
}

#[then(expr = "no se emite el evento {string}")]
async fn no_event(world: &mut WorkflowWorld, name: String) {
    let events: Vec<WorkflowEvent> = world
        .events
        .published()
        .into_iter()
        .filter(|event| event.name() == name)
        .collect();
    assert!(events.is_empty(), "{events:?}");
}
