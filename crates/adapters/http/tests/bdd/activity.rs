//! Steps of the activity of a project (E10-2).

use axum::http::Method;
use ceiba_insights::domain::{
    AccountId, Activity, BoardMode, Happening, IssueId, IssueRef, IssueType, ProjectId, Role,
    StatusGroup,
};
use ceiba_kernel::{Id, Timestamp};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::HttpWorld;
use crate::steps::{Call, account_id_text, last_json, project_path, send, send_without_body};

fn activity_path(world: &HttpWorld, key: &str) -> String {
    format!("{}/activity", project_path(world, key))
}

/// One of each, the oldest first; the issue deleted is another one, or
/// nothing else of the first would be left.
fn one_of_each(person: AccountId) -> Vec<Happening> {
    let issue = |number| IssueRef {
        id: IssueId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
        number,
    };
    let (first, second) = (issue(1), issue(2));
    let text = str::to_owned;
    vec![
        Happening::ProjectCreated,
        Happening::ProjectEdited,
        Happening::ProjectRulesChanged,
        Happening::MemberAdded {
            account: person,
            role: Role::ReadOnly,
        },
        Happening::MemberRoleChanged {
            account: person,
            role: Role::Member,
        },
        Happening::MemberRemoved { account: person },
        Happening::StatusAdded {
            name: text("En revisión"),
        },
        Happening::StatusRenamed {
            from: text("En revisión"),
            to: text("Revisión"),
        },
        Happening::StatusRegrouped {
            name: text("Revisión"),
            group: StatusGroup::InProgress,
        },
        Happening::StatusRemoved {
            name: text("Revisión"),
        },
        Happening::BoardModeChanged {
            mode: BoardMode::Kanban,
        },
        Happening::IssueCreated {
            issue: first,
            issue_type: IssueType::Bug,
            title: text("El botón no responde"),
        },
        Happening::IssueChanged {
            issue: first,
            field: text("points"),
            old: None,
            new: Some(text("3")),
        },
        Happening::IssueMoved {
            issue: first,
            from: text("Por hacer"),
            to: text("En curso"),
        },
        Happening::IssueCommented { issue: first },
        Happening::FileAttached {
            issue: first,
            file_name: text("plano.png"),
        },
        Happening::FileRemoved {
            issue: first,
            file_name: text("plano.png"),
        },
        Happening::IssueDeleted {
            issue: second,
            title: text("Otra"),
        },
        Happening::SprintCreated {
            name: text("Sprint 1"),
        },
        Happening::SprintEdited {
            name: text("Sprint 1"),
        },
        Happening::SprintStarted {
            name: text("Sprint 1"),
        },
        Happening::SprintClosed {
            name: text("Sprint 1"),
        },
        Happening::VersionCreated { name: text("1.0") },
        Happening::VersionEdited { name: text("1.0") },
        Happening::VersionReleased { name: text("1.0") },
    ]
}

#[given(expr = "que en el proyecto {string} ha pasado una vez cada cosa que cuenta la actividad")]
async fn everything_happened_once(world: &mut HttpWorld, key: String) {
    let project = project_path(world, &key);
    let project = project.rsplit('/').next().unwrap().parse().unwrap();
    let person = AccountId::new(account_id_text(world, "sara").await.parse().unwrap());
    let actor = AccountId::new(account_id_text(world, "luis").await.parse().unwrap());
    let mut at = Timestamp::parse_rfc3339("2026-12-29T09:00:00Z").unwrap();
    for what in one_of_each(person) {
        world.ports.project_log.put(
            ProjectId::new(project),
            Activity {
                id: Id::new_v7(at),
                actor,
                at,
                what,
            },
        );
        at = at.saturating_add(std::time::Duration::from_secs(60));
    }
}

async fn ask(world: &mut HttpWorld, username: &str, key: &str, query: &str) {
    let path = format!("{}{query}", activity_path(world, key));
    world.last = Some(send_without_body(world, username, Method::GET, path).await);
}

#[when(expr = "{string} consulta la actividad del proyecto {string}")]
async fn lists(world: &mut HttpWorld, username: String, key: String) {
    ask(world, &username, &key, "").await;
}

#[when(expr = "{string} consulta la actividad del proyecto {string} de {int} en {int}")]
async fn lists_page(
    world: &mut HttpWorld,
    username: String,
    key: String,
    size: usize,
    _same: usize,
) {
    ask(world, &username, &key, &format!("?limit={size}")).await;
}

#[when(
    expr = "{string} pide la siguiente página de la actividad del proyecto {string} de {int} en {int}"
)]
async fn lists_next_page(
    world: &mut HttpWorld,
    username: String,
    key: String,
    size: usize,
    _same: usize,
) {
    let next = last_json(world)["next"].as_str().unwrap().to_owned();
    let query = format!("?after={next}&limit={size}");
    ask(world, &username, &key, &query).await;
}

#[when(expr = "{string} consulta la actividad del proyecto {string} con la consulta {string}")]
async fn lists_raw(world: &mut HttpWorld, username: String, key: String, query: String) {
    ask(world, &username, &key, &format!("?{query}")).await;
}

#[when(expr = "alguien sin sesión consulta la actividad del proyecto {string}")]
async fn anonymous_lists(world: &mut HttpWorld, key: String) {
    let path = activity_path(world, &key);
    world.last = Some(send(&world.app, Call::new(Method::GET, path)).await);
}

#[then("la respuesta trae estas entradas de actividad:")]
async fn has_entries(world: &mut HttpWorld, step: &Step) {
    let rows = &step.table.as_ref().unwrap().rows[1..];
    let entries = last_json(world)["entries"].as_array().unwrap();
    let kinds: Vec<_> = entries.iter().map(|entry| &entry["kind"]).collect();
    let expected: Vec<_> = rows.iter().map(|row| &row[0]).collect();
    assert_eq!(kinds, expected);
    for (entry, row) in entries.iter().zip(rows) {
        // Exactly those fields: whatever else it said would be a leak.
        let mut fields: Vec<&str> = row[1]
            .split(", ")
            .filter(|field| !field.is_empty())
            .collect();
        fields.extend(["kind", "event_id", "actor_id", "occurred_at"]);
        fields.sort_unstable();
        let mut found: Vec<&str> = entry
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        found.sort_unstable();
        assert_eq!(found, fields, "{entry}");
    }
}

#[then(expr = "la entrada de actividad {string} trae {string} con {string}")]
async fn entry_says(world: &mut HttpWorld, kind: String, field: String, value: String) {
    let entries = last_json(world)["entries"].as_array().unwrap();
    let entry = entries.iter().find(|entry| entry["kind"] == *kind).unwrap();
    assert_eq!(entry[&field], *value);
}

#[then(regex = r"^la respuesta trae (\d+) entradas de actividad y (una|ninguna) página más$")]
async fn page_holds(world: &mut HttpWorld, count: usize, more: String) {
    let page = last_json(world);
    assert_eq!(page["entries"].as_array().unwrap().len(), count);
    assert_eq!(page["next"].is_string(), more == "una");
}
