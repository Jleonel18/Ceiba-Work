//! Step definitions of watching issues and reading their history (E4-7, D50).

use ceiba_issues::application::ports::IssueRepository;
use ceiba_issues::application::{
    HistoryPage, ListIssueHistory, ListIssueWatchers, UnwatchIssue, WatchIssue,
};
use ceiba_issues::domain::{
    AccountId, IssueEvent, IssueField, IssueId, OrganizationId, ProjectId, Watcher,
};
use ceiba_kernel::Id;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::{IssuesWorld, LastOperation, Rejection, project_id};

fn account(world: &IssuesWorld, username: &str) -> AccountId {
    *world
        .accounts
        .get(username)
        .unwrap_or_else(|| panic!("no account {username:?}"))
}

fn organization(world: &IssuesWorld, actor: AccountId) -> OrganizationId {
    world
        .elsewhere
        .get(&actor)
        .copied()
        .unwrap_or(world.organization)
}

/// The identifier of the issue with that key, or a new one when there is
/// none: an issue that does not exist.
fn issue_id(world: &IssuesWorld, key: &str) -> IssueId {
    let (project, number) = key
        .rsplit_once('-')
        .unwrap_or_else(|| panic!("not an issue key: {key:?}"));
    let number: u32 = number.parse().unwrap();
    world
        .issues
        .issues_of(project_id(world, project))
        .into_iter()
        .find(|issue| issue.number().get() == number)
        .map_or_else(|| IssueId::new(world.ids.fresh()), |issue| issue.id())
}

fn project_for_issue(world: &IssuesWorld, issue: &str) -> ProjectId {
    project_id(world, issue.split_once('-').map_or("", |(key, _)| key))
}

async fn watch(
    world: &IssuesWorld,
    username: &str,
    project: ProjectId,
    issue: IssueId,
) -> Result<(), Rejection> {
    let actor = account(world, username);
    WatchIssue::new(
        &world.issues,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world, actor), project, issue)
    .await
    .map_err(Rejection::from)
}

async fn unwatch(
    world: &IssuesWorld,
    username: &str,
    project: ProjectId,
    issue: IssueId,
) -> Result<(), Rejection> {
    let actor = account(world, username);
    UnwatchIssue::new(
        &world.issues,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world, actor), project, issue)
    .await
    .map_err(Rejection::from)
}

#[when(expr = "{string} observa la tarea {string}")]
async fn watches_issue(world: &mut IssuesWorld, username: String, key: String) {
    let result = watch(
        world,
        &username,
        project_for_issue(world, &key),
        issue_id(world, &key),
    )
    .await;
    world.watched = Some(result);
    world.last = Some(LastOperation::Watched);
}

#[when(expr = "{string} deja de observar la tarea {string}")]
async fn stops_watching_issue(world: &mut IssuesWorld, username: String, key: String) {
    let result = unwatch(
        world,
        &username,
        project_for_issue(world, &key),
        issue_id(world, &key),
    )
    .await;
    world.unwatched = Some(result);
    world.last = Some(LastOperation::Unwatched);
}

async fn repository_watchers(world: &IssuesWorld, key: &str) -> Vec<Watcher> {
    world
        .issues
        .list_watchers(issue_id(world, key))
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("the issue {key:?} is not seen"))
}

#[given(expr = "que {string} observa la tarea {string}")]
async fn already_watches_issue(world: &mut IssuesWorld, username: String, key: String) {
    let result = watch(
        world,
        &username,
        project_for_issue(world, &key),
        issue_id(world, &key),
    )
    .await;
    assert!(result.is_ok(), "the watcher setup failed: {result:?}");
}

#[then(expr = "{string} aparece entre los observadores de la tarea {string}")]
async fn appears_among_watchers(world: &mut IssuesWorld, username: String, key: String) {
    let actor = account(world, &username);
    assert!(
        repository_watchers(world, &key)
            .await
            .iter()
            .any(|watcher| watcher.account_id() == actor),
        "{username} is not watching {key}"
    );
}

#[then(expr = "{string} ya no aparece entre los observadores de la tarea {string}")]
async fn no_longer_among_watchers(world: &mut IssuesWorld, username: String, key: String) {
    let actor = account(world, &username);
    assert!(
        repository_watchers(world, &key)
            .await
            .iter()
            .all(|watcher| watcher.account_id() != actor),
        "{username} is still watching {key}"
    );
}

#[then(expr = "{string} no aparece entre los observadores de la tarea {string}")]
async fn not_among_watchers(world: &mut IssuesWorld, username: String, key: String) {
    no_longer_among_watchers(world, username, key).await;
}

#[then(expr = "la tarea {string} tiene como únicos observadores a {string}")]
async fn only_watcher(world: &mut IssuesWorld, key: String, username: String) {
    let expected = account(world, &username);
    let watchers = repository_watchers(world, &key).await;
    assert_eq!(
        watchers.iter().map(Watcher::account_id).collect::<Vec<_>>(),
        [expected]
    );
}

#[when(expr = "{string} consulta los observadores de la tarea {string}")]
async fn lists_watchers(world: &mut IssuesWorld, username: String, key: String) {
    list_watchers(world, username, key.clone(), project_for_issue(world, &key)).await;
}

#[when(expr = "{string} consulta los observadores de la tarea {string} en el proyecto {string}")]
async fn lists_watchers_in_project(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    project_key: String,
) {
    list_watchers(world, username, key, project_id(world, &project_key)).await;
}

async fn list_watchers(world: &mut IssuesWorld, username: String, key: String, project: ProjectId) {
    let actor = account(world, &username);
    let listed = ListIssueWatchers::new(&world.issues, &world.access)
        .execute(
            actor,
            organization(world, actor),
            project,
            issue_id(world, &key),
        )
        .await
        .map_err(Rejection::from);
    world.listed_watchers = Some(listed);
    world.last = Some(LastOperation::ListedWatchers);
}

async fn read_history(
    world: &mut IssuesWorld,
    username: &str,
    key: &str,
    after: Option<Id>,
    limit: Option<usize>,
) {
    let actor = account(world, username);
    let project = project_for_issue(world, key);
    let listed = ListIssueHistory::new(&world.issues, &world.access)
        .execute(
            actor,
            organization(world, actor),
            project,
            issue_id(world, key),
            after,
            limit,
        )
        .await
        .map_err(Rejection::from);
    world.history_limit = limit;
    world.listed_history = Some(listed);
    world.last = Some(LastOperation::ListedHistory);
}

#[when(expr = "{string} consulta el historial de la tarea {string}")]
async fn lists_history(world: &mut IssuesWorld, username: String, key: String) {
    read_history(world, &username, &key, None, None).await;
}

#[when(expr = "{string} consulta el historial de la tarea {string} de {int} en {int}")]
async fn lists_history_page(
    world: &mut IssuesWorld,
    username: String,
    key: String,
    size: usize,
    _same: usize,
) {
    read_history(world, &username, &key, None, Some(size)).await;
}

#[when(expr = "{string} pide la siguiente página del historial de la tarea {string}")]
async fn next_history_page(world: &mut IssuesWorld, username: String, key: String) {
    let next = page(world).next.expect("another page follows");
    let limit = world.history_limit;
    read_history(world, &username, &key, Some(next), limit).await;
}

#[then("quedan más entradas del historial")]
async fn more_history(world: &mut IssuesWorld) {
    assert!(page(world).next.is_some());
}

#[then("no quedan más entradas del historial")]
async fn no_more_history(world: &mut IssuesWorld) {
    assert_eq!(page(world).next, None);
}

fn page(world: &IssuesWorld) -> &HistoryPage {
    match world
        .listed_history
        .as_ref()
        .expect("no history was asked for")
    {
        Ok(page) => page,
        Err(rejection) => panic!("the history was refused: {rejection:?}"),
    }
}

fn history(world: &IssuesWorld) -> &[IssueEvent] {
    &page(world).events
}

fn actor_name(world: &IssuesWorld, actor: AccountId) -> String {
    world
        .accounts
        .iter()
        .find(|(_, account)| **account == actor)
        .map(|(username, _)| username.clone())
        .unwrap_or_default()
}

fn history_row(world: &IssuesWorld, event: &IssueEvent) -> Vec<String> {
    let blank = String::new();
    let (field, old, new, from, to): (&str, &str, &str, &str, &str) = match event {
        IssueEvent::IssueCreated { .. } => (
            blank.as_str(),
            blank.as_str(),
            blank.as_str(),
            blank.as_str(),
            blank.as_str(),
        ),
        IssueEvent::IssueFieldChanged {
            field,
            old_value,
            new_value,
            ..
        } => (
            field.as_str(),
            old_value.as_deref().unwrap_or("null"),
            new_value.as_deref().unwrap_or("null"),
            blank.as_str(),
            blank.as_str(),
        ),
        IssueEvent::IssueTransitioned {
            from_status_name,
            to_status_name,
            ..
        } => (
            blank.as_str(),
            blank.as_str(),
            blank.as_str(),
            from_status_name,
            to_status_name,
        ),
        IssueEvent::CommentAdded { .. }
        | IssueEvent::AttachmentAdded { .. }
        | IssueEvent::AttachmentRemoved { .. } => (
            blank.as_str(),
            blank.as_str(),
            blank.as_str(),
            blank.as_str(),
            blank.as_str(),
        ),
        IssueEvent::IssueWatched { .. }
        | IssueEvent::IssueUnwatched { .. }
        | IssueEvent::IssueRanked { .. }
        | IssueEvent::IssueDeleted { .. } => panic!("non-history event in the issue history"),
    };
    vec![
        event.name().to_owned(),
        actor_name(world, event.actor()),
        field.to_owned(),
        old.to_owned(),
        new.to_owned(),
        from.to_owned(),
        to.to_owned(),
    ]
}

#[then(expr = "ve este historial de la tarea {string}:")]
async fn sees_history(world: &mut IssuesWorld, _key: String, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let seen: Vec<Vec<String>> = history(world)
        .iter()
        .map(|event| history_row(world, event))
        .collect();
    assert_eq!(seen, rows[1..].to_vec());
}

#[then(
    expr = "el historial de la tarea {string} contiene un cambio de descripción de {string} con los valores anterior y nuevo nulos"
)]
async fn description_change_has_no_values(world: &mut IssuesWorld, _key: String, username: String) {
    let actor = account(world, &username);
    assert!(history(world).iter().any(|event| matches!(
        event,
        IssueEvent::IssueFieldChanged {
            field: IssueField::Description,
            old_value: None,
            new_value: None,
            account_id,
            ..
        } if *account_id == actor
    )));
}

#[then(expr = "el historial de la tarea {string} no contiene el texto {string}")]
async fn history_does_not_contain_text(
    world: &mut IssuesWorld,
    _key: String,
    private_text: String,
) {
    for event in history(world) {
        if let IssueEvent::IssueFieldChanged {
            old_value,
            new_value,
            ..
        } = event
        {
            assert_ne!(old_value.as_deref(), Some(private_text.as_str()));
            assert_ne!(new_value.as_deref(), Some(private_text.as_str()));
        }
    }
}
