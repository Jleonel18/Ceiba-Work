//! Step definitions of the scenarios of the issues module (E4-1).

use ceiba_issues::application::ports::IssueRepository;
use ceiba_issues::application::{
    CreateIssue, CreateIssueCommand, DeleteIssue, EditIssue, EditIssueCommand, KeyedIssue,
    ListIssues, RecordWriter, RetireStatus, SprintChoice, TransitionIssue, TransitionIssueCommand,
    VersionChoice,
};
use ceiba_issues::domain::{
    AccountId, Issue, IssueEvent, IssueField, IssueId, IssueType, OrganizationId, Placement,
    Priority, ProjectId, RetireAnswer, RetirementMark, StatusId, StatusRetirement,
};
use ceiba_kernel::Timestamp;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::support::{Group, Role, status};
use crate::{IssuesWorld, LastOperation, Rejection, project_id};

pub(crate) fn account(world: &mut IssuesWorld, username: &str) -> AccountId {
    let id = world.ids.fresh();
    *world
        .accounts
        .entry(username.to_owned())
        .or_insert_with(|| AccountId::new(id))
}

/// The organization the account works in.
pub(crate) fn organization_of(world: &IssuesWorld, account: AccountId) -> OrganizationId {
    world
        .elsewhere
        .get(&account)
        .copied()
        .unwrap_or(world.organization)
}

/// Every quoted text of a list such as `"A", "B" y "C"`, in order.
pub(crate) fn quoted(list: &str) -> Vec<String> {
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
pub(crate) fn find_issue(world: &IssuesWorld, key: &str) -> Option<Issue> {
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

pub(crate) fn issue(world: &IssuesWorld, key: &str) -> Issue {
    find_issue(world, key).unwrap_or_else(|| panic!("no issue {key:?}"))
}

/// The identifier of the issue with that key, or a new one when there is
/// none: an issue that does not exist.
pub(crate) fn issue_id(world: &IssuesWorld, key: &str) -> IssueId {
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
) -> Result<KeyedIssue, Rejection> {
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

pub(crate) async fn create(
    world: &mut IssuesWorld,
    username: &str,
    key: &str,
    issue_type: &str,
    rest: &str,
) -> Result<KeyedIssue, Rejection> {
    let actor = account(world, username);
    retire_while_reading(world, key, rest);
    let command = command(world, issue_type, rest);
    let result = create_as(world, actor, key, command).await;
    // The effects belong to this creation: if it ended before reading the
    // workflow, a later creation must not meet them.
    world.workflows.forget_read_effects();
    result
}

/// «… y, mientras lee el flujo, se retira el estado "S" con la marca N y el
/// reloj pasa a "T"»: the workflow module marks the status and the issues
/// module retires it while the read is under way, which still offers it,
/// and the creation reaches its save at T (D42).
fn retire_while_reading(world: &IssuesWorld, key: &str, rest: &str) {
    const RETIRING: &str = ", mientras lee el flujo, se retira el estado ";
    let Some((_, retiring)) = rest.split_once(RETIRING) else {
        return;
    };
    let texts = quoted(retiring);
    let mark: u32 = retiring
        .split(" con la marca ")
        .nth(1)
        .and_then(|after| after.split_whitespace().next())
        .unwrap()
        .parse()
        .unwrap();
    let (project, status) = status_of(world, &texts[0], key);
    world.workflows.retire_during_next_read(
        world.issues.clone(),
        project,
        status,
        RetirementMark::new(mark),
    );
    world
        .workflows
        .answer_next_read_at(Timestamp::parse_rfc3339(&texts[1]).unwrap());
}

pub(crate) fn published(world: &IssuesWorld, name: &str) -> Vec<IssueEvent> {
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

#[given(expr = "que {string} salió del proyecto {string}")]
async fn left(world: &mut IssuesWorld, username: String, key: String) {
    let account = account(world, &username);
    let project = project_id(world, &key);
    world.access.revoke(account, project);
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

#[when(
    regex = r#"^"([^"]+)" cambia el papel de "([^"]+)" en el proyecto "([^"]+)" a (miembro|solo lectura)$"#
)]
async fn changes_role(
    world: &mut IssuesWorld,
    _admin: String,
    username: String,
    key: String,
    role: String,
) {
    let account = account(world, &username);
    let project = project_id(world, &key);
    let role = if role == "miembro" {
        Role::Member
    } else {
        Role::ReadOnly
    };
    world.access.grant(account, project, role);
}

/// The race of D46: projects still let the account write when it was asked,
/// but the copy of the writers of issues already knows it may not.
#[given(
    expr = "que la copia de issues ya sabe que {string} no puede escribir en el proyecto {string}"
)]
async fn copy_knows_not_a_writer(world: &mut IssuesWorld, username: String, key: String) {
    let account = account(world, &username);
    let project = project_id(world, &key);
    world
        .issues
        .refresh_writer(project, account, &crate::support::AnswersNo)
        .await
        .unwrap();
}

/// The other half of the race of D46: projects lets the account write when
/// it is asked, and takes it away right after.
#[given(
    expr = "que {string} le quita a {string} el permiso de escribir en el proyecto {string} justo después de que se le pregunte"
)]
async fn demoted_right_after(
    world: &mut IssuesWorld,
    _admin: String,
    username: String,
    key: String,
) {
    let account = account(world, &username);
    let project = project_id(world, &key);
    world.access.demote_after_next_question(account, project);
}

#[when(expr = "issues registra lo que projects dice ahora de {string} en el proyecto {string}")]
async fn records_writer(world: &mut IssuesWorld, username: String, key: String) {
    let account = account(world, &username);
    let project = project_id(world, &key);
    RecordWriter::new(&world.issues, &world.access)
        .execute(project, account)
        .await
        .unwrap();
}

#[then(
    regex = r#"^la copia de issues sabe que "([^"]+)" (puede|no puede) escribir en el proyecto "([^"]+)"$"#
)]
async fn copy_says(world: &mut IssuesWorld, username: String, words: String, key: String) {
    let account = account(world, &username);
    let project = project_id(world, &key);
    assert_eq!(
        world.issues.writer(project, account),
        Some(words == "puede")
    );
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
    world.last = Some(LastOperation::Created);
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
    // The status of the workflow with that name, not just what an event
    // says.
    let expected = world
        .workflows
        .status_named(issue.project_id(), &name)
        .unwrap_or_else(|| panic!("the workflow has no status {name:?}"));
    assert_eq!(issue.status_id(), expected);
    // And the last event that put it in a status says the same: its move
    // (E4-3), or its creation if it never moved.
    let last_move = published(world, "IssueTransitioned")
        .into_iter()
        .rfind(|event| event.issue_id() == issue.id());
    let (status_id, status_name) = match last_move.unwrap_or_else(|| created_event(world, &key)) {
        IssueEvent::IssueTransitioned {
            to_status_id,
            to_status_name,
            ..
        } => (to_status_id, to_status_name),
        IssueEvent::IssueCreated {
            status_id,
            status_name,
            ..
        } => (status_id, status_name),
        other => panic!("not an event that puts an issue in a status: {other:?}"),
    };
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
    match world.last {
        Some(LastOperation::Listed) => {
            match world.listed.as_ref().expect("no issues were asked for") {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(issues) => panic!("{} issues were listed; expected: {reason}", issues.len()),
            }
        }
        Some(LastOperation::Edited) => {
            match world.edited.as_ref().expect("no edit was attempted") {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(edited) => panic!("the issue {} was edited; expected: {reason}", edited.key),
            }
        }
        Some(LastOperation::Deleted) => {
            match world.deleted.as_ref().expect("no deletion was attempted") {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(()) => panic!("the issue was deleted; expected: {reason}"),
            }
        }
        Some(LastOperation::Moved) => match world.moved.as_ref().expect("no move was attempted") {
            Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
            Ok(moved) => panic!("the issue {} was moved; expected: {reason}", moved.key),
        },
        Some(LastOperation::Commented) => {
            match world.commented.as_ref().expect("no comment was attempted") {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(_) => panic!("a comment was written; expected: {reason}"),
            }
        }
        Some(LastOperation::ListedComments) => {
            match world
                .listed_comments
                .as_ref()
                .expect("no comments were asked for")
            {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(comments) => panic!(
                    "{} comments were listed; expected: {reason}",
                    comments.len()
                ),
            }
        }
        Some(LastOperation::Attached) => {
            match world.attached.as_ref().expect("nothing was asked for") {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(_) => panic!("it was done; expected: {reason}"),
            }
        }
        Some(LastOperation::Watched) => {
            match world.watched.as_ref().expect("no watch was attempted") {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(()) => panic!("the issue was watched; expected: {reason}"),
            }
        }
        Some(LastOperation::Unwatched) => {
            match world.unwatched.as_ref().expect("no unwatch was attempted") {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(()) => panic!("the issue was unwatched; expected: {reason}"),
            }
        }
        Some(LastOperation::ListedWatchers) => {
            match world
                .listed_watchers
                .as_ref()
                .expect("no watchers were asked for")
            {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(watchers) => panic!(
                    "{} watchers were listed; expected: {reason}",
                    watchers.len()
                ),
            }
        }
        Some(LastOperation::ListedHistory) => {
            match world
                .listed_history
                .as_ref()
                .expect("no history was asked for")
            {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(page) => panic!(
                    "{} history events were listed; expected: {reason}",
                    page.events.len()
                ),
            }
        }
        Some(LastOperation::Bulk) => match world.bulk.as_ref().expect("no change was attempted") {
            Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
            Ok(outcome) => panic!("it was done: {outcome:?}; expected: {reason}"),
        },
        Some(LastOperation::Created) | None => {
            match world.created.as_ref().expect("no operation was attempted") {
                Err(rejection) => assert_eq!(rejection, &Rejection::from_words(&reason)),
                Ok(created) => {
                    panic!("the issue {} was created; expected: {reason}", created.key)
                }
            }
        }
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
    } = event
    else {
        panic!("a creation emits IssueCreated")
    };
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
    } = created_event(world, &key)
    else {
        panic!("a creation emits IssueCreated")
    };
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

// Retiring statuses (D42)

fn status_of(world: &IssuesWorld, name: &str, key: &str) -> (ProjectId, StatusId) {
    let project = project_id(world, key);
    let status = world
        .workflows
        .status_named(project, name)
        .unwrap_or_else(|| panic!("no status {name:?} in {key:?}"));
    (project, status)
}

async fn retire(world: &IssuesWorld, name: &str, key: &str, mark: u32) -> RetireAnswer {
    let (project, status) = status_of(world, name, key);
    RetireStatus::new(&world.issues)
        .execute(project, status, RetirementMark::new(mark))
        .await
        .unwrap()
}

async fn decision(world: &IssuesWorld, name: &str, key: &str) -> StatusRetirement {
    let (project, status) = status_of(world, name, key);
    world
        .issues
        .find_retirement(project, status)
        .await
        .unwrap()
        .expect("no decision about the status")
}

#[when(expr = "se pide retirar el estado {string} del proyecto {string} con la marca {int}")]
async fn asks_to_retire(world: &mut IssuesWorld, name: String, key: String, mark: u32) {
    world.retired = Some(Ok(retire(world, &name, &key, mark).await));
}

#[given(expr = "que se pidió retirar el estado {string} del proyecto {string} con la marca {int}")]
async fn asked_to_retire(world: &mut IssuesWorld, name: String, key: String, mark: u32) {
    retire(world, &name, &key, mark).await;
}

#[given(expr = "que se retiró el estado {string} del proyecto {string} con la marca {int}")]
async fn retired(world: &mut IssuesWorld, name: String, key: String, mark: u32) {
    assert_eq!(
        retire(world, &name, &key, mark).await,
        RetireAnswer::Retired
    );
}

#[given(expr = "que el estado inicial del proyecto {string} pasa a ser {string}")]
async fn initial_becomes(world: &mut IssuesWorld, key: String, name: String) {
    let project = project_id(world, &key);
    world.workflows.make_initial(project, &name);
}

#[when(
    regex = r#"^se pide retirar el estado "([^"]+)" del proyecto "([^"]+)" con la marca (\d+) a la vez que "([^"]+)" crea en él una tarea$"#
)]
async fn retire_and_create_at_once(
    world: &mut IssuesWorld,
    name: String,
    key: String,
    mark: u32,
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
    let retirement = RetireStatus::new(&world.issues);
    // Both are on their way before either is stored.
    let (retired, created) = futures::join!(
        retirement.execute(project, status, RetirementMark::new(mark)),
        create_as(world, actor, &key, command),
    );
    world.retired = Some(retired);
    world.created = Some(created);
    world.last = Some(LastOperation::Created);
}

fn answer(world: &IssuesWorld) -> RetireAnswer {
    world
        .retired
        .clone()
        .expect("no retirement was asked")
        .unwrap_or_else(|error| panic!("the retirement failed: {error:?}"))
}

#[then(expr = "el estado {string} del proyecto {string} queda retirado con la marca {int}")]
async fn stays_retired(world: &mut IssuesWorld, name: String, key: String, mark: u32) {
    assert_eq!(answer(world), RetireAnswer::Retired);
    let decision = decision(world, &name, &key).await;
    assert_eq!(decision.mark(), RetirementMark::new(mark));
    assert!(!decision.admits_issues(), "{decision:?}");
}

#[then(expr = "el estado {string} del proyecto {string} queda con tareas para la marca {int}")]
async fn stays_with_issues(world: &mut IssuesWorld, name: String, key: String, mark: u32) {
    let decision = decision(world, &name, &key).await;
    assert_eq!(decision.mark(), RetirementMark::new(mark));
    assert!(decision.admits_issues(), "{decision:?}");
}

#[then(regex = r"^la retirada se rechaza porque (.+)$")]
async fn retirement_refused(world: &mut IssuesWorld, reason: String) {
    let expected = match reason.as_str() {
        "el estado tiene tareas" => RetireAnswer::HasIssues,
        "la marca es antigua" => RetireAnswer::Superseded,
        other => panic!("unknown reason {other:?}"),
    };
    assert_eq!(answer(world), expected);
}

#[then(expr = "solo una de las dos operaciones sale adelante")]
async fn only_one_wins(world: &mut IssuesWorld) {
    if world.retired.is_none() {
        // A deletion and a creation of a child of the same issue (D48).
        let deleted = world.deleted.as_ref().expect("no deletion").is_ok();
        let created = world.created.as_ref().expect("no creation").is_ok();
        assert!(deleted != created, "deleted: {deleted}, created: {created}");
        return;
    }
    let retired = answer(world) == RetireAnswer::Retired;
    // The other operation is a creation (D42) or a move (D47).
    let other = if world.last == Some(LastOperation::Moved) {
        world.moved.as_ref().expect("no move")
    } else {
        world.created.as_ref().expect("no creation")
    };
    let saved = other.is_ok();
    assert!(retired != saved, "retired: {retired}, saved: {saved}");
}

#[then(expr = "si la tarea se creó, la retirada se rechazó porque el estado tiene tareas")]
async fn if_created(world: &mut IssuesWorld) {
    if world.created.as_ref().is_some_and(Result::is_ok) {
        assert_eq!(answer(world), RetireAnswer::HasIssues);
    }
}

#[then(
    expr = "si el estado se retiró, la creación se rechazó porque el flujo cambió mientras tanto"
)]
async fn if_retired(world: &mut IssuesWorld) {
    if answer(world) == RetireAnswer::Retired {
        assert_eq!(
            world.created.clone().expect("no creation").err(),
            Some(Rejection::WorkflowChanged)
        );
    }
}

// Listing the issues of a project (D43)

#[when(expr = "{string} consulta las tareas del proyecto {string}")]
async fn lists(world: &mut IssuesWorld, username: String, key: String) {
    let actor = account(world, &username);
    let project = project_id(world, &key);
    let listed = ListIssues::new(&world.issues, &world.access)
        .execute(actor, organization_of(world, actor), project)
        .await
        .map_err(Rejection::from);
    world.listed = Some(listed);
    world.last = Some(LastOperation::Listed);
}

fn listed(world: &IssuesWorld) -> &[KeyedIssue] {
    match world.listed.as_ref().expect("no issues were asked for") {
        Ok(issues) => issues,
        Err(rejection) => panic!("the issues were refused: {rejection:?}"),
    }
}

fn type_words(issue_type: IssueType) -> &'static str {
    match issue_type {
        IssueType::Epic => "épica",
        IssueType::Story => "historia",
        IssueType::Task => "tarea",
        IssueType::Bug => "error",
        IssueType::Subtask => "subtarea",
    }
}

#[then(expr = "ve estas tareas:")]
async fn sees_issues(world: &mut IssuesWorld, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let seen: Vec<Vec<String>> = listed(world)
        .iter()
        .map(|listed| {
            let status = world
                .workflows
                .name_of(listed.issue.project_id(), listed.issue.status_id())
                .unwrap_or_else(|| "?".to_owned());
            vec![
                listed.key.to_string(),
                type_words(listed.issue.issue_type()).to_owned(),
                listed.issue.title().as_str().to_owned(),
                status,
            ]
        })
        .collect();
    assert_eq!(seen, rows[1..].to_vec());
}

#[then(expr = "no ve ninguna tarea")]
async fn sees_no_issues(world: &mut IssuesWorld) {
    assert!(listed(world).is_empty());
}

// Editing issues (E4-2)

pub(crate) fn priority_named(words: &str) -> Priority {
    match words {
        "más baja" => Priority::Lowest,
        "baja" => Priority::Low,
        "media" => Priority::Medium,
        "alta" => Priority::High,
        "más alta" => Priority::Highest,
        other => panic!("unknown priority {other:?}"),
    }
}

/// The command that leaves the issue as it is, at `revision` (E4-2).
fn unchanged(world: &IssuesWorld, key: &str, revision: u64) -> EditIssueCommand {
    let issue = issue(world, key);
    EditIssueCommand {
        issue: issue.id(),
        expected_revision: revision,
        title: issue.title().as_str().to_owned(),
        description: issue.description().map(str::to_owned),
        parent: issue.parent_id(),
        assignee: issue.assignee_id(),
        priority: issue.priority(),
        points: issue.points().map(|points| points.get()),
        labels: issue
            .labels()
            .iter()
            .map(|label| label.to_string())
            .collect(),
        start_date: issue.start_date().map(|date| date.to_string()),
        due_date: issue.due_date().map(|date| date.to_string()),
        sprint: SprintChoice::Keep,
        version: VersionChoice::Keep,
        blocked_by: None,
    }
}

pub(crate) async fn edit_issue(
    world: &mut IssuesWorld,
    username: &str,
    key: &str,
    revision: u64,
    change: impl FnOnce(&mut EditIssueCommand),
) -> Result<KeyedIssue, Rejection> {
    let actor = account(world, username);
    let mut command = unchanged(world, key, revision);
    change(&mut command);
    let (project, _) = key
        .rsplit_once('-')
        .unwrap_or_else(|| panic!("not an issue key: {key:?}"));
    let project = project_id(world, project);
    EditIssue::new(
        &world.issues,
        &world.access,
        &world.sprints,
        &world.versions,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, world.organization, project, command)
    .await
    .map_err(Rejection::from)
}

pub(crate) async fn edit_and_keep(
    world: &mut IssuesWorld,
    username: &str,
    key: &str,
    revision: u64,
    change: impl FnOnce(&mut EditIssueCommand),
) {
    let result = edit_issue(world, username, key, revision, change).await;
    world.edited = Some(result);
    world.last = Some(LastOperation::Edited);
}

#[when(regex = r#"^"([^"]+)" edita la tarea "([^"]+)" así:$"#)]
async fn edits_with_fields(world: &mut IssuesWorld, username: String, key: String, step: &Step) {
    enum Field {
        Title(String),
        Priority(Priority),
        Points(u32),
        Parent(IssueId),
        Labels(Vec<String>),
        Start(String),
        Due(String),
    }
    let table = step.table.as_ref().expect("a table");
    let fields: Vec<Field> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| match row[0].as_str() {
            "título" => Field::Title(row[1].clone()),
            "prioridad" => Field::Priority(priority_named(&row[1])),
            "puntos" => Field::Points(row[1].parse().expect("points")),
            "épica" => Field::Parent(issue_id(world, &row[1])),
            "etiquetas" => Field::Labels(
                row[1]
                    .split(',')
                    .map(|label| label.trim().to_owned())
                    .collect(),
            ),
            "inicio" => Field::Start(row[1].clone()),
            "vencimiento" => Field::Due(row[1].clone()),
            other => panic!("unknown field {other:?}"),
        })
        .collect();
    let revision = issue(world, &key).revision();
    edit_and_keep(world, &username, &key, revision, |command| {
        for field in fields {
            match field {
                Field::Title(title) => command.title = title,
                Field::Priority(priority) => command.priority = Some(priority),
                Field::Points(points) => command.points = Some(points),
                Field::Parent(parent) => command.parent = Some(parent),
                Field::Labels(labels) => command.labels = labels,
                Field::Start(date) => command.start_date = Some(date),
                Field::Due(date) => command.due_date = Some(date),
            }
        }
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} y le asigna a {string}")]
async fn edits_assignee(world: &mut IssuesWorld, username: String, key: String, assignee: String) {
    let revision = issue(world, &key).revision();
    let assignee = account(world, &assignee);
    edit_and_keep(world, &username, &key, revision, |command| {
        command.assignee = Some(assignee)
    })
    .await;
}

#[given(expr = "que {string} asignó la tarea {string} a {string}")]
async fn assigned(world: &mut IssuesWorld, username: String, key: String, assignee: String) {
    edits_assignee(world, username, key, assignee).await;
    assert!(matches!(world.edited, Some(Ok(_))), "{:?}", world.edited);
}

#[when(expr = "{string} edita la tarea {string} y le pone {int} puntos")]
async fn edits_points(world: &mut IssuesWorld, username: String, key: String, points: u32) {
    let revision = issue(world, &key).revision();
    edit_and_keep(world, &username, &key, revision, |command| {
        command.points = Some(points)
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} y le pone la prioridad {string} y {int} puntos")]
async fn edits_priority_and_points(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    priority: String,
    points: u32,
) {
    let revision = issue(world, &key).revision();
    let priority = priority_named(&priority);
    edit_and_keep(world, &username, &key, revision, |command| {
        command.priority = Some(priority);
        command.points = Some(points);
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} con inicio {string} y vencimiento {string}")]
async fn edits_dates(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    start: String,
    due: String,
) {
    let revision = issue(world, &key).revision();
    edit_and_keep(world, &username, &key, revision, |command| {
        command.start_date = Some(start);
        command.due_date = Some(due);
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} con inicio {string}")]
async fn edits_start(world: &mut IssuesWorld, username: String, key: String, start: String) {
    let revision = issue(world, &key).revision();
    edit_and_keep(world, &username, &key, revision, |command| {
        command.start_date = Some(start)
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} y le pone la descripción {string}")]
async fn edits_description(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    description: String,
) {
    let revision = issue(world, &key).revision();
    edit_and_keep(world, &username, &key, revision, |command| {
        command.description = Some(description)
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} y le quita la descripción")]
async fn clears_description(world: &mut IssuesWorld, username: String, key: String) {
    let revision = issue(world, &key).revision();
    edit_and_keep(world, &username, &key, revision, |command| {
        command.description = None
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} sin cambiar nada")]
async fn edits_nothing(world: &mut IssuesWorld, username: String, key: String) {
    let revision = issue(world, &key).revision();
    edit_and_keep(world, &username, &key, revision, |_| {}).await;
}

#[when(regex = r#"^"([^"]+)" edita la tarea "([^"]+)" y le pone las etiquetas (.+)$"#)]
async fn edits_labels(world: &mut IssuesWorld, username: String, key: String, labels: String) {
    let revision = issue(world, &key).revision();
    let labels = quoted(&labels);
    edit_and_keep(world, &username, &key, revision, |command| {
        command.labels = labels
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} y le pone {int} etiquetas")]
async fn edits_many_labels(world: &mut IssuesWorld, username: String, key: String, count: usize) {
    let revision = issue(world, &key).revision();
    let labels: Vec<String> = (1..=count)
        .map(|index| format!("etiqueta{index}"))
        .collect();
    edit_and_keep(world, &username, &key, revision, |command| {
        command.labels = labels
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} y le pone una etiqueta de {int} caracteres")]
async fn edits_long_label(world: &mut IssuesWorld, username: String, key: String, length: usize) {
    let revision = issue(world, &key).revision();
    let label = "a".repeat(length);
    edit_and_keep(world, &username, &key, revision, |command| {
        command.labels = vec![label]
    })
    .await;
}

#[when(expr = "{string} edita la tarea {string} con la revisión {int} y el título {string}")]
async fn edits_with_revision(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    revision: u64,
    title: String,
) {
    edit_and_keep(world, &username, &key, revision, |command| {
        command.title = title
    })
    .await;
}

#[when(
    expr = "{string} edita en el proyecto {string} la tarea {string} con la revisión {int} y el título {string}"
)]
async fn edits_in_project(
    world: &mut IssuesWorld,
    username: String,
    project: String,
    key: String,
    revision: u64,
    title: String,
) {
    let actor = account(world, &username);
    let mut command = unchanged(world, &key, revision);
    command.title = title;
    let project = project_id(world, &project);
    let result = EditIssue::new(
        &world.issues,
        &world.access,
        &world.sprints,
        &world.versions,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, world.organization, project, command)
    .await
    .map_err(Rejection::from);
    world.edited = Some(result);
    world.last = Some(LastOperation::Edited);
}

#[then(expr = "la tarea {string} tiene el título {string}")]
async fn has_title(world: &mut IssuesWorld, key: String, title: String) {
    assert_eq!(issue(world, &key).title().as_str(), title);
}

#[then(expr = "la tarea {string} tiene prioridad {string}")]
async fn has_priority(world: &mut IssuesWorld, key: String, priority: String) {
    assert_eq!(
        issue(world, &key).priority(),
        Some(priority_named(&priority)),
        "{key}"
    );
}

#[then(expr = "la tarea {string} tiene {int} puntos")]
async fn has_points(world: &mut IssuesWorld, key: String, points: u32) {
    assert_eq!(
        issue(world, &key).points().map(|points| points.get()),
        Some(points)
    );
}

#[then(expr = "la tarea {string} no tiene puntos")]
async fn has_no_points(world: &mut IssuesWorld, key: String) {
    assert_eq!(issue(world, &key).points(), None);
}

#[then(expr = "la tarea {string} está asignada a {string}")]
async fn has_assignee(world: &mut IssuesWorld, key: String, username: String) {
    assert_eq!(
        issue(world, &key).assignee_id(),
        Some(world.accounts[&username])
    );
}

#[then(expr = "la tarea {string} tiene las etiquetas {string} y {string}")]
async fn has_labels(world: &mut IssuesWorld, key: String, one: String, other: String) {
    let labels: Vec<String> = issue(world, &key)
        .labels()
        .iter()
        .map(|label| label.to_string())
        .collect();
    assert_eq!(labels, [one, other]);
}

#[then(expr = "la tarea {string} tiene inicio el {string} y vencimiento el {string}")]
async fn has_dates(world: &mut IssuesWorld, key: String, start: String, due: String) {
    let issue = issue(world, &key);
    assert_eq!(issue.start_date().map(|date| date.to_string()), Some(start));
    assert_eq!(issue.due_date().map(|date| date.to_string()), Some(due));
}

#[then(expr = "ningún evento {string} de la descripción lleva su texto")]
async fn description_events_without_text(world: &mut IssuesWorld, name: String) {
    let events = published(world, &name);
    let descriptions: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            IssueEvent::IssueFieldChanged {
                field: IssueField::Description,
                old_value,
                new_value,
                ..
            } => Some((old_value, new_value)),
            _ => None,
        })
        .collect();
    assert!(!descriptions.is_empty(), "no description change");
    for (old, new) in descriptions {
        assert_eq!((old, new), (&None, &None));
    }
}

#[then(expr = "se emiten {int} eventos {string}")]
async fn events_count(world: &mut IssuesWorld, count: usize, name: String) {
    assert_eq!(published(world, &name).len(), count);
}

// Moving an issue (E4-3, D47)

/// The identifier of the status of the project with that name.
pub(crate) fn status_named(world: &IssuesWorld, key: &str, name: &str) -> StatusId {
    status_of(world, name, key).1
}

/// The project of an issue key (`PC-1` → `PC`).
pub(crate) fn project_of_key(key: &str) -> &str {
    key.rsplit_once('-')
        .unwrap_or_else(|| panic!("not an issue key: {key:?}"))
        .0
}

async fn move_as(
    world: &IssuesWorld,
    actor: AccountId,
    project: &str,
    command: TransitionIssueCommand,
) -> Result<KeyedIssue, Rejection> {
    TransitionIssue::new(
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
        project_id(world, project),
        command,
    )
    .await
    .map_err(Rejection::from)
}

/// Moves the issue in `project`, from the status `from` of that project to
/// the status `to` of the project `to_project`, and keeps the answer.
async fn move_and_keep(
    world: &mut IssuesWorld,
    username: &str,
    project: &str,
    key: &str,
    from: &str,
    to: (&str, &str),
    placement: Placement,
) {
    let actor = account(world, username);
    world.rank_before_move = find_issue(world, key).map(|issue| issue.rank().clone());
    let command = TransitionIssueCommand {
        issue: issue_id(world, key),
        from: status_named(world, project_of_key(key), from),
        to: status_named(world, to.1, to.0),
        placement,
        neighbour_status: None,
    };
    let result = move_as(world, actor, project, command).await;
    world.moved = Some(result);
    world.last = Some(LastOperation::Moved);
}

#[given(expr = "{string} mueve la tarea {string} de {string} a {string}")]
#[when(expr = "{string} mueve la tarea {string} de {string} a {string}")]
async fn moves(world: &mut IssuesWorld, username: String, key: String, from: String, to: String) {
    let project = project_of_key(&key).to_owned();
    move_and_keep(
        world,
        &username,
        &project,
        &key,
        &from,
        (&to, &project),
        Placement::Keep,
    )
    .await;
}

#[when(
    expr = "{string} mueve la tarea {string} de {string} al estado {string} del proyecto {string}"
)]
async fn moves_to_status_of(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    from: String,
    to: String,
    to_project: String,
) {
    let project = project_of_key(&key).to_owned();
    move_and_keep(
        world,
        &username,
        &project,
        &key,
        &from,
        (&to, &to_project),
        Placement::Keep,
    )
    .await;
}

#[when(expr = "{string} mueve en el proyecto {string} la tarea {string} de {string} a {string}")]
async fn moves_in_project(
    world: &mut IssuesWorld,
    username: String,
    project: String,
    key: String,
    from: String,
    to: String,
) {
    let issue_project = project_of_key(&key).to_owned();
    move_and_keep(
        world,
        &username,
        &project,
        &key,
        &from,
        (&to, &issue_project),
        Placement::Keep,
    )
    .await;
}

#[when(expr = "{string} mueve la tarea {string} de {string} a {string} después de {string}")]
async fn moves_after(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    from: String,
    to: String,
    neighbour: String,
) {
    let project = project_of_key(&key).to_owned();
    let placement = Placement::After(issue_id(world, &neighbour));
    move_and_keep(
        world,
        &username,
        &project,
        &key,
        &from,
        (&to, &project),
        placement,
    )
    .await;
}

#[when(expr = "{string} reordena la tarea {string} en la columna {string} después de {string}")]
async fn reorders_after(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    column: String,
    neighbour: String,
) {
    let project = project_of_key(&key).to_owned();
    let placement = Placement::After(issue_id(world, &neighbour));
    move_and_keep(
        world,
        &username,
        &project,
        &key,
        &column,
        (&column, &project),
        placement,
    )
    .await;
}

#[when(expr = "{string} reordena la tarea {string} en la columna {string} antes de {string}")]
async fn reorders_before(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    column: String,
    neighbour: String,
) {
    let project = project_of_key(&key).to_owned();
    let placement = Placement::Before(issue_id(world, &neighbour));
    move_and_keep(
        world,
        &username,
        &project,
        &key,
        &column,
        (&column, &project),
        placement,
    )
    .await;
}

#[when(expr = "{string} mueve la tarea {string} de {string} a {string} sin vecina")]
async fn moves_without_neighbour(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    from: String,
    to: String,
) {
    let project = project_of_key(&key).to_owned();
    move_and_keep(
        world,
        &username,
        &project,
        &key,
        &from,
        (&to, &project),
        Placement::Keep,
    )
    .await;
}

#[given(expr = "que el estado {string} del proyecto {string} se está retirando")]
async fn status_retiring(world: &mut IssuesWorld, name: String, key: String) {
    let (project, status) = status_of(world, &name, &key);
    world.workflows.mark_retiring(project, status);
}

#[when(
    regex = r#"^"([^"]+)" mueve la tarea "([^"]+)" de "([^"]+)" a "([^"]+)" a la vez que se pide retirar el estado "([^"]+)" del proyecto "([^"]+)" con la marca (\d+)$"#
)]
#[allow(clippy::too_many_arguments)] // One per capture of the step.
async fn move_and_retire_at_once(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    from: String,
    to: String,
    name: String,
    project: String,
    mark: u32,
) {
    let actor = account(world, &username);
    let command = TransitionIssueCommand {
        issue: issue_id(world, &key),
        from: status_named(world, &project, &from),
        to: status_named(world, &project, &to),
        placement: Placement::Keep,
        neighbour_status: None,
    };
    let (project_id, status) = status_of(world, &name, &project);
    let retirement = RetireStatus::new(&world.issues);
    // Both are on their way before either is stored.
    let (retired, moved) = futures::join!(
        retirement.execute(project_id, status, RetirementMark::new(mark)),
        move_as(world, actor, &project, command),
    );
    world.retired = Some(retired);
    world.moved = Some(moved);
    world.last = Some(LastOperation::Moved);
}

#[then(expr = "la tarea {string} queda justo debajo de {string} en la columna {string}")]
async fn immediately_after(
    world: &mut IssuesWorld,
    key: String,
    neighbour: String,
    column: String,
) {
    assert_adjacent(world, &key, &neighbour, &column, true);
}

#[then(expr = "la tarea {string} queda justo encima de {string} en la columna {string}")]
async fn immediately_before(
    world: &mut IssuesWorld,
    key: String,
    neighbour: String,
    column: String,
) {
    assert_adjacent(world, &key, &neighbour, &column, false);
}

fn assert_adjacent(world: &IssuesWorld, key: &str, neighbour: &str, column: &str, after: bool) {
    let project = project_id(world, project_of_key(key));
    let status = status_named(world, project_of_key(key), column);
    let issue_id = issue(world, key).id();
    let neighbour_id = issue(world, neighbour).id();
    let mut ordered: Vec<Issue> = world
        .issues
        .issues_of(project)
        .into_iter()
        .filter(|candidate| {
            candidate.status_id() == status && !world.issues.is_deleted(candidate.id())
        })
        .collect();
    ordered.sort_by(|left, right| left.rank().cmp(right.rank()));
    let issue_position = ordered
        .iter()
        .position(|candidate| candidate.id() == issue_id)
        .expect("the issue is in the column");
    let neighbour_position = ordered
        .iter()
        .position(|candidate| candidate.id() == neighbour_id)
        .expect("the neighbour is in the column");
    let expected_position = if after {
        neighbour_position + 1
    } else {
        neighbour_position
            .checked_sub(1)
            .expect("a preceding issue has a previous position")
    };
    assert_eq!(issue_position, expected_position);
}

#[then(expr = "la tarea {string} queda al final de la columna {string}")]
async fn at_end_of_column(world: &mut IssuesWorld, key: String, column: String) {
    let project = project_id(world, project_of_key(&key));
    let status = status_named(world, project_of_key(&key), &column);
    let issue_id = issue(world, &key).id();
    let mut ordered: Vec<Issue> = world
        .issues
        .issues_of(project)
        .into_iter()
        .filter(|candidate| {
            candidate.status_id() == status && !world.issues.is_deleted(candidate.id())
        })
        .collect();
    ordered.sort_by(|left, right| left.rank().cmp(right.rank()));
    assert_eq!(ordered.last().map(Issue::id), Some(issue_id));
}

#[then(expr = "la tarea {string} conserva su rango original")]
async fn rank_is_preserved(world: &mut IssuesWorld, key: String) {
    let before = world
        .rank_before_move
        .as_ref()
        .expect("the issue rank was not captured before the move");
    assert_eq!(issue(world, &key).rank(), before);
}

#[then(
    expr = "se emite el evento \"IssueTransitioned\" de {string} a {string} por {string} para la tarea {string}"
)]
async fn transitioned_event(
    world: &mut IssuesWorld,
    from: String,
    to: String,
    username: String,
    key: String,
) {
    let issue = issue(world, &key);
    let events: Vec<IssueEvent> = published(world, "IssueTransitioned")
        .into_iter()
        .filter(|event| event.issue_id() == issue.id())
        .collect();
    assert_eq!(events.len(), 1, "expected one IssueTransitioned of {key:?}");
    let IssueEvent::IssueTransitioned {
        organization_id,
        project_id: project,
        revision,
        from_status_id,
        from_status_name,
        to_status_id,
        to_status_name,
        account_id,
        ..
    } = events[0].clone()
    else {
        panic!("not an IssueTransitioned")
    };
    let project_key = project_of_key(&key);
    assert_eq!(organization_id, world.organization);
    assert_eq!(project, issue.project_id());
    assert_eq!(revision, issue.revision());
    assert_eq!(from_status_id, status_named(world, project_key, &from));
    assert_eq!(from_status_name, from);
    assert_eq!(to_status_id, status_named(world, project_key, &to));
    assert_eq!(to_status_name, to);
    assert_eq!(account_id, world.accounts[&username]);
    // Stored with the issue, in the same transaction.
    assert!(world.issues.stored_event_ids().contains(&events[0].id()));
}

// Deleting an issue (E4-8, D48)

async fn delete_as(
    world: &IssuesWorld,
    actor: AccountId,
    project: &str,
    issue: IssueId,
    subtasks: usize,
) -> Result<(), Rejection> {
    DeleteIssue::new(
        &world.issues,
        &world.access,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        organization_of(world, actor),
        project_id(world, project),
        issue,
        subtasks,
    )
    .await
    .map_err(Rejection::from)
}

async fn delete_and_keep(
    world: &mut IssuesWorld,
    username: &str,
    project: &str,
    key: &str,
    subtasks: usize,
) {
    let actor = account(world, username);
    let issue = issue_id(world, key);
    let result = delete_as(world, actor, project, issue, subtasks).await;
    world.deleted = Some(result);
    world.last = Some(LastOperation::Deleted);
}

#[given(expr = "{string} elimina la tarea {string}")]
#[when(expr = "{string} elimina la tarea {string}")]
async fn deletes(world: &mut IssuesWorld, username: String, key: String) {
    let project = project_of_key(&key).to_owned();
    delete_and_keep(world, &username, &project, &key, 0).await;
}

// With its subtasks (E2-6, D86).

#[when(expr = "{string} elimina la tarea {string} con {int} subtareas")]
async fn deletes_with_subtasks(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    subtasks: usize,
) {
    let project = project_of_key(&key).to_owned();
    delete_and_keep(world, &username, &project, &key, subtasks).await;
}

#[given(expr = "que {string} eliminó la tarea {string}")]
async fn deleted_before(world: &mut IssuesWorld, username: String, key: String) {
    let project = project_of_key(&key).to_owned();
    delete_and_keep(world, &username, &project, &key, 0).await;
    assert_eq!(world.deleted, Some(Ok(())));
}

#[given(expr = "que el proyecto {string} no deja borrar tareas con subtareas")]
async fn subtasks_stay(world: &mut IssuesWorld, key: String) {
    let project = project_id(world, &key);
    world.access.keep_subtasks(project);
}

#[when(expr = "{string} elimina en el proyecto {string} la tarea {string}")]
async fn deletes_in_project(
    world: &mut IssuesWorld,
    username: String,
    project: String,
    key: String,
) {
    delete_and_keep(world, &username, &project, &key, 0).await;
}

#[then(regex = r#"^la tarea "([^"]+)" (está|no está) eliminada$"#)]
async fn deleted_or_not(world: &mut IssuesWorld, key: String, words: String) {
    let id = issue(world, &key).id();
    assert_eq!(world.issues.is_deleted(id), words == "está");
    let found = world.issues.find(id).await.unwrap();
    assert_eq!(found.is_none(), words == "está");
}

#[then(
    expr = "se emite el evento \"IssueDeleted\" por {string} para la tarea número {int} con el título {string}"
)]
async fn deleted_event(world: &mut IssuesWorld, username: String, number: u32, title: String) {
    let events = published(world, "IssueDeleted");
    assert_eq!(events.len(), 1, "expected one IssueDeleted");
    let IssueEvent::IssueDeleted {
        organization_id,
        number: event_number,
        title: event_title,
        account_id,
        ..
    } = events[0].clone()
    else {
        panic!("not an IssueDeleted")
    };
    assert_eq!(organization_id, world.organization);
    assert_eq!(event_number.get(), number);
    assert_eq!(event_title.as_str(), title);
    assert_eq!(account_id, world.accounts[&username]);
    assert!(world.issues.stored_event_ids().contains(&events[0].id()));
}

#[when(expr = "{string} elimina la tarea {string} a la vez que {string} le crea una historia hija")]
async fn delete_and_create_child_at_once(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    other: String,
) {
    let actor = account(world, &username);
    let other = account(world, &other);
    let project = project_of_key(&key).to_owned();
    let parent = issue_id(world, &key);
    let command = CreateIssueCommand {
        issue_type: IssueType::Story,
        title: "Iniciar sesión".to_owned(),
        description: None,
        parent: Some(parent),
    };
    // Both are on their way before either is stored.
    let (deleted, created) = futures::join!(
        delete_as(world, actor, &project, parent, 0),
        create_as(world, other, &project, command),
    );
    world.retired = None;
    world.deleted = Some(deleted);
    world.created = Some(created);
    world.last = Some(LastOperation::Deleted);
}

// A neighbour seen in another status of the same column of the board (E5-5,
// D98): this module only knows the status.

#[when(
    regex = r#"^"([^"]+)" mueve la tarea "([^"]+)" de "([^"]+)" a "([^"]+)" (después|antes) de "([^"]+)" viéndola en "([^"]+)"$"#
)]
#[allow(clippy::too_many_arguments)] // One per capture of the step.
async fn moves_next_to_seen_in(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    from: String,
    to: String,
    side: String,
    neighbour: String,
    seen: String,
) {
    let actor = account(world, &username);
    let project = project_of_key(&key).to_owned();
    let neighbour = issue_id(world, &neighbour);
    let command = TransitionIssueCommand {
        issue: issue_id(world, &key),
        from: status_named(world, &project, &from),
        to: status_named(world, &project, &to),
        placement: if side == "después" {
            Placement::After(neighbour)
        } else {
            Placement::Before(neighbour)
        },
        neighbour_status: Some(status_named(world, &project, &seen)),
    };
    let result = move_as(world, actor, &project, command).await;
    world.moved = Some(result);
    world.last = Some(LastOperation::Moved);
}

#[then(regex = r#"^la tarea "([^"]+)" queda justo (debajo|encima) de "([^"]+)" en el proyecto$"#)]
async fn adjacent_in_project(
    world: &mut IssuesWorld,
    key: String,
    side: String,
    neighbour: String,
) {
    let project = project_id(world, project_of_key(&key));
    let mut ordered: Vec<Issue> = world
        .issues
        .issues_of(project)
        .into_iter()
        .filter(|candidate| !world.issues.is_deleted(candidate.id()))
        .collect();
    ordered.sort_by(|left, right| left.rank().cmp(right.rank()));
    let position = |key: &str| {
        let id = issue(world, key).id();
        ordered
            .iter()
            .position(|candidate| candidate.id() == id)
            .expect("the issue is in the project")
    };
    if side == "debajo" {
        assert_eq!(position(&key), position(&neighbour) + 1);
    } else {
        assert_eq!(position(&key) + 1, position(&neighbour));
    }
}
