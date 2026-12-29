//! Step definitions of the scenarios of the workflow module (E5-1, E5-5).

use ceiba_kernel::{Clock as _, IdGenerator, Language, Timestamp};
use ceiba_workflow::application::ports::{
    EventPublisher as _, Retirement, SaveOutcome, StatusRetirement as _, WorkflowRepository as _,
};
use ceiba_workflow::application::{
    ConfigureWorkflow, FindInitialStatus, PrepareProjectWorkflow, ProjectCreatedNotice,
    RemovalOutcome, ResumeStatusRemoval, ResumeStatusRemovalError, ViewWorkflow, WorkflowChange,
};
use ceiba_workflow::domain::{
    AccountId, BoardMode, Change, ColumnLayout, ProjectId, RetirementMark, StatusCategory,
    StatusId, WipLimit, Workflow, WorkflowEvent, WorkflowTemplate,
};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::support::{AfterRetiring, Asked, Role};
use crate::{Rejection, Stalled, WorkflowWorld, project_id};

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
    template: WorkflowTemplate,
    language: Option<Language>,
) {
    let creator = account(world, username);
    let project = ProjectId::new(world.ids.generate());
    world.access.create(project, world.organization);
    world.access.grant(creator, project, Role::Admin);
    let notice = ProjectCreatedNotice {
        project,
        organization: world.organization,
        template,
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
        &world.sprints,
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
    regex = r#"^que "([^"]+)" creó el proyecto "([^"]+)" con la plantilla (Scrum|Kanban|seguimiento de errores) en (español|inglés)$"#
)]
async fn created(
    world: &mut WorkflowWorld,
    username: String,
    key: String,
    template: String,
    language: String,
) {
    let template = match template.as_str() {
        "Scrum" => WorkflowTemplate::Scrum,
        "Kanban" => WorkflowTemplate::Kanban,
        _ => WorkflowTemplate::BugTracking,
    };
    let language = match language.as_str() {
        "español" => Language::Spanish,
        _ => Language::English,
    };
    create_project(world, &username, &key, template, Some(language)).await;
}

#[given(
    expr = "que {string} creó el proyecto {string} con la plantilla Scrum antes de que se guardara el idioma"
)]
async fn created_without_language(world: &mut WorkflowWorld, username: String, key: String) {
    create_project(world, &username, &key, WorkflowTemplate::Scrum, None).await;
}

#[given(regex = r#"^que "([^"]+)" es (admin|miembro|solo lectura) del proyecto "([^"]+)"$"#)]
async fn member_of(world: &mut WorkflowWorld, username: String, role: String, key: String) {
    let account = account(world, &username);
    let role = match role.as_str() {
        "admin" => Role::Admin,
        "miembro" => Role::Member,
        _ => Role::ReadOnly,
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
    // Every status, in order, in one column.
    let held: Vec<StatusId> = board
        .columns
        .iter()
        .flat_map(|column| column.statuses.clone())
        .collect();
    let all: Vec<StatusId> = workflow.statuses().iter().map(|one| one.id()).collect();
    assert_eq!(held, all);
    // Until someone configures the columns, there is one per status.
    let configured = world
        .events
        .published()
        .iter()
        .any(|event| event.name() == "BoardColumnsConfigured");
    if !configured {
        assert!(
            board
                .columns
                .iter()
                .all(|column| column.statuses.len() == 1),
            "{board:?}"
        );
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

#[given(regex = r#"^que "([^"]+)" quitó el estado "([^"]*)" del proyecto "([^"]+)"$"#)]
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
    regex = r#"^se emite el evento "(StatusRemoved|StatusRetirementCancelled|DefaultDoneStatusChanged)" del proyecto "([^"]+)" por "([^"]+)" para "([^"]*)"$"#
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
        | WorkflowEvent::StatusRetirementCancelled { name, .. }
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
        .skip(world.events_before)
        .filter(|event| {
            event.project_id() == project && !matches!(event, WorkflowEvent::WorkflowCreated { .. })
        })
        .collect();
    assert!(changes.is_empty(), "{changes:?}");
}

// Statuses with issues and their removal in three steps (D40, D42)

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

#[given(expr = "que issues tiene tareas en el estado {string} del proyecto {string}")]
async fn has_issues(world: &mut WorkflowWorld, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    let project = project_id(world, &key);
    world.issues.add_issue(project, status);
}

#[given(expr = "que issues ya no tiene tareas en el estado {string} del proyecto {string}")]
async fn no_longer_has_issues(world: &mut WorkflowWorld, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    let project = project_id(world, &key);
    world.issues.remove_issues(project, status);
}

#[given(
    expr = "que issues responde que la marca del estado {string} del proyecto {string} es antigua"
)]
async fn superseded(world: &mut WorkflowWorld, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    let project = project_id(world, &key);
    world.issues.supersede_next(project, status);
}

#[given(expr = "que la base de issues falla al retirar el estado {string} del proyecto {string}")]
async fn issues_fail(world: &mut WorkflowWorld, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    let project = project_id(world, &key);
    world.issues.fail_next(project, status);
}

#[given(
    expr = "que la base falla al guardar el flujo del proyecto {string} después de que issues retire el estado {string}"
)]
async fn save_fails_after_retiring(world: &mut WorkflowWorld, _key: String, _name: String) {
    world.issues.after_retiring(AfterRetiring::FailNextSave);
}

#[given(
    expr = "que otro admin cambia el flujo del proyecto {string} justo antes de que {string} marque el estado {string}"
)]
async fn changed_before_marking(
    world: &mut WorkflowWorld,
    key: String,
    _username: String,
    _name: String,
) {
    let project = project_id(world, &key);
    world.workflows.change_before_next_save(project);
}

#[given(
    expr = "que otro admin renombra el estado {string} del proyecto {string} a {string} justo después de que issues retire el estado {string}"
)]
async fn renamed_after_retiring(
    world: &mut WorkflowWorld,
    name: String,
    key: String,
    to: String,
    _retired: String,
) {
    let status = status_named(world, &key, &name).await;
    let project = project_id(world, &key);
    let actor = account(world, "otro admin");
    world.issues.after_retiring(AfterRetiring::Rename {
        project,
        status,
        to,
        actor,
    });
}

/// Saves the status as retiring, as the first step of a removal by
/// `username` does, and returns its mark: the process stops there.
async fn mark(world: &mut WorkflowWorld, username: &str, key: &str, name: &str) -> Stalled {
    let actor = account(world, username);
    let project = project_id(world, key);
    let status = status_named(world, key, name).await;
    let mut workflow = stored(world, key).await;
    let change = Change {
        event_id: world.ids.generate(),
        actor,
        now: world.clock.now(),
    };
    let event = workflow.begin_removal(status, change).unwrap();
    let saved = world
        .workflows
        .save(&workflow, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(saved, SaveOutcome::Saved);
    world.events.publish(event).await.unwrap();
    let mark = workflow.status(status).unwrap().retiring().unwrap();
    world.removing = Some((project, status, name.to_owned()));
    Stalled {
        actor,
        project,
        status,
        mark,
    }
}

#[given(
    regex = r#"^que el proceso de "([^"]+)" se detuvo después de marcar (?:otra vez )?el estado "([^"]*)" del proyecto "([^"]+)"$"#
)]
async fn stalled_after_marking(
    world: &mut WorkflowWorld,
    username: String,
    name: String,
    key: String,
) {
    let stalled = mark(world, &username, &key, &name).await;
    world.stalled = Some(stalled);
}

#[given(
    regex = r#"^que el proceso de "([^"]+)" se (?:detiene|detuvo) después de que issues retire el estado "([^"]*)" del proyecto "([^"]+)"$"#
)]
async fn stalled_after_retiring(
    world: &mut WorkflowWorld,
    username: String,
    name: String,
    key: String,
) {
    let stalled = mark(world, &username, &key, &name).await;
    let answer = world
        .issues
        .retire(stalled.project, stalled.status, stalled.mark)
        .await
        .unwrap();
    assert_eq!(answer, Retirement::Retired);
    world.stalled = Some(stalled);
}

/// Steps 2 to 4 of a removal, answered as `ConfigureWorkflow` answers them.
async fn resume(world: &WorkflowWorld, stalled: Stalled) -> Result<Workflow, Rejection> {
    let outcome = ResumeStatusRemoval::new(
        &world.workflows,
        &world.issues,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(stalled.actor, stalled.project, stalled.status, stalled.mark)
    .await;
    match outcome {
        Ok(RemovalOutcome::Removed(workflow)) => Ok(workflow),
        Ok(RemovalOutcome::NotRetiring(workflow)) if workflow.status(stalled.status).is_none() => {
            Ok(workflow)
        }
        Ok(RemovalOutcome::HadIssues) => Err(Rejection::StatusHasIssues),
        Ok(RemovalOutcome::NotRetiring(_) | RemovalOutcome::Superseded) => Err(Rejection::Changed),
        Err(ResumeStatusRemovalError::Changed) => Err(Rejection::Changed),
        Err(ResumeStatusRemovalError::NotPrepared) => Err(Rejection::NotPrepared),
        Err(ResumeStatusRemovalError::Storage(_)) => Err(Rejection::Storage),
    }
}

#[when(regex = r#"^el proceso de "[^"]+" despierta y termina de quitar el estado$"#)]
async fn wakes_up(world: &mut WorkflowWorld) {
    let stalled = world.stalled.expect("no process stopped");
    world.changed = Some(resume(world, stalled).await);
}

#[given(
    regex = r#"^que "([^"]+)" vuelve a quitar el estado "([^"]*)" del proyecto "([^"]+)" desde otra pestaña$"#
)]
async fn removes_again(world: &mut WorkflowWorld, username: String, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    let change = WorkflowChange::RemoveStatus { status };
    let outcome = configure(world, &username, &key, change).await;
    assert!(outcome.is_ok(), "{outcome:?}");
}

/// The `StatusRetiring` events of the status, in order.
fn retiring_events(world: &WorkflowWorld, project: ProjectId, status: StatusId) -> Vec<Stalled> {
    world
        .events
        .published()
        .into_iter()
        .filter_map(|event| match event {
            WorkflowEvent::StatusRetiring {
                project_id,
                status_id,
                mark,
                account_id,
                ..
            } if project_id == project && status_id == status => Some(Stalled {
                actor: account_id,
                project,
                status,
                mark,
            }),
            _ => None,
        })
        .collect()
}

#[when(
    regex = r#"^se entrega (otra vez |el primer )?(?:el )?evento "StatusRetiring" del estado "([^"]*)" del proyecto "([^"]+)"$"#
)]
async fn delivers_retiring(world: &mut WorkflowWorld, which: String, name: String, key: String) {
    let project = project_id(world, &key);
    let status = world.removing.as_ref().map(|removing| removing.1);
    let status = match status {
        Some(status) => status,
        None => status_named(world, &key, &name).await,
    };
    let events = retiring_events(world, project, status);
    let event = if which == "el primer " {
        events.first()
    } else {
        events.last()
    }
    .copied()
    .expect("no StatusRetiring event");
    // The reaction `workflow.status-retirement`, as the composition root
    // registers it (D42).
    let outcome = ResumeStatusRemoval::new(
        &world.workflows,
        &world.issues,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(event.actor, event.project, event.status, event.mark)
    .await;
    world.reaction = Some(outcome);
}

#[then(expr = "la reacción falla por la base")]
async fn reaction_failed(world: &mut WorkflowWorld) {
    let outcome = world.reaction.as_ref().expect("no event was delivered");
    assert!(
        matches!(outcome, Err(ResumeStatusRemovalError::Storage(_))),
        "{outcome:?}"
    );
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

/// The requests to retire the status the scenario removes.
fn asked_for(world: &WorkflowWorld, name: &str, key: &str) -> Vec<Asked> {
    let (project, status, removed) = world.removing.clone().expect("no status was removed");
    assert_eq!((removed.as_str(), project), (name, project_id(world, key)));
    world
        .issues
        .asked()
        .into_iter()
        .filter(|asked| asked.project == project && asked.status == status)
        .collect()
}

#[then(expr = "se pidió a issues retirar el estado {string} del proyecto {string}")]
async fn asked_to_retire(world: &mut WorkflowWorld, name: String, key: String) {
    assert!(!asked_for(world, &name, &key).is_empty());
}

#[then(
    expr = "se pidió a issues retirar el estado {string} del proyecto {string} con la revisión de su marca"
)]
async fn asked_with_mark(world: &mut WorkflowWorld, name: String, key: String) {
    let (project, status, _) = world.removing.clone().expect("no status was removed");
    let marks: Vec<RetirementMark> = retiring_events(world, project, status)
        .iter()
        .map(|event| event.mark)
        .collect();
    assert_eq!(marks.len(), 1, "{marks:?}");
    let asked = asked_for(world, &name, &key);
    assert!(!asked.is_empty());
    assert!(
        asked.iter().all(|asked| asked.mark == marks[0]),
        "{asked:?}"
    );
}

#[then(
    expr = "cuando se pidió a issues, el flujo guardado ya tenía el estado {string} retirándose"
)]
async fn retiring_when_asked(world: &mut WorkflowWorld, name: String) {
    let (_, _, removed) = world.removing.clone().expect("no status was removed");
    assert_eq!(removed, name);
    let asked = world.issues.asked();
    assert!(!asked.is_empty());
    assert!(
        asked.iter().all(|asked| asked.retiring_when_asked),
        "{asked:?}"
    );
}

#[then(expr = "no se pidió otra vez a issues retirar el estado {string}")]
async fn asked_once(world: &mut WorkflowWorld, name: String) {
    let (project, status, removed) = world.removing.clone().expect("no status was removed");
    assert_eq!(removed, name);
    let asked: Vec<Asked> = world
        .issues
        .asked()
        .into_iter()
        .filter(|asked| asked.project == project && asked.status == status)
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
}

#[then(expr = "no se pidió a issues retirar ningún estado")]
async fn nothing_asked(world: &mut WorkflowWorld) {
    let asked = world.issues.asked();
    assert!(asked.is_empty(), "{asked:?}");
}

#[then(regex = r#"^el estado "([^"]*)" del proyecto "([^"]+)" (no )?se está retirando$"#)]
async fn is_retiring(world: &mut WorkflowWorld, name: String, key: String, not: String) {
    let workflow = stored(world, &key).await;
    let status = workflow
        .statuses()
        .iter()
        .find(|status| status.name().as_str() == name)
        .unwrap_or_else(|| panic!("no status {name:?}"));
    assert_eq!(status.is_retiring(), not.is_empty(), "{status:?}");
}

#[given(expr = "que el estado inicial del proyecto {string} es {string}")]
#[then(expr = "el estado inicial del proyecto {string} es {string}")]
async fn initial_status(world: &mut WorkflowWorld, key: String, name: String) {
    let project = project_id(world, &key);
    let initial = FindInitialStatus::new(&world.workflows)
        .execute(project)
        .await
        .unwrap()
        .expect("a prepared workflow");
    assert_eq!(initial.name().as_str(), name);
}

#[then(expr = "ve el estado {string} retirándose")]
async fn sees_retiring(world: &mut WorkflowWorld, name: String) {
    let status = viewed(world)
        .statuses()
        .iter()
        .find(|status| status.name().as_str() == name)
        .unwrap_or_else(|| panic!("no status {name:?}"));
    assert!(status.is_retiring());
}

#[then(
    regex = r#"^se emiten, en este orden, los eventos "([^"]+)" y "([^"]+)" del proyecto "([^"]+)" por "([^"]+)" para "([^"]*)"$"#
)]
async fn events_in_order(
    world: &mut WorkflowWorld,
    first: String,
    second: String,
    key: String,
    username: String,
    name: String,
) {
    let project = project_id(world, &key);
    let actor = world.accounts[&username];
    let emitted: Vec<String> = world
        .events
        .published()
        .into_iter()
        .filter(|event| event.project_id() == project && event.actor() == actor)
        .filter(|event| status_name_of(event) == Some(name.as_str()))
        .map(|event| event.name().to_owned())
        .collect();
    assert_eq!(emitted, [first, second]);
}

fn status_name_of(event: &WorkflowEvent) -> Option<&str> {
    match event {
        WorkflowEvent::StatusRetiring { name, .. }
        | WorkflowEvent::StatusRetirementCancelled { name, .. }
        | WorkflowEvent::StatusRemoved { name, .. } => Some(name.as_str()),
        _ => None,
    }
}

#[then(expr = "se emite una sola vez el evento {string}")]
async fn emitted_once(world: &mut WorkflowWorld, name: String) {
    let count = world
        .events
        .published()
        .iter()
        .filter(|event| event.name() == name)
        .count();
    assert_eq!(count, 1);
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

#[given(
    expr = "que la reacción a «StatusRetiring» devuelve el estado {string} al flujo justo después de que {string} lo marque"
)]
async fn reaction_cancels_first(world: &mut WorkflowWorld, _name: String, username: String) {
    // The reaction runs on the server right after the mark is saved, before
    // the request reads the workflow again: as `workflow.status-retirement`
    // does, it asks issues for the mark (which has issues) and brings the
    // status back.
    let actor = account(world, &username);
    world.workflows.cancel_after_next_save(actor);
}

// The columns of the board (E5-5)

/// The layout of a table of columns: an empty name is no name, and quotes
/// keep the spaces at the sides. A third column, if any, is the limit.
async fn layout_of_table(world: &WorkflowWorld, key: &str, step: &Step) -> Vec<ColumnLayout> {
    let mut columns = Vec::new();
    for row in step.table.as_ref().expect("a table").rows.iter().skip(1) {
        let mut statuses = Vec::new();
        for name in row[1].split(',') {
            statuses.push(status_named(world, key, name.trim()).await);
        }
        let name = row[0].trim_matches('"');
        columns.push(ColumnLayout {
            name: (!name.is_empty()).then(|| name.to_owned()),
            statuses,
            wip_limit: limit_of_row(row),
        });
    }
    columns
}

/// The limit written in the third cell of a row of columns.
fn limit_of_row(row: &[String]) -> Option<u32> {
    let cell = row.get(2).filter(|cell| !cell.is_empty())?;
    Some(cell.parse().expect("a limit is a number"))
}

/// The columns as they are now.
async fn current_layout(world: &WorkflowWorld, key: &str) -> Vec<ColumnLayout> {
    let workflow = stored(world, key).await;
    workflow
        .board()
        .columns
        .into_iter()
        .zip(workflow.column_runs())
        .map(|(column, run)| ColumnLayout {
            name: run.name.as_ref().map(|name| name.as_str().to_owned()),
            statuses: column.statuses,
            wip_limit: run.wip_limit.map(WipLimit::get),
        })
        .collect()
}

/// The columns as they are, with the columns of `statuses` made into one.
async fn joined(
    world: &WorkflowWorld,
    key: &str,
    statuses: [&str; 2],
    name: &str,
) -> Vec<ColumnLayout> {
    let first = status_named(world, key, statuses[0]).await;
    let second = status_named(world, key, statuses[1]).await;
    let mut layout = current_layout(world, key).await;
    layout.retain(|column| column.statuses != [second]);
    for column in &mut layout {
        if column.statuses == [first] {
            column.statuses.push(second);
            column.name = Some(name.to_owned());
        }
    }
    layout
}

async fn configures(
    world: &mut WorkflowWorld,
    username: &str,
    key: &str,
    columns: Vec<ColumnLayout>,
) {
    let from = current_layout(world, key).await;
    configures_from(world, username, key, from, columns).await;
}

async fn configures_from(
    world: &mut WorkflowWorld,
    username: &str,
    key: &str,
    from: Vec<ColumnLayout>,
    columns: Vec<ColumnLayout>,
) {
    world.events_before = world.events.published().len();
    let change = WorkflowChange::ConfigureColumns { from, columns };
    world.changed = Some(configure(world, username, key, change).await);
}

#[given(regex = r#"^que "([^"]+)" configuró así las columnas del proyecto "([^"]+)":$"#)]
async fn had_configured(world: &mut WorkflowWorld, username: String, key: String, step: &Step) {
    let from = current_layout(world, &key).await;
    let columns = layout_of_table(world, &key, step).await;
    let change = WorkflowChange::ConfigureColumns { from, columns };
    configure(world, &username, &key, change).await.unwrap();
    world.events_before = world.events.published().len();
}

#[when(
    regex = r#"^"([^"]+)" quita todos los límites del proyecto "([^"]+)" creyendo que el de "([^"]+)" es (\d+)$"#
)]
async fn removes_limits_from_a_stale_copy(
    world: &mut WorkflowWorld,
    username: String,
    key: String,
    name: String,
    believed: u32,
) {
    let mut from = current_layout(world, &key).await;
    let mut columns = from.clone();
    for column in &mut from {
        if column.name.as_deref() == Some(name.as_str()) {
            column.wip_limit = Some(believed);
        }
    }
    for column in &mut columns {
        column.wip_limit = None;
    }
    configures_from(world, &username, &key, from, columns).await;
}

#[when(regex = r#"^"([^"]+)" configura así las columnas del proyecto "([^"]+)":$"#)]
async fn configures_table(world: &mut WorkflowWorld, username: String, key: String, step: &Step) {
    let columns = layout_of_table(world, &key, step).await;
    configures(world, &username, &key, columns).await;
}

#[given(
    regex = r#"^que "([^"]+)" juntó en el proyecto "([^"]+)" los estados "([^"]+)" y "([^"]+)" en la columna "([^"]+)"$"#
)]
async fn had_joined(
    world: &mut WorkflowWorld,
    username: String,
    key: String,
    first: String,
    second: String,
    name: String,
) {
    let from = current_layout(world, &key).await;
    let columns = joined(world, &key, [&first, &second], &name).await;
    let change = WorkflowChange::ConfigureColumns { from, columns };
    configure(world, &username, &key, change).await.unwrap();
    world.events_before = world.events.published().len();
}

#[when(
    regex = r#"^"([^"]+)" separa todas las columnas del proyecto "([^"]+)" (viéndolas aún separadas|creyendo que "([^"]+)" se llama "([^"]+)")$"#
)]
async fn separates_from_a_stale_copy(
    world: &mut WorkflowWorld,
    username: String,
    key: String,
    _case: String,
    name: String,
    believed: String,
) {
    let current = current_layout(world, &key).await;
    let apart: Vec<ColumnLayout> = current
        .iter()
        .flat_map(|column| &column.statuses)
        .map(|status| ColumnLayout {
            name: None,
            statuses: vec![*status],
            wip_limit: None,
        })
        .collect();
    let mut from = if name.is_empty() {
        apart.clone()
    } else {
        current
    };
    for column in &mut from {
        if column.name.as_deref() == Some(name.as_str()) {
            column.name = Some(believed.clone());
        }
    }
    configures_from(world, &username, &key, from, apart).await;
}

#[when(
    regex = r#"^"([^"]+)" configura las columnas del proyecto "([^"]+)" juntando "([^"]+)" y "([^"]+)"$"#
)]
async fn joins(
    world: &mut WorkflowWorld,
    username: String,
    key: String,
    first: String,
    second: String,
) {
    let columns = joined(world, &key, [&first, &second], "Juntas").await;
    configures(world, &username, &key, columns).await;
}

#[when(
    regex = r#"^"([^"]+)" configura las columnas del proyecto "([^"]+)" (sin el estado "[^"]+"|con el estado "[^"]+" dos veces|con una columna vacía|como ya estaban)$"#
)]
async fn configures_wrongly(
    world: &mut WorkflowWorld,
    username: String,
    key: String,
    case: String,
) {
    let mut columns = current_layout(world, &key).await;
    let named = quoted(&case);
    if let Some(name) = named.first() {
        let status = status_named(world, &key, name).await;
        if case.starts_with("sin") {
            columns.retain(|column| column.statuses != [status]);
        } else {
            columns.push(ColumnLayout {
                name: None,
                statuses: vec![status],
                wip_limit: None,
            });
        }
    } else if case == "con una columna vacía" {
        columns.push(ColumnLayout {
            name: None,
            statuses: Vec::new(),
            wip_limit: None,
        });
    }
    configures(world, &username, &key, columns).await;
}

#[then(regex = r#"^el tablero del proyecto "([^"]+)" tiene estas columnas:$"#)]
async fn has_columns(world: &mut WorkflowWorld, key: String, step: &Step) {
    let workflow = stored(world, &key).await;
    let expected: Vec<(String, Vec<String>, Option<u32>)> = step
        .table
        .as_ref()
        .expect("a table")
        .rows
        .iter()
        .skip(1)
        .map(|row| {
            let statuses = row[1].split(',').map(|name| name.trim().to_owned());
            (row[0].clone(), statuses.collect(), limit_of_row(row))
        })
        .collect();
    let actual: Vec<(String, Vec<String>, Option<u32>)> = workflow
        .board()
        .columns
        .iter()
        .map(|column| {
            let statuses = column
                .statuses
                .iter()
                .map(|id| workflow.status(*id).unwrap().name().as_str().to_owned());
            let limit = column.wip_limit.map(WipLimit::get);
            (column.name.as_str().to_owned(), statuses.collect(), limit)
        })
        .collect();
    assert_eq!(actual, expected);
}

#[then(regex = r#"^los estados del proyecto "([^"]+)" están en este orden: (.+)$"#)]
async fn in_this_order(world: &mut WorkflowWorld, key: String, list: String) {
    assert_eq!(names(&stored(world, &key).await), quoted(&list));
}

#[then(
    regex = r#"^se emite el evento "BoardColumnsConfigured" del proyecto "([^"]+)" por "([^"]+)"$"#
)]
async fn columns_configured(world: &mut WorkflowWorld, key: String, username: String) {
    let event = event_by(world, "BoardColumnsConfigured", &key, &username);
    let WorkflowEvent::BoardColumnsConfigured { columns, .. } = event else {
        panic!("expected BoardColumnsConfigured: {event:?}");
    };
    let told: Vec<ColumnLayout> = columns
        .into_iter()
        .map(|column| ColumnLayout {
            name: column.name.map(|name| name.as_str().to_owned()),
            statuses: column.statuses,
            wip_limit: column.wip_limit.map(WipLimit::get),
        })
        .collect();
    assert_eq!(told, current_layout(world, &key).await);
}

#[given(expr = "que el estado {string} del proyecto {string} tiene tareas")]
async fn status_has_issues(world: &mut WorkflowWorld, name: String, key: String) {
    let status = status_named(world, &key, &name).await;
    let project = project_id(world, &key);
    world.issues.add_issue(project, status);
}

// The mode of the board (E5-3)

fn board_mode(words: &str) -> BoardMode {
    match words {
        "continuo" => BoardMode::Kanban,
        "por sprints" => BoardMode::Sprint,
        other => panic!("unknown board {other:?}"),
    }
}

#[given(expr = "que el proyecto {string} tiene un sprint activo")]
async fn has_active_sprint(world: &mut WorkflowWorld, key: String) {
    let project = project_id(world, &key);
    world.sprints.start(project);
}

#[when(regex = r#"^"([^"]+)" pasa el tablero del proyecto "([^"]+)" a (continuo|por sprints)$"#)]
async fn sets_board_mode(world: &mut WorkflowWorld, username: String, key: String, mode: String) {
    let change = WorkflowChange::SetBoardMode {
        mode: board_mode(&mode),
    };
    world.changed = Some(configure(world, &username, &key, change).await);
}

#[then(regex = r#"^el tablero del proyecto "([^"]+)" es (continuo|por sprints)$"#)]
async fn board_is(world: &mut WorkflowWorld, key: String, mode: String) {
    assert_eq!(stored(world, &key).await.board().mode, board_mode(&mode));
}

#[then(expr = "el flujo del proyecto {string} está en la revisión {int}")]
async fn workflow_revision(world: &mut WorkflowWorld, key: String, revision: u32) {
    assert_eq!(stored(world, &key).await.revision(), revision);
}

#[then(
    regex = r#"^se emite el evento "BoardModeChanged" del proyecto "([^"]+)" por "([^"]+)" a (continuo|por sprints)$"#
)]
async fn board_mode_changed(
    world: &mut WorkflowWorld,
    key: String,
    username: String,
    mode: String,
) {
    let event = event_by(world, "BoardModeChanged", &key, &username);
    let WorkflowEvent::BoardModeChanged {
        mode: event_mode, ..
    } = event
    else {
        panic!("expected BoardModeChanged: {event:?}");
    };
    assert_eq!(event_mode, board_mode(&mode));
}

#[then(expr = "no se pregunta por los sprints activos")]
async fn sprints_not_asked(world: &mut WorkflowWorld) {
    assert_eq!(world.sprints.asked(), []);
}

#[then(expr = "no se emite ningún {string}")]
async fn no_event_named(world: &mut WorkflowWorld, name: String) {
    let events = world.events.published();
    assert!(
        events.iter().all(|event| event.name() != name),
        "{events:?}"
    );
}
