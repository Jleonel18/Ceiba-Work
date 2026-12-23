//! Steps of the issues that block another (E4-9, D78).

use ceiba_issues::domain::{IssueEvent, IssueField, IssueId};
use cucumber::{given, then, when};

use crate::IssuesWorld;
use crate::steps::{create, edit_and_keep, edit_issue, issue, published};

/// The issues named in «PC-1, PC-2», in the order written.
fn named(world: &IssuesWorld, keys: &str) -> Vec<IssueId> {
    keys.split(", ").map(|key| issue(world, key).id()).collect()
}

#[given(expr = "que {string} marcó la tarea {string} como bloqueada por {string}")]
async fn blocked(world: &mut IssuesWorld, username: String, key: String, blockers: String) {
    let blockers = named(world, &blockers);
    let revision = issue(world, &key).revision();
    edit_issue(world, &username, &key, revision, |command| {
        command.blocked_by = Some(blockers)
    })
    .await
    .unwrap();
}

async fn block(world: &mut IssuesWorld, username: &str, key: &str, blockers: Vec<IssueId>) {
    let revision = issue(world, key).revision();
    edit_and_keep(world, username, key, revision, |command| {
        command.blocked_by = Some(blockers)
    })
    .await;
}

#[when(expr = "{string} marca la tarea {string} como bloqueada por {string}")]
async fn blocks(world: &mut IssuesWorld, username: String, key: String, blockers: String) {
    let blockers = named(world, &blockers);
    block(world, &username, &key, blockers).await;
}

#[when(expr = "{string} marca la tarea {string} como bloqueada por {int} tareas nuevas")]
async fn blocks_many(world: &mut IssuesWorld, username: String, key: String, count: usize) {
    let mut blockers = Vec::new();
    for number in 0..count {
        let rest = format!("el título \"Tarea {number}\"");
        let created = create(world, &username, "PC", "tarea", &rest)
            .await
            .unwrap();
        blockers.push(created.issue.id());
    }
    block(world, &username, &key, blockers).await;
}

#[then(expr = "a la tarea {string} la bloquean {string}")]
async fn is_blocked_by(world: &mut IssuesWorld, key: String, blockers: String) {
    let mut expected = named(world, &blockers);
    expected.sort_unstable();
    assert_eq!(issue(world, &key).blockers(), expected);
}

#[then(expr = "a la tarea {string} no la bloquea ninguna")]
async fn is_not_blocked(world: &mut IssuesWorld, key: String) {
    assert_eq!(issue(world, &key).blockers(), []);
}

/// The issues as the event names them: `ninguna` or the quoted keys.
fn as_stored(world: &IssuesWorld, words: &str) -> Option<String> {
    if words == "ninguna" {
        return None;
    }
    let mut ids = named(world, words.trim_matches('"'));
    ids.sort_unstable();
    let ids: Vec<String> = ids.iter().map(|id| id.as_id().to_string()).collect();
    Some(ids.join(", "))
}

#[then(
    regex = r#"^se emite un "IssueFieldChanged" de lo que bloquea de (ninguna|"[^"]+") a (ninguna|"[^"]+")$"#
)]
async fn blockers_changed(world: &mut IssuesWorld, old: String, new: String) {
    let expected = (as_stored(world, &old), as_stored(world, &new));
    let last = published(world, "IssueFieldChanged")
        .into_iter()
        .filter_map(|event| match event {
            IssueEvent::IssueFieldChanged {
                field: IssueField::BlockedBy,
                old_value,
                new_value,
                ..
            } => Some((old_value, new_value)),
            _ => None,
        })
        .next_back();
    assert_eq!(last, Some(expected));
}
