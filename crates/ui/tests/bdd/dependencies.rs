//! Steps of what must be done before each issue (E4-9, D78).

use ceiba_ui::gateway::{BoardIssue, IssueId};
use ceiba_ui::screens::board::{Board, IssueEditError, IssueEditForm};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::{Msg, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn board(world: &UiWorld) -> &Board {
    page(world).board()
}

fn issue<'a>(world: &'a UiWorld, key: &str) -> &'a BoardIssue {
    let mut issues = board(world).issues().iter();
    let found = issues.find(|issue| issue.key == key);
    found.unwrap_or_else(|| panic!("no issue {key:?} on the board"))
}

fn form(world: &UiWorld) -> &IssueEditForm {
    let panel = board(world).panel().expect("the panel is open");
    panel.form().expect("the edit form is open")
}

/// The texts between quotes, as in «"PC-1" y "PC-2"».
fn quoted(list: &str) -> Vec<String> {
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn keys(issues: &[&BoardIssue]) -> Vec<String> {
    issues.iter().map(|issue| issue.key.clone()).collect()
}

fn key_of(world: &UiWorld, id: &IssueId) -> String {
    let issue = board(world).issue(id).expect("the issue on the board");
    issue.key.clone()
}

/// What the last edit asked for as blockers, if it said them.
fn last_blockers(world: &UiWorld) -> (IssueId, Option<Vec<IssueId>>) {
    let requests = world.server.edit_requests.borrow();
    let (issue, edit) = requests.last().expect("an edit was asked for");
    (issue.clone(), edit.blocked_by.clone())
}

#[given(regex = r#"^que en el proyecto "([^"]*)" a la tarea "([^"]*)" la bloquean (.+)$"#)]
fn is_blocked(world: &mut UiWorld, project: String, key: String, blockers: String) {
    let blockers = quoted(&blockers);
    world.server.with_project(&project, |project| {
        let mut ids: Vec<IssueId> = project
            .issues
            .iter()
            .filter(|issue| blockers.contains(&issue.key))
            .map(|issue| issue.id.clone())
            .collect();
        assert_eq!(ids.len(), blockers.len());
        ids.sort_unstable();
        let mut issues = project.issues.iter_mut();
        let blocked = issues.find(|issue| issue.key == key);
        blocked.expect("the issue").blocked_by = ids;
    });
}

#[when(regex = r#"^añade "([^"]*)" a las que la bloquean$"#)]
async fn adds(world: &mut UiWorld, key: String) {
    let blocker = issue(world, &key).id.clone();
    world.send(Msg::IssueBlockerAdded(blocker)).await;
}

#[when(regex = r#"^quita "([^"]*)" de las que la bloquean$"#)]
async fn removes(world: &mut UiWorld, key: String) {
    let blocker = issue(world, &key).id.clone();
    world.send(Msg::IssueBlockerRemoved(blocker)).await;
}

#[then(regex = r#"^la tarea "([^"]*)" espera a (".+)$"#)]
fn waits(world: &mut UiWorld, key: String, blockers: String) {
    let waits_for = board(world).waits_for(issue(world, &key));
    assert_eq!(keys(&waits_for), quoted(&blockers));
}

#[then(regex = r#"^la tarea "([^"]*)" no espera a ninguna$"#)]
fn does_not_wait(world: &mut UiWorld, key: String) {
    assert!(board(world).waits_for(issue(world, &key)).is_empty());
}

#[then(regex = r#"^la tarea "([^"]*)" bloquea a (".+)$"#)]
fn blocks(world: &mut UiWorld, key: String, blocked: String) {
    let blocks = board(world).blocks(issue(world, &key));
    assert_eq!(keys(&blocks), quoted(&blocked));
}

#[then(regex = r#"^la tarea "([^"]*)" no bloquea a ninguna$"#)]
fn blocks_none(world: &mut UiWorld, key: String) {
    assert!(board(world).blocks(issue(world, &key)).is_empty());
}

#[then(regex = r"^el formulario dice que la bloquean (.+)$")]
fn form_blockers(world: &mut UiWorld, blockers: String) {
    let ids = form(world).blocked_by().iter();
    let shown: Vec<String> = ids.map(|id| key_of(world, id)).collect();
    assert_eq!(shown, quoted(&blockers));
}

#[then(regex = r"^el formulario ofrece como bloqueadoras (.+)$")]
fn offers(world: &mut UiWorld, blockers: String) {
    let board = board(world);
    let shown = board.panel().expect("the panel").issue();
    let options = board.blocker_options(shown, form(world).blocked_by());
    assert_eq!(keys(&options), quoted(&blockers));
}

#[then(regex = r#"^se pide que a la tarea "([^"]*)" la bloqueen (.+)$"#)]
fn asks(world: &mut UiWorld, key: String, blockers: String) {
    let (id, asked) = last_blockers(world);
    assert_eq!(id, issue(world, &key).id);
    let asked = asked.expect("the edit says what blocks it");
    let asked: Vec<String> = asked.iter().map(|id| key_of(world, id)).collect();
    assert_eq!(asked, quoted(&blockers));
}

#[then("la petición no dice qué bloquea a la tarea")]
fn asks_nothing(world: &mut UiWorld) {
    assert_eq!(last_blockers(world).1, None);
}

#[then(
    regex = r"^ve bajo lo que la bloquea que (una ya no existe|se esperarían ambas|son demasiadas)$"
)]
fn refused(world: &mut UiWorld, words: String) {
    let expected = match words.as_str() {
        "una ya no existe" => IssueEditError::BlockerGone,
        "se esperarían ambas" => IssueEditError::BlockedInCircle,
        _ => IssueEditError::TooManyBlockers,
    };
    assert_eq!(form(world).error(), Some(expected));
}

// ---------- the timeline ----------

#[then("el cronograma tiene estas flechas:")]
fn has_links(world: &mut UiWorld, step: &Step) {
    let expected: Vec<Vec<String>> = step.table.as_ref().expect("a table").rows[1..].to_vec();
    let links = page(world).timeline_links().expect("the timeline");
    let shown: Vec<Vec<String>> = links
        .iter()
        .map(|link| {
            let clashes = if link.clashes { "sí" } else { "no" };
            vec![
                key_of(world, &link.blocker),
                key_of(world, &link.blocked),
                clashes.to_owned(),
            ]
        })
        .collect();
    assert_eq!(shown, expected);
}

#[then("el cronograma no tiene flechas")]
fn has_no_links(world: &mut UiWorld) {
    assert_eq!(page(world).timeline_links(), Some(Vec::new()));
}

fn too_soon(world: &UiWorld, key: &str) -> Vec<String> {
    let rows = page(world).timeline_rows().expect("the timeline");
    let row = rows.into_iter().find(|row| row.issue.key == key);
    row.expect("the row").too_soon
}

#[then(
    regex = r#"^la fila "([^"]*)" del cronograma avisa de que empieza antes de que acabe (.+)$"#
)]
fn row_clashes(world: &mut UiWorld, key: String, blockers: String) {
    assert_eq!(too_soon(world, &key), quoted(&blockers));
}

#[then(regex = r#"^la fila "([^"]*)" del cronograma no avisa de ningún choque$"#)]
fn row_does_not_clash(world: &mut UiWorld, key: String) {
    assert_eq!(too_soon(world, &key), Vec::<String>::new());
}
