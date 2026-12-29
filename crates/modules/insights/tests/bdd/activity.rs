//! Steps of the scenarios about the activity of a project (E10-2).

use ceiba_insights::application::ports::ProjectPermission;
use ceiba_insights::application::{ListProjectActivity, ListProjectActivityError};
use ceiba_insights::domain::{Activity, Happening, IssueId, IssueRef, IssueType, ProjectId, Role};
use ceiba_kernel::{Id, Timestamp};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::support::{InsightsWorld, new_id};

fn at(hour: &str) -> Timestamp {
    Timestamp::parse_rfc3339(&format!("2026-12-29T{hour}:00Z")).unwrap()
}

fn role(word: &str) -> Role {
    match word {
        "admin" => Role::Admin,
        "member" => Role::Member,
        "read_only" => Role::ReadOnly,
        other => panic!("unknown role {other:?}"),
    }
}

/// What a cell of the column «qué» says happened.
fn happening(world: &mut InsightsWorld, text: &str) -> Happening {
    // What is between quotes, and the text without it.
    let quoted: Vec<String> = text
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    let words = text.split('"').step_by(2).collect::<String>();
    let value = |index: usize| Some(quoted[index].clone()).filter(|value| value != "-");
    let mut issue = || {
        let number = words
            .split_whitespace()
            .find_map(|word| word.parse().ok())
            .expect("the number of the issue");
        *world.issues.entry(number).or_insert_with(|| IssueRef {
            id: IssueId::new(new_id()),
            number,
        })
    };
    match words.split_whitespace().next().unwrap() {
        "creó" if words.contains("tarea") => Happening::IssueCreated {
            issue: issue(),
            issue_type: IssueType::Task,
            title: quoted[0].clone(),
        },
        "creó" => Happening::ProjectCreated,
        "añadió" => Happening::MemberAdded {
            account: world.account(&quoted[0]),
            role: role(&quoted[1]),
        },
        "movió" => Happening::IssueMoved {
            issue: issue(),
            from: quoted[0].clone(),
            to: quoted[1].clone(),
        },
        "cambió" => Happening::IssueChanged {
            issue: issue(),
            field: quoted[0].clone(),
            old: value(1),
            new: value(2),
        },
        "empezó" => Happening::SprintStarted {
            name: quoted[0].clone(),
        },
        "eliminó" => Happening::IssueDeleted {
            issue: issue(),
            title: quoted[0].clone(),
        },
        other => panic!("unknown happening {other:?}"),
    }
}

/// The rows of a table of activity: when, who and what.
fn rows(world: &mut InsightsWorld, step: &Step) -> Vec<Activity> {
    let table = step.table.as_ref().expect("the step has a table");
    table.rows[1..]
        .iter()
        .map(|row| Activity {
            id: new_id(),
            at: at(&row[0]),
            actor: world.account(&row[1]),
            what: happening(world, &row[2]),
        })
        .collect()
}

fn put(world: &mut InsightsWorld, hour: &str, who: &str, what: Happening) {
    let entry = Activity {
        id: new_id(),
        actor: world.account(who),
        at: at(hour),
        what,
    };
    world.log.put(world.project, entry);
}

#[given(expr = "que {string} es miembro del proyecto y {string} es solo lectura")]
fn members(world: &mut InsightsWorld, member: String, reader: String) {
    // Seeing the project is all that is asked, whatever the role.
    world.let_see(&member, ProjectPermission::Allowed);
    world.let_see(&reader, ProjectPermission::Allowed);
}

#[given("que ha pasado esto en el proyecto")]
fn happened(world: &mut InsightsWorld, step: &Step) {
    for entry in rows(world, step) {
        world.log.put(world.project, entry);
    }
}

#[given(expr = "que {string} ya no puede trabajar en la organización")]
fn expelled(world: &mut InsightsWorld, who: String) {
    world.let_see(&who, ProjectPermission::NotAllowed);
}

#[given(expr = "que {string} comentó {int} veces la tarea {int}")]
fn commented(world: &mut InsightsWorld, who: String, times: usize, number: u32) {
    let issue = world.issues[&number];
    for _ in 0..times {
        put(world, "10:00", &who, Happening::IssueCommented { issue });
    }
}

#[given(expr = "que a las {string} {string} eliminó la tarea {int} {string}")]
#[when(expr = "a las {string} {string} elimina la tarea {int} {string}")]
fn deletes(world: &mut InsightsWorld, hour: String, who: String, number: u32, title: String) {
    let issue = world.issues[&number];
    put(world, &hour, &who, Happening::IssueDeleted { issue, title });
}

#[given(expr = "que en otro proyecto {string} creó el proyecto")]
fn elsewhere(world: &mut InsightsWorld, who: String) {
    let entry = Activity {
        id: new_id(),
        actor: world.account(&who),
        at: at("09:15"),
        what: Happening::ProjectCreated,
    };
    world.log.put(ProjectId::new(new_id()), entry);
}

async fn look(world: &mut InsightsWorld, who: &str, after: Option<Id>, limit: Option<usize>) {
    let actor = world.account(who);
    let page = ListProjectActivity::new(&world.log, &world.access)
        .execute(actor, world.organization, world.project, after, limit)
        .await;
    world.page = Some(page);
}

#[when(expr = "{string} mira la actividad del proyecto")]
async fn looks(world: &mut InsightsWorld, who: String) {
    look(world, &who, None, None).await;
}

#[when(expr = "{string} mira {int} entradas de la actividad del proyecto")]
async fn looks_at_some(world: &mut InsightsWorld, who: String, limit: usize) {
    look(world, &who, None, Some(limit)).await;
}

fn page(world: &InsightsWorld) -> &ceiba_insights::application::ActivityPage {
    world
        .page
        .as_ref()
        .expect("the activity was looked at")
        .as_ref()
        .expect("the activity is seen")
}

#[when(expr = "{string} mira las siguientes")]
async fn looks_on(world: &mut InsightsWorld, who: String) {
    let next = page(world).next.expect("more activity follows");
    look(world, &who, Some(next), None).await;
}

#[then("ve, en este orden")]
fn sees(world: &mut InsightsWorld, step: &Step) {
    let expected = rows(world, step);
    let expected: Vec<_> = expected
        .iter()
        .map(|entry| (entry.at, entry.actor, &entry.what))
        .collect();
    let seen: Vec<_> = page(world)
        .entries
        .iter()
        .map(|entry| (entry.at, entry.actor, &entry.what))
        .collect();
    assert_eq!(seen, expected);
}

#[then(expr = "ve {int} entradas")]
fn sees_count(world: &mut InsightsWorld, count: usize) {
    assert_eq!(page(world).entries.len(), count);
}

#[then("hay más actividad")]
fn more(world: &mut InsightsWorld) {
    let page = page(world);
    assert_eq!(page.next, page.entries.last().map(|entry| entry.id));
    assert!(page.next.is_some());
}

#[then("no hay más actividad")]
fn no_more(world: &mut InsightsWorld) {
    assert_eq!(page(world).next, None);
}

#[then("no encuentra el proyecto")]
fn not_found(world: &mut InsightsWorld) {
    assert_eq!(world.page, Some(Err(ListProjectActivityError::NotFound)));
}

#[then("no se le permite")]
fn not_allowed(world: &mut InsightsWorld) {
    assert_eq!(world.page, Some(Err(ListProjectActivityError::NotAllowed)));
}
