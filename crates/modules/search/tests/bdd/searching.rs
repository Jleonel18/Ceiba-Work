//! Steps of the scenarios about searching the issues of a project.

use ceiba_kernel::{IdGenerator, Timestamp};
use ceiba_search::application::ports::SearchAction;
use ceiba_search::application::{SearchIssues, SearchIssuesError};
use ceiba_search::domain::{
    IssueId, IssueType, Language, Priority, SearchedIssue, SearchedPerson, SearchedSprint,
    SearchedStatus, StatusGroup,
};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use time::{Date, Month};

use crate::support::{FixedClock, SearchWorld};

/// The rows of the table of a step, without its header, as column to cell.
fn rows(step: &Step) -> Vec<std::collections::HashMap<String, String>> {
    let table = &step.table.as_ref().expect("the step has a table").rows;
    table[1..]
        .iter()
        .map(|row| table[0].iter().cloned().zip(row.iter().cloned()).collect())
        .collect()
}

fn filled(cell: &str) -> Option<&str> {
    (cell != "-").then_some(cell)
}

fn date(text: &str) -> Date {
    let mut parts = text.split('-').map(|part| part.parse::<i32>().unwrap());
    let (year, month, day) = (
        parts.next().unwrap(),
        parts.next().unwrap(),
        parts.next().unwrap(),
    );
    let month = Month::try_from(u8::try_from(month).unwrap()).unwrap();
    Date::from_calendar_date(year, month, u8::try_from(day).unwrap()).unwrap()
}

fn noon(day: &str) -> Timestamp {
    Timestamp::parse_rfc3339(&format!("{day}T12:00:00Z")).unwrap()
}

fn issue_type(word: &str) -> IssueType {
    match word {
        "épica" => IssueType::Epic,
        "historia" => IssueType::Story,
        "tarea" => IssueType::Task,
        "error" => IssueType::Bug,
        "subtarea" => IssueType::Subtask,
        other => panic!("unknown type {other:?}"),
    }
}

fn priority(word: &str) -> Priority {
    match word {
        "más_baja" => Priority::Lowest,
        "baja" => Priority::Low,
        "media" => Priority::Medium,
        "alta" => Priority::High,
        "más_alta" => Priority::Highest,
        other => panic!("unknown priority {other:?}"),
    }
}

fn person(world: &mut SearchWorld, name: &str) -> SearchedPerson {
    SearchedPerson {
        account: world.account(name),
        name: (name != "sin nombre").then(|| name.to_owned()),
    }
}

fn issue<'a>(world: &'a mut SearchWorld, key: &str) -> &'a mut SearchedIssue {
    world
        .searchable
        .issues
        .iter_mut()
        .find(|issue| issue.key == key)
        .unwrap_or_else(|| panic!("no issue {key:?}"))
}

fn member(world: &mut SearchWorld, username: &str, actions: &[SearchAction]) {
    let account = world.account(username);
    world
        .access
        .grant(account, world.organization, world.project, actions);
}

#[given(expr = "que hoy es {string}")]
fn today_is(world: &mut SearchWorld, instant: String) {
    world.clock = FixedClock(Timestamp::parse_rfc3339(&instant).unwrap());
}

#[given(
    regex = r#"^que "([^"]+)" y "([^"]+)" son miembros del proyecto "[^"]+" y "([^"]+)" es solo lectura$"#
)]
fn members(world: &mut SearchWorld, first: String, second: String, reader: String) {
    for name in [first, second] {
        member(world, &name, &[SearchAction::View, SearchAction::Share]);
        world.searchable.people.push(name);
    }
    member(world, &reader, &[SearchAction::View]);
    world.searchable.people.push(reader);
}

#[given(expr = "que {string} también es miembro del proyecto")]
fn another_member(world: &mut SearchWorld, name: String) {
    member(world, &name, &[SearchAction::View, SearchAction::Share]);
    world.searchable.people.push(name);
}

#[given(expr = "que {string} es miembro del proyecto pero no puede verlo")]
fn member_without_view(world: &mut SearchWorld, name: String) {
    member(world, &name, &[]);
}

#[given("que el proyecto tiene estos estados")]
fn statuses(world: &mut SearchWorld, step: &Step) {
    for row in rows(step) {
        let group = match row["grupo"].as_str() {
            "todo" => StatusGroup::ToDo,
            "en_curso" => StatusGroup::InProgress,
            "hecho" => StatusGroup::Done,
            other => panic!("unknown group {other:?}"),
        };
        world.searchable.statuses.push(SearchedStatus {
            name: row["estado"].clone(),
            group,
        });
    }
}

#[given("que el proyecto tiene estos sprints")]
fn sprints(world: &mut SearchWorld, step: &Step) {
    for row in rows(step) {
        world.searchable.sprints.push(SearchedSprint {
            name: row["sprint"].clone(),
            active: row["activo"] == "sí",
        });
    }
}

#[given(expr = "que el proyecto tiene las versiones {string}")]
fn versions(world: &mut SearchWorld, names: String) {
    world.searchable.versions = names.split(", ").map(str::to_owned).collect();
}

#[given("que el proyecto tiene estas tareas")]
fn issues(world: &mut SearchWorld, step: &Step) {
    for row in rows(step) {
        let cell = |column: &str| filled(&row[column]);
        let key = row["clave"].clone();
        let assignee = cell("asignado").map(|name| person(world, name));
        let reporter = person(world, &row["creador"]);
        let sprint = cell("sprint").map(|name| {
            world
                .searchable
                .sprints
                .iter()
                .find(|sprint| sprint.name == name)
                .unwrap()
                .clone()
        });
        let found = SearchedIssue {
            id: IssueId::new(world.ids.generate()),
            number: key.rsplit('-').next().unwrap().parse().unwrap(),
            key,
            issue_type: issue_type(&row["tipo"]),
            status: row["estado"].clone(),
            assignee,
            reporter,
            priority: cell("prioridad").map(priority),
            points: cell("puntos").map(|points| points.parse().unwrap()),
            labels: cell("etiquetas")
                .map(|labels| labels.split(", ").map(str::to_owned).collect())
                .unwrap_or_default(),
            sprint,
            version: cell("versión").map(str::to_owned),
            parent: cell("padre").map(str::to_owned),
            title: row["título"].clone(),
            description: None,
            start: cell("inicio").map(date),
            due: cell("vencimiento").map(date),
            created: noon(&row["creada"]),
            updated: noon(&row["actualizada"]),
            rank: row["orden"].clone(),
        };
        world.searchable.issues.push(found);
    }
}

#[given(expr = "que {string} tiene la descripción {string}")]
fn description(world: &mut SearchWorld, key: String, text: String) {
    issue(world, &key).description = Some(text);
}

#[given(expr = "que {string} está asignada a otra cuenta que también se llama {string}")]
fn assigned_to_a_namesake(world: &mut SearchWorld, key: String, name: String) {
    let account = world.account("la otra cuenta");
    issue(world, &key).assignee = Some(SearchedPerson {
        account,
        name: Some(name),
    });
}

#[given(expr = "que el sprint {string} también está activo")]
fn also_active(world: &mut SearchWorld, name: String) {
    for sprint in &mut world.searchable.sprints {
        sprint.active |= sprint.name == name;
    }
    for issue in &mut world.searchable.issues {
        if let Some(sprint) = &mut issue.sprint {
            sprint.active |= sprint.name == name;
        }
    }
}

#[given("que ningún sprint está activo")]
fn none_active(world: &mut SearchWorld) {
    for sprint in &mut world.searchable.sprints {
        sprint.active = false;
    }
    for issue in &mut world.searchable.issues {
        if let Some(sprint) = &mut issue.sprint {
            sprint.active = false;
        }
    }
}

#[given(expr = "que {string} está en un sprint cerrado que también se llama {string}")]
fn in_a_closed_namesake(world: &mut SearchWorld, key: String, name: String) {
    let closed = SearchedSprint {
        name,
        active: false,
    };
    world.searchable.sprints.push(closed.clone());
    issue(world, &key).sprint = Some(closed);
}

#[when(regex = r#"^"([^"]+)" busca «(.*)»$"#)]
async fn search(world: &mut SearchWorld, username: String, text: String) {
    let actor = world.account(&username);
    world.issues.put(world.project, world.searchable.clone());
    let found = SearchIssues::new(&world.issues, &world.access, &world.clock)
        .execute(actor, world.organization, world.project, &text)
        .await;
    world.found = Some(found);
}

fn refusal(world: &SearchWorld) -> &SearchIssuesError {
    match &world.found {
        Some(Err(error)) => error,
        other => panic!("the search was not rejected: {other:?}"),
    }
}

#[then(expr = "encuentra, en este orden, {string}")]
fn finds(world: &mut SearchWorld, keys: String) {
    let Some(Ok(found)) = &world.found else {
        panic!("the search failed: {:?}", world.found);
    };
    let found: Vec<_> = found
        .issues
        .iter()
        .map(|id| {
            let issue = world.searchable.issues.iter().find(|issue| issue.id == *id);
            issue.unwrap().key.as_str()
        })
        .collect();
    assert_eq!(found.join(", "), keys);
}

#[then(regex = r"^la búsqueda devuelta en español es «(.*)»$")]
fn returned_query(world: &mut SearchWorld, expected: String) {
    let Some(Ok(found)) = &world.found else {
        panic!("the search failed: {:?}", world.found);
    };
    assert_eq!(found.query.written(Language::Spanish), expected);
}

#[then(expr = "se rechaza porque el campo {string} no conoce {string}")]
fn unknown_value(world: &mut SearchWorld, field: String, term: String) {
    let SearchIssuesError::UnknownValue(unknown) = refusal(world) else {
        panic!("not an unknown value: {:?}", world.found);
    };
    assert_eq!(
        (unknown.field.name(Language::English), unknown.term.as_str()),
        (field.as_str(), term.as_str()),
    );
}

#[then("se rechaza porque el proyecto no se encuentra")]
fn not_found(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &SearchIssuesError::NotFound);
}

#[then("se rechaza porque no tiene permiso")]
fn not_allowed(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &SearchIssuesError::NotAllowed);
}

#[then("se rechaza porque la búsqueda no se entiende")]
fn not_a_query(world: &mut SearchWorld) {
    assert!(matches!(refusal(world), SearchIssuesError::Query(_)));
}
