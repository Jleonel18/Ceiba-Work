//! Step definitions of the scenarios of the issues module (E4-1).

use ceiba_issues::application::ports::IssueRepository;
use ceiba_issues::application::{
    ConfirmStatusRetirement, CreateIssue, CreateIssueCommand, CreatedIssue,
    ReleaseStatusRetirement, ReserveStatusRetirement, ReserveStatusRetirementError,
    ReservedRetirement,
};
use ceiba_issues::domain::{
    AccountId, Issue, IssueEvent, IssueId, IssueType, OrganizationId, ProjectId, StatusId,
    StatusRetirement,
};
use ceiba_kernel::Timestamp;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::support::{Group, Role, status};
use crate::{IssuesWorld, Rejection, project_id};

fn account(world: &mut IssuesWorld, username: &str) -> AccountId {
    let id = world.ids.fresh();
    *world
        .accounts
        .entry(username.to_owned())
        .or_insert_with(|| AccountId::new(id))
}

/// The organization the account works in.
fn organization_of(world: &IssuesWorld, account: AccountId) -> OrganizationId {
    world
        .elsewhere
        .get(&account)
        .copied()
        .unwrap_or(world.organization)
}

/// Every quoted text of a list such as `"A", "B" y "C"`, in order.
fn quoted(list: &str) -> Vec<String> {
    list.split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, text)| text.to_owned())
        .collect()
}

/// A text of a scenario, with its `\n` turned into line breaks.
fn unescape(text: &str) -> String {
    text.replace("\\n", "\n")
}

fn type_named(words: &str) -> IssueType {
    match words {
        "épica" => IssueType::Epic,
        "historia" => IssueType::Story,
        "tarea" => IssueType::Task,
        "error" => IssueType::Bug,
        "subtarea" => IssueType::Subtask,
        other => panic!("unknown issue type {other:?}"),
    }
}

fn group(words: &str) -> Group {
    match words {
        "por hacer" => Group::ToDo,
        "en curso" => Group::InProgress,
        "hecho" => Group::Done,
        other => panic!("unknown group {other:?}"),
    }
}

/// The stored issue with that key (`PC-1`), if there is one.
fn find_issue(world: &IssuesWorld, key: &str) -> Option<Issue> {
    let (project, number) = key
        .rsplit_once('-')
        .unwrap_or_else(|| panic!("not an issue key: {key:?}"));
    let number: u32 = number.parse().unwrap();
    world
        .issues
        .issues_of(project_id(world, project))
        .into_iter()
        .find(|issue| issue.number().get() == number)
}

fn issue(world: &IssuesWorld, key: &str) -> Issue {
    find_issue(world, key).unwrap_or_else(|| panic!("no issue {key:?}"))
}

/// The identifier of the issue with that key, or a new one when there is
/// none: an issue that does not exist.
fn issue_id(world: &IssuesWorld, key: &str) -> IssueId {
    find_issue(world, key).map_or_else(|| IssueId::new(world.ids.fresh()), |issue| issue.id())
}

async fn create_project(world: &mut IssuesWorld, username: &str, key: &str, prepared: bool) {
    let creator = account(world, username);
    let project = ceiba_issues::domain::ProjectId::new(world.ids.fresh());
    world.access.create(project, world.organization, key);
    world.access.grant(creator, project, Role::Admin);
    world.projects.insert(key.to_owned(), project);
    if prepared {
        // The statuses of the Scrum template, in Spanish (D37).
        world.workflows.prepare(
            project,
            vec![
                (status(&world.ids, "Por hacer"), Group::ToDo),
                (status(&world.ids, "En curso"), Group::InProgress),
                (status(&world.ids, "Hecho"), Group::Done),
            ],
        );
    }
}

async fn create_as(
    world: &IssuesWorld,
    actor: AccountId,
    key: &str,
    command: CreateIssueCommand,
) -> Result<CreatedIssue, Rejection> {
    let project = project_id(world, key);
    CreateIssue::new(
        &world.issues,
        &world.access,
        &world.workflows,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization_of(world, actor), project, command)
    .await
    .map_err(Rejection::from)
}

/// Reads what follows «con» in a creation: the title (or its length), and
/// optionally the parent or the description.
fn command(world: &IssuesWorld, issue_type: &str, rest: &str) -> CreateIssueCommand {
    let texts = quoted(rest);
    let title = match rest.strip_prefix("un título de ") {
        Some(length) => {
            let length: usize = length.trim_end_matches(" caracteres").parse().unwrap();
            "a".repeat(length)
        }
        None => texts[0].clone(),
    };
    let parent = rest
        .contains(" y como padre la tarea ")
        .then(|| issue_id(world, &texts[1]));
    let description = rest
        .contains(" y la descripción ")
        .then(|| unescape(&texts[1]));
    CreateIssueCommand {
        issue_type: type_named(issue_type),
        title,
        description,
        parent,
    }
}

async fn create(
    world: &mut IssuesWorld,
    username: &str,
    key: &str,
    issue_type: &str,
    rest: &str,
) -> Result<CreatedIssue, Rejection> {
    let actor = account(world, username);
    timed_read(world, rest);
    let command = command(world, issue_type, rest);
    create_as(world, actor, key, command).await
}

/// «… leyendo el flujo el "T1" y guardándola el "T2"»: the creation starts
/// at T1 and the read of the workflow answers at T2. «… empezando a leer el
/// flujo el "T1", recibiéndolo el "T2" y guardándola el "T3"»: it starts at
/// T1 and the read answers at T2, later than the barrier (D41).
fn timed_read(world: &IssuesWorld, rest: &str) {
    let texts = quoted(rest);
    let instant = |index: usize| Timestamp::parse_rfc3339(&texts[index]).unwrap();
    let timed =
        rest.contains(" leyendo el flujo el ") || rest.contains(" empezando a leer el flujo el ");
    if timed {
        world.clock.set(instant(1));
        world.workflows.answer_next_read_at(instant(2));
    }
}

fn published(world: &IssuesWorld, name: &str) -> Vec<IssueEvent> {
    world
        .events
        .published()
        .into_iter()
        .filter(|event| event.name() == name)
        .collect()
}

/// The `IssueCreated` event of the issue with that key.
fn created_event(world: &IssuesWorld, key: &str) -> IssueEvent {
    let issue = issue(world, key).id();
    let mut matching: Vec<IssueEvent> = published(world, "IssueCreated")
        .into_iter()
        .filter(|event| event.issue_id() == issue)
        .collect();
    assert_eq!(matching.len(), 1, "expected one IssueCreated of {key:?}");
    matching.remove(0)
}

// The project, its members and its workflow

#[given(expr = "que {string} creó el proyecto {string} con la plantilla Scrum en español")]
async fn created_project(world: &mut IssuesWorld, username: String, key: String) {
    create_project(world, &username, &key, true).await;
}

#[given(
    expr = "que {string} creó el proyecto {string} con la plantilla Scrum en español sin que se haya preparado todavía su flujo"
)]
async fn created_unprepared(world: &mut IssuesWorld, username: String, key: String) {
    create_project(world, &username, &key, false).await;
}

#[given(regex = r#"^que "([^"]+)" es (miembro|solo lectura) del proyecto "([^"]+)"$"#)]
async fn member_of(world: &mut IssuesWorld, username: String, role: String, key: String) {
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
async fn not_member(world: &mut IssuesWorld, username: String, _key: String) {
    account(world, &username);
}

#[given(expr = "que {string} es miembro de otra organización")]
async fn other_organization(world: &mut IssuesWorld, username: String) {
    let account = account(world, &username);
    let organization = OrganizationId::new(world.ids.fresh());
    world.elsewhere.insert(account, organization);
}

#[given(expr = "que {string} fue expulsado de la organización del proyecto {string}")]
async fn expelled(world: &mut IssuesWorld, username: String, _key: String) {
    let account = account(world, &username);
    world.access.expel(account);
}

#[given(expr = "que {string} cambió el papel de {string} en el proyecto {string} a solo lectura")]
async fn demoted(world: &mut IssuesWorld, _admin: String, username: String, key: String) {
    let account = account(world, &username);
    let project = project_id(world, &key);
    world.access.grant(account, project, Role::ReadOnly);
}

#[given(
    regex = r#"^que "([^"]+)" añadió al proyecto "([^"]+)" el estado "([^"]*)" en el grupo (por hacer|en curso|hecho)$"#
)]
async fn added_status(
    world: &mut IssuesWorld,
    _username: String,
    key: String,
    name: String,
    words: String,
) {
    let project = project_id(world, &key);
    world
        .workflows
        .add(project, status(&world.ids, &name), group(&words));
}

#[given(regex = r#"^que "([^"]+)" ordenó los estados del proyecto "([^"]+)" así: (.+)$"#)]
async fn reordered(world: &mut IssuesWorld, _username: String, key: String, list: String) {
    let project = project_id(world, &key);
    world.workflows.reorder(project, &quoted(&list));
}

#[given(expr = "que el reloj marca {string}")]
async fn clock_at(world: &mut IssuesWorld, instant: String) {
    world.clock.set(Timestamp::parse_rfc3339(&instant).unwrap());
}

#[given(expr = "que el próximo identificador generado es {string}")]
async fn next_id(world: &mut IssuesWorld, id: String) {
    world.ids.queue(id.parse().unwrap());
}

// Creating issues

#[given(
    regex = r#"^que "([^"]+)" creó en el proyecto "([^"]+)" una tarea de tipo (\S+) con (.+)$"#
)]
async fn created_issue(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    issue_type: String,
    rest: String,
) {
    create(world, &username, &key, &issue_type, &rest)
        .await
        .unwrap();
}

#[given(
    regex = r#"^que "([^"]+)" intentó crear en el proyecto "([^"]+)" una tarea de tipo (\S+) con (.+)$"#
)]
async fn tried_to_create(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    issue_type: String,
    rest: String,
) {
    let result = create(world, &username, &key, &issue_type, &rest).await;
    assert!(result.is_err(), "the creation was accepted: {result:?}");
}

#[when(regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" una tarea de tipo (\S+) con (.+)$"#)]
async fn creates(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    issue_type: String,
    rest: String,
) {
    let result = create(world, &username, &key, &issue_type, &rest).await;
    world.created = Some(result);
}

#[when(expr = "{string} y {string} crean a la vez una tarea en el proyecto {string}")]
async fn create_at_once(world: &mut IssuesWorld, one: String, other: String, key: String) {
    let one = account(world, &one);
    let other = account(world, &other);
    let command = |title: &str| CreateIssueCommand {
        issue_type: IssueType::Task,
        title: title.to_owned(),
        description: None,
        parent: None,
    };
    // Both are on their way before either is stored.
    let (first, second) = futures::join!(
        create_as(world, one, &key, command("Publicar la aplicación")),
        create_as(world, other, &key, command("Escribir la guía")),
    );
    world.simultaneous = vec![first, second];
}

// The issues

#[then(
    regex = r#"^existe en el proyecto "([^"]+)" la tarea "([^"]+)" de tipo (\S+) con el título "([^"]*)"$"#
)]
async fn exists(
    world: &mut IssuesWorld,
    project: String,
    key: String,
    words: String,
    title: String,
) {
    assert!(key.starts_with(&format!("{project}-")));
    let issue = issue(world, &key);
    assert_eq!(issue.issue_type(), type_named(&words));
    assert_eq!(issue.title().as_str(), title);
}

#[then(expr = "existe en el proyecto {string} la tarea {string} con un título de {int} caracteres")]
async fn exists_with_length(world: &mut IssuesWorld, project: String, key: String, length: usize) {
    assert!(key.starts_with(&format!("{project}-")));
    assert_eq!(issue(world, &key).title().as_str().chars().count(), length);
}

#[then(expr = "la tarea {string} no tiene padre")]
async fn no_parent(world: &mut IssuesWorld, key: String) {
    assert_eq!(issue(world, &key).parent_id(), None);
}

#[then(expr = "la tarea {string} tiene como padre la tarea {string}")]
async fn has_parent(world: &mut IssuesWorld, key: String, parent: String) {
    assert_eq!(
        issue(world, &key).parent_id(),
        Some(issue(world, &parent).id())
    );
}

#[then(expr = "la tarea {string} fue informada por {string}")]
async fn reported_by(world: &mut IssuesWorld, key: String, username: String) {
    assert_eq!(issue(world, &key).reporter_id(), world.accounts[&username]);
}

#[then(expr = "la tarea {string} se creó y se actualizó por última vez el {string}")]
async fn created_at(world: &mut IssuesWorld, key: String, instant: String) {
    let instant = Timestamp::parse_rfc3339(&instant).unwrap();
    let issue = issue(world, &key);
    assert_eq!(issue.created_at(), instant);
    assert_eq!(issue.updated_at(), instant);
}

#[then(expr = "la tarea {string} está en la revisión {int}")]
async fn at_revision(world: &mut IssuesWorld, key: String, revision: u64) {
    assert_eq!(issue(world, &key).revision(), revision);
}

#[then(expr = "la tarea {string} tiene el identificador {string}")]
async fn has_id(world: &mut IssuesWorld, key: String, id: String) {
    assert_eq!(issue(world, &key).id().as_id(), id.parse().unwrap());
}

#[then(expr = "la tarea {string} no tiene descripción")]
async fn no_description(world: &mut IssuesWorld, key: String) {
    assert_eq!(issue(world, &key).description(), None);
}

#[then(expr = "la tarea {string} tiene la descripción {string}")]
async fn has_description(world: &mut IssuesWorld, key: String, description: String) {
    assert_eq!(
        issue(world, &key).description(),
        Some(unescape(&description).as_str())
    );
}

#[then(expr = "la tarea {string} está en el estado {string}")]
async fn in_status(world: &mut IssuesWorld, key: String, name: String) {
    let issue = issue(world, &key);
    let IssueEvent::IssueCreated {
        status_id,
        status_name,
        ..
    } = created_event(world, &key);
    // The status of the workflow with that name, not just what the event
    // says. Until E4-3 an issue stays in the status it started in.
    let expected = world
        .workflows
        .status_named(issue.project_id(), &name)
        .unwrap_or_else(|| panic!("the workflow has no status {name:?}"));
    assert_eq!(issue.status_id(), expected);
    assert_eq!(status_id, expected);
    assert_eq!(status_name, name);
}

#[then(expr = "el proyecto {string} tiene estas tareas:")]
async fn has_issues(world: &mut IssuesWorld, key: String, step: &Step) {
    let table = step.table.as_ref().expect("a table");
    let expected: Vec<(String, IssueType, String)> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| (row[0].clone(), type_named(&row[1]), row[2].clone()))
        .collect();
    let actual: Vec<(String, IssueType, String)> = world
        .issues
        .issues_of(project_id(world, &key))
        .iter()
        .map(|issue| {
            (
                format!("{key}-{}", issue.number()),
                issue.issue_type(),
                issue.title().as_str().to_owned(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
}

#[then(expr = "el proyecto {string} tiene las tareas {string} y {string}")]
async fn has_keys(world: &mut IssuesWorld, key: String, one: String, other: String) {
    let keys: Vec<String> = world
        .issues
        .issues_of(project_id(world, &key))
        .iter()
        .map(|issue| format!("{key}-{}", issue.number()))
        .collect();
    assert_eq!(keys, [one, other]);
}

#[then(expr = "el proyecto {string} no tiene ninguna tarea")]
async fn no_issues(world: &mut IssuesWorld, key: String) {
    let issues = world.issues.issues_of(project_id(world, &key));
    assert!(issues.is_empty(), "{issues:?}");
}

// Outcomes

#[then(regex = r"^la operación se rechaza porque (.+)$")]
async fn rejected(world: &mut IssuesWorld, reason: String) {
    match world.created.as_ref().expect("no operation was attempted") {
        Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
        Ok(created) => panic!("the issue {} was created; expected: {reason}", created.key),
    }
}

#[then(expr = "las dos operaciones se guardan")]
async fn both_saved(world: &mut IssuesWorld) {
    assert_eq!(world.simultaneous.len(), 2);
    assert!(
        world.simultaneous.iter().all(Result::is_ok),
        "{:?}",
        world.simultaneous
    );
}

// Events

#[then(
    expr = "se emite el evento {string} del proyecto {string} por {string} para la tarea {string}"
)]
async fn event_for(
    world: &mut IssuesWorld,
    name: String,
    key: String,
    username: String,
    issue_key: String,
) {
    assert_eq!(name, "IssueCreated");
    let event = created_event(world, &issue_key);
    let issue = issue(world, &issue_key);
    assert_eq!(event.project_id(), project_id(world, &key));
    assert_eq!(event.actor(), world.accounts[&username]);
    let IssueEvent::IssueCreated {
        organization_id,
        number,
        key: event_key,
        issue_type,
        title,
        ..
    } = event;
    assert_eq!(organization_id, world.organization);
    assert_eq!(number, issue.number());
    assert_eq!(event_key.to_string(), issue_key);
    assert_eq!(issue_type, issue.issue_type());
    assert_eq!(&title, issue.title());
}

#[then(expr = "el evento {string} lleva el momento {string}")]
async fn event_instant(world: &mut IssuesWorld, name: String, instant: String) {
    let events = published(world, &name);
    assert_eq!(events.len(), 1, "expected exactly one {name:?} event");
    assert_eq!(
        events[0].occurred_at(),
        Timestamp::parse_rfc3339(&instant).unwrap()
    );
}

#[then(
    regex = r#"^el evento "IssueCreated" de la tarea "([^"]+)" lleva el tipo (\S+), el título "([^"]*)", el estado "([^"]*)" y como padre la tarea "([^"]+)"$"#
)]
async fn event_carries(
    world: &mut IssuesWorld,
    key: String,
    words: String,
    title: String,
    status: String,
    parent: String,
) {
    let IssueEvent::IssueCreated {
        issue_type: event_type,
        title: event_title,
        status_name,
        parent_id,
        ..
    } = created_event(world, &key);
    assert_eq!(event_type, type_named(&words));
    assert_eq!(event_title.as_str(), title);
    assert_eq!(status_name, status);
    assert_eq!(parent_id, Some(issue(world, &parent).id()));
}

#[then(expr = "no se emite el evento {string}")]
async fn no_event(world: &mut IssuesWorld, name: String) {
    let events = published(world, &name);
    assert!(events.is_empty(), "{events:?}");
    assert!(
        world
            .issues
            .stored_events()
            .iter()
            .all(|event| event.name() != name)
    );
}

// Retiring statuses (D41)

fn status_of(world: &IssuesWorld, name: &str, key: &str) -> (ProjectId, StatusId) {
    let project = project_id(world, key);
    let status = world
        .workflows
        .status_named(project, name)
        .unwrap_or_else(|| panic!("no status {name:?} in {key:?}"));
    (project, status)
}

async fn reserve(
    world: &mut IssuesWorld,
    name: &str,
    key: &str,
) -> Result<ReservedRetirement, ReserveStatusRetirementError> {
    let (project, status) = status_of(world, name, key);
    let result = ReserveStatusRetirement::new(&world.issues, &world.clock, &world.ids)
        .execute(project, status)
        .await;
    if let Ok(reserved) = result {
        world.reservations.push(reserved);
    }
    result
}

async fn release(world: &IssuesWorld, name: &str, key: &str, reservation: ReservedRetirement) {
    let (project, status) = status_of(world, name, key);
    ReleaseStatusRetirement::new(&world.issues, &world.clock)
        .execute(project, status, reservation.reservation)
        .await
        .unwrap();
}

async fn confirm(world: &IssuesWorld, name: &str, key: &str) {
    let (project, status) = status_of(world, name, key);
    ConfirmStatusRetirement::new(&world.issues)
        .execute(project, status)
        .await
        .unwrap();
}

async fn mark(world: &IssuesWorld, name: &str, key: &str) -> Option<StatusRetirement> {
    let (project, status) = status_of(world, name, key);
    world.issues.find_retirement(project, status).await.unwrap()
}

fn last_reservation(world: &IssuesWorld) -> ReservedRetirement {
    *world
        .reservations
        .last()
        .expect("no reservation was granted")
}

fn reserve_rejection(words: &str) -> ReserveStatusRetirementError {
    match words {
        "el estado tiene tareas" => ReserveStatusRetirementError::HasIssues,
        "el flujo cambió mientras tanto" => ReserveStatusRetirementError::Changed,
        other => panic!("unknown reason {other:?}"),
    }
}

#[given(
    regex = r#"^que se (?:reservó|volvió a reservar) el estado "([^"]+)" del proyecto "([^"]+)"$"#
)]
async fn reserved(world: &mut IssuesWorld, name: String, key: String) {
    reserve(world, &name, &key).await.unwrap();
}

#[when(expr = "se pide retirar el estado {string} del proyecto {string}")]
async fn asks_to_retire(world: &mut IssuesWorld, name: String, key: String) {
    world.reserved = Some(reserve(world, &name, &key).await);
}

#[given(expr = "que se liberó la reserva del estado {string} del proyecto {string}")]
#[when(expr = "se libera la reserva del estado {string} del proyecto {string}")]
async fn releases(world: &mut IssuesWorld, name: String, key: String) {
    release(world, &name, &key, last_reservation(world)).await;
}

#[when(expr = "se libera la primera reserva del estado {string} del proyecto {string}")]
async fn releases_first(world: &mut IssuesWorld, name: String, key: String) {
    let first = *world.reservations.first().expect("no reservation");
    release(world, &name, &key, first).await;
}

#[given(
    regex = r#"^que se recibió el evento "StatusRemoved" del estado "([^"]+)" del proyecto "([^"]+)"$"#
)]
#[when(
    regex = r#"^se recibe (?:otra vez )?el evento "StatusRemoved" del estado "([^"]+)" del proyecto "([^"]+)"$"#
)]
async fn status_removed(world: &mut IssuesWorld, name: String, key: String) {
    confirm(world, &name, &key).await;
}

#[when(expr = "el reloj marca {string}")]
async fn clock_now(world: &mut IssuesWorld, instant: String) {
    world.clock.set(Timestamp::parse_rfc3339(&instant).unwrap());
}

#[when(
    regex = r#"^se pide retirar el estado "([^"]+)" del proyecto "([^"]+)" a la vez que "([^"]+)" crea en él una tarea$"#
)]
async fn retire_and_create_at_once(
    world: &mut IssuesWorld,
    name: String,
    key: String,
    username: String,
) {
    let actor = account(world, &username);
    let (project, status) = status_of(world, &name, &key);
    let command = CreateIssueCommand {
        issue_type: IssueType::Task,
        title: "Publicar la aplicación".to_owned(),
        description: None,
        parent: None,
    };
    let retirement = ReserveStatusRetirement::new(&world.issues, &world.clock, &world.ids);
    // Both are on their way before either is stored.
    let (reserved, created) = futures::join!(
        retirement.execute(project, status),
        create_as(world, actor, &key, command),
    );
    world.reserved = Some(reserved);
    world.created = Some(created);
}

#[then(expr = "se concede la reserva del estado {string} del proyecto {string} hasta el {string}")]
async fn granted(world: &mut IssuesWorld, name: String, key: String, until: String) {
    let until = Timestamp::parse_rfc3339(&until).unwrap();
    let reserved = world
        .reserved
        .clone()
        .expect("no retirement was asked")
        .unwrap_or_else(|error| panic!("the reservation was refused: {error:?}"));
    assert_eq!(reserved.until, until);
    let held = mark(world, &name, &key)
        .await
        .and_then(|mark| mark.reservation());
    assert_eq!(
        held.map(|held| (held.id, held.until)),
        Some((reserved.reservation, until))
    );
}

#[then(expr = "es una reserva distinta de la anterior")]
async fn another_reservation(world: &mut IssuesWorld) {
    let count = world.reservations.len();
    assert!(count >= 2, "{:?}", world.reservations);
    assert_ne!(
        world.reservations[count - 1].reservation,
        world.reservations[count - 2].reservation
    );
}

#[then(regex = r"^la reserva se rechaza porque (.+)$")]
async fn reservation_refused(world: &mut IssuesWorld, reason: String) {
    match world.reserved.clone().expect("no retirement was asked") {
        Err(error) => assert_eq!(error, reserve_rejection(&reason)),
        Ok(reserved) => panic!("the status was reserved: {reserved:?}; expected: {reason}"),
    }
}

#[then(expr = "el estado {string} del proyecto {string} no está retirado")]
async fn not_retired(world: &mut IssuesWorld, name: String, key: String) {
    if let Some(mark) = mark(world, &name, &key).await {
        assert!(
            !mark.is_retired() && mark.reservation().is_none(),
            "{mark:?}"
        );
    }
}

#[then(expr = "el estado {string} del proyecto {string} sigue reservado hasta el {string}")]
async fn still_reserved(world: &mut IssuesWorld, name: String, key: String, until: String) {
    let held = mark(world, &name, &key)
        .await
        .and_then(|mark| mark.reservation());
    assert_eq!(
        held.map(|held| held.until),
        Some(Timestamp::parse_rfc3339(&until).unwrap())
    );
}

#[then(expr = "el estado {string} del proyecto {string} está retirado para siempre")]
async fn retired_for_good(world: &mut IssuesWorld, name: String, key: String) {
    let mark = mark(world, &name, &key)
        .await
        .expect("the status has no mark");
    assert!(mark.is_retired(), "{mark:?}");
    assert!(mark.reservation().is_none(), "{mark:?}");
}

#[then(expr = "solo una de las dos operaciones sale adelante")]
async fn only_one_wins(world: &mut IssuesWorld) {
    let reserved = world.reserved.as_ref().expect("no retirement").is_ok();
    let created = world.created.as_ref().expect("no creation").is_ok();
    assert!(
        reserved != created,
        "reserved: {reserved}, created: {created}"
    );
}

#[then(expr = "si la tarea se creó, la reserva se rechazó porque el estado tiene tareas")]
async fn if_created(world: &mut IssuesWorld) {
    if world.created.as_ref().is_some_and(Result::is_ok) {
        assert_eq!(
            world.reserved.clone().expect("no retirement").err(),
            Some(ReserveStatusRetirementError::HasIssues)
        );
    }
}

#[then(
    expr = "si la reserva se concedió, la creación se rechazó porque el flujo cambió mientras tanto"
)]
async fn if_reserved(world: &mut IssuesWorld) {
    if world.reserved.as_ref().is_some_and(Result::is_ok) {
        assert_eq!(
            world.created.clone().expect("no creation").err(),
            Some(Rejection::WorkflowChanged)
        );
    }
}
