//! Steps of the version of an issue (E7-1, D84).

use ceiba_issues::application::{RecordReleasedVersion, ReleasedVersion, VersionChoice};
use ceiba_issues::domain::{IssueEvent, IssueField, VersionId};
use ceiba_kernel::Timestamp;
use cucumber::{given, then, when};

use crate::steps::{account, edit_and_keep, edit_issue, issue, published};
use crate::{IssuesWorld, project_id};

fn version(world: &IssuesWorld, name: &str) -> VersionId {
    *world
        .version_names
        .get(name)
        .unwrap_or_else(|| panic!("no version named {name:?}"))
}

/// Every change of a version published so far.
fn version_changes(world: &IssuesWorld) -> Vec<IssueEvent> {
    published(world, "IssueFieldChanged")
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                IssueEvent::IssueFieldChanged {
                    field: IssueField::Version,
                    ..
                }
            )
        })
        .collect()
}

#[given(expr = "que el proyecto {string} tiene la versión {string}")]
async fn has_version(world: &mut IssuesWorld, project: String, name: String) {
    let project = project_id(world, &project);
    let version = VersionId::new(world.ids.fresh());
    world.versions.add(version, project);
    world.version_names.insert(name, version);
}

#[given(expr = "que el proyecto {string} tiene las versiones {string} y {string}")]
async fn has_versions(world: &mut IssuesWorld, project: String, first: String, second: String) {
    for name in [first, second] {
        has_version(world, project.clone(), name).await;
    }
}

#[given(expr = "que la versión {string} está publicada")]
async fn is_released(world: &mut IssuesWorld, name: String) {
    let version = version(world, &name);
    world.versions.release(version);
}

#[given(expr = "que {string} puso la tarea {string} en la versión {string}")]
async fn put(world: &mut IssuesWorld, username: String, key: String, name: String) {
    let version = version(world, &name);
    let revision = issue(world, &key).revision();
    edit_issue(world, &username, &key, revision, |command| {
        command.version = VersionChoice::In(version)
    })
    .await
    .unwrap();
}

async fn choose(world: &mut IssuesWorld, username: &str, key: &str, choice: VersionChoice) {
    let revision = issue(world, key).revision();
    edit_and_keep(world, username, key, revision, |command| {
        command.version = choice
    })
    .await;
}

#[when(expr = "{string} pone la tarea {string} en la versión {string}")]
async fn puts(world: &mut IssuesWorld, username: String, key: String, name: String) {
    let version = version(world, &name);
    choose(world, &username, &key, VersionChoice::In(version)).await;
}

#[when(expr = "{string} quita la versión de la tarea {string}")]
async fn takes_out(world: &mut IssuesWorld, username: String, key: String) {
    choose(world, &username, &key, VersionChoice::Nothing).await;
}

#[when(expr = "{string} edita la tarea {string} sin decir la versión")]
async fn edits_without_version(world: &mut IssuesWorld, username: String, key: String) {
    let revision = issue(world, &key).revision();
    edit_and_keep(world, &username, &key, revision, |command| {
        command.title = "Otro título".to_owned()
    })
    .await;
    assert_eq!(issue(world, &key).title().as_str(), "Otro título");
}

#[then(expr = "la tarea {string} está en la versión {string}")]
async fn is_in_version(world: &mut IssuesWorld, key: String, name: String) {
    assert_eq!(issue(world, &key).version_id(), Some(version(world, &name)));
}

#[then(expr = "la tarea {string} no tiene versión")]
async fn has_no_version(world: &mut IssuesWorld, key: String) {
    assert_eq!(issue(world, &key).version_id(), None);
}

/// A version as the scenarios name it: `ninguna` or a quoted name.
fn named(world: &IssuesWorld, words: &str) -> Option<String> {
    (words != "ninguna").then(|| version(world, words.trim_matches('"')).as_id().to_string())
}

#[then(
    regex = r#"^se emite un "IssueFieldChanged" de la versión de (ninguna|"[^"]+") a (ninguna|"[^"]+")$"#
)]
async fn version_changed(world: &mut IssuesWorld, old: String, new: String) {
    let expected = (named(world, &old), named(world, &new));
    match version_changes(world).last() {
        Some(IssueEvent::IssueFieldChanged {
            old_value,
            new_value,
            ..
        }) => assert_eq!((old_value.clone(), new_value.clone()), expected),
        other => panic!("expected a change of the version, got {other:?}"),
    }
}

/// Delivers the release to issues, as the reaction does; planning may still
/// answer that the version is unreleased.
async fn record(world: &mut IssuesWorld, username: &str, name: &str, project: &str, move_to: &str) {
    let actor = account(world, username);
    world.released = Some(ReleasedVersion {
        organization: world.organization,
        project: project_id(world, project),
        version: version(world, name),
        move_to: (!move_to.is_empty()).then(|| version(world, move_to)),
        actor,
        occurred_at: Timestamp::parse_rfc3339("2026-11-30T10:00:00Z").unwrap(),
    });
    deliver(world).await;
}

async fn deliver(world: &mut IssuesWorld) {
    let released = world.released.expect("a version was released");
    world.changes_before_delivery = version_changes(world).len();
    RecordReleasedVersion::new(&world.issues, &world.workflows, &world.events, &world.ids)
        .execute(released)
        .await
        .unwrap();
}

#[given(
    regex = r#"^que "([^"]+)" publicó la versión "([^"]+)" del proyecto "([^"]+)" (?:dejando lo abierto sin versión|llevando lo abierto a "([^"]+)")$"#
)]
#[when(
    regex = r#"^"([^"]+)" publica la versión "([^"]+)" del proyecto "([^"]+)" (?:dejando lo abierto sin versión|llevando lo abierto a "([^"]+)")$"#
)]
async fn releases(
    world: &mut IssuesWorld,
    username: String,
    name: String,
    project: String,
    move_to: String,
) {
    let released = version(world, &name);
    world.versions.release(released);
    record(world, &username, &name, &project, &move_to).await;
}

#[given(
    expr = "que issues registró la publicación de la versión {string} del proyecto {string} mientras planning aún la da por abierta"
)]
async fn recorded_only_by_issues(world: &mut IssuesWorld, name: String, project: String) {
    record(world, "marta", &name, &project, "").await;
}

#[when(expr = "issues recibe otra vez la publicación de la versión {string}")]
async fn delivered_again(world: &mut IssuesWorld, name: String) {
    assert_eq!(
        world.released.map(|released| released.version),
        Some(version(world, &name))
    );
    deliver(world).await;
}

#[then(
    regex = r#"^se mueven (\d+) tareas con su "IssueFieldChanged" de la versión hecho por "([^"]+)"$"#
)]
async fn moved(world: &mut IssuesWorld, count: usize, username: String) {
    let actor = account(world, &username);
    let changes = version_changes(world);
    let by_release = &changes[world.changes_before_delivery..];
    assert_eq!(by_release.len(), count, "{by_release:?}");
    assert!(by_release.iter().all(|event| event.actor() == actor));
}
