//! Step definitions of the timeline (E7-3, D77).

use ceiba_ui::gateway::{BoardIssue, IssueEdit, IssueId, ProjectId, ProjectRole};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::screens::timeline::{BarSource, Day, TimelineNotice, TimelineRow, Zoom};
use ceiba_ui::{Command, Msg, Route, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn rows(world: &UiWorld) -> Vec<TimelineRow> {
    page(world)
        .timeline_rows()
        .expect("the timeline is not read yet")
}

fn row(world: &UiWorld, key: &str) -> TimelineRow {
    rows(world)
        .into_iter()
        .find(|row| row.issue.key == key)
        .unwrap_or_else(|| panic!("no row {key:?} in the timeline"))
}

fn issue_id(world: &UiWorld, key: &str) -> IssueId {
    page(world)
        .board()
        .issues()
        .iter()
        .find(|issue| issue.key == key)
        .map(|issue| issue.id.clone())
        .unwrap_or_else(|| panic!("no issue {key:?}"))
}

fn stored(world: &UiWorld, key: &str) -> BoardIssue {
    world.server.with_project("PC", |project| {
        project
            .issues
            .iter()
            .find(|issue| issue.key == key)
            .cloned()
            .expect("the issue on the server")
    })
}

fn day(text: &str) -> Day {
    Day::parse(text).unwrap_or_else(|| panic!("{text:?} is not a date"))
}

fn quoted(list: &str) -> Vec<String> {
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn source_words(source: BarSource) -> &'static str {
    match source {
        BarSource::Own => "propia",
        BarSource::Sprint => "su sprint",
        BarSource::Children => "sus hijas",
    }
}

// ---------- the server ----------

#[given(expr = "que las tareas del proyecto {string} tienen estas fechas:")]
fn issue_dates(world: &mut UiWorld, project: String, step: &Step) {
    let table = step.table.as_ref().expect("a table").rows.clone();
    world.server.with_project(&project, |project| {
        for cells in table.iter().skip(1) {
            let issue = project
                .issues
                .iter_mut()
                .find(|issue| issue.key == cells[0])
                .expect("the issue");
            let date = |text: &String| (!text.is_empty()).then(|| text.clone());
            issue.start_date = date(&cells[1]);
            issue.due_date = date(&cells[2]);
        }
    });
}

#[when(regex = r#"^en el servidor "([^"]*)" pasa a solo lectura en el proyecto "([^"]*)"$"#)]
fn becomes_read_only(world: &mut UiWorld, username: String, key: String) {
    world.server.with_project(&key, |project| {
        project.members.insert(username, ProjectRole::ReadOnly);
    });
}

// ---------- looking at it ----------

#[when(expr = "abre el cronograma del proyecto {string}")]
async fn opens_timeline(world: &mut UiWorld, key: String) {
    let id: ProjectId = world
        .server
        .with_project(&key, |project| project.id.clone());
    world.go(Route::ProjectTimeline(id)).await;
}

#[then("el cronograma tiene estas filas:")]
fn has_rows(world: &mut UiWorld, step: &Step) {
    let expected: Vec<Vec<String>> = step.table.as_ref().expect("a table").rows[1..].to_vec();
    let shown: Vec<Vec<String>> = rows(world)
        .iter()
        .map(|row| {
            let (days, source) = row.bar.map_or_else(Default::default, |bar| {
                (
                    format!("{} a {}", bar.start.iso(), bar.end.iso()),
                    source_words(bar.source).to_owned(),
                )
            });
            vec![row.issue.key.clone(), row.level.to_string(), days, source]
        })
        .collect();
    assert_eq!(shown, expected);
}

#[then(regex = r"^las filas del cronograma son (.+)$")]
fn row_keys(world: &mut UiWorld, list: String) {
    let shown: Vec<String> = rows(world).into_iter().map(|row| row.issue.key).collect();
    assert_eq!(shown, quoted(&list));
}

#[then(regex = r#"^la fila "([^"]*)" del cronograma lleva (\d+) de (\d+) tareas hechas$"#)]
fn row_progress(world: &mut UiWorld, key: String, done: usize, total: usize) {
    let progress = row(world, &key).progress.expect("the progress of the row");
    assert_eq!((progress.done, progress.total), (done, total));
}

#[then(expr = "la fila {string} del cronograma no tiene avance")]
fn row_without_progress(world: &mut UiWorld, key: String) {
    assert_eq!(row(world, &key).progress, None);
}

#[when(expr = "abre o cierra la fila {string} del cronograma")]
async fn toggles_row(world: &mut UiWorld, key: String) {
    let issue = issue_id(world, &key);
    world.send(Msg::TimelineRowToggled(issue)).await;
}

#[when("oculta lo terminado en el cronograma")]
async fn hides_done(world: &mut UiWorld) {
    world.send(Msg::TimelineDoneToggled).await;
}

#[when(expr = "elige ver el cronograma por semanas")]
async fn chooses_weeks(world: &mut UiWorld) {
    world.send(Msg::TimelineZoomChosen(Zoom::Weeks)).await;
}

#[then(regex = r"^el cronograma se ve por (semanas|meses)$")]
fn zoom_is(world: &mut UiWorld, words: String) {
    let expected = if words == "semanas" {
        Zoom::Weeks
    } else {
        Zoom::Months
    };
    assert_eq!(page(world).timeline().zoom(), expected);
}

#[then(regex = r#"^la barra de "([^"]*)" va de "([^"]*)" a "([^"]*)" y es (propia)$"#)]
fn bar_days(world: &mut UiWorld, key: String, start: String, end: String, source: String) {
    let bar = row(world, &key).bar.expect("the bar of the row");
    assert_eq!((bar.start.iso(), bar.end.iso()), (start, end));
    assert_eq!(source_words(bar.source), source);
}

#[then(regex = r#"^si hoy es "([^"]*)" el calendario abarca del "([^"]*)" al "([^"]*)"$"#)]
fn calendar_spans(world: &mut UiWorld, today: String, first: String, last: String) {
    let (start, end) = page(world).timeline_days(day(&today)).expect("the days");
    assert_eq!((start.iso(), end.iso()), (first, last));
}

#[then(regex = r#"^si hoy es "([^"]*)" el calendario abarca como mucho (\d+) años$"#)]
fn calendar_is_bounded(world: &mut UiWorld, today: String, years: i32) {
    let today = day(&today);
    let (start, end) = page(world).timeline_days(today).expect("the days");
    assert!(start <= today && today <= end);
    assert!(end.since(start) <= years * 365);
}

// ---------- moving bars ----------

#[when(expr = "lleva la barra de {string} a {string} y {string}")]
async fn moves_bar(world: &mut UiWorld, key: String, start: String, due: String) {
    let issue = issue_id(world, &key);
    let (start, due) = (day(&start), day(&due));
    world.send(Msg::BarDropped { issue, start, due }).await;
}

#[then(expr = "la barra de {string} espera la respuesta del servidor")]
fn bar_waits(world: &mut UiWorld, key: String) {
    let issue = issue_id(world, &key);
    assert_eq!(page(world).timeline().saving(), Some(&issue));
}

#[then("ninguna barra espera la respuesta del servidor")]
fn no_bar_waits(world: &mut UiWorld) {
    assert_eq!(page(world).timeline().saving(), None);
}

#[then(expr = "la tarea {string} tiene en el servidor las fechas {string} y {string}")]
fn stored_dates(world: &mut UiWorld, key: String, start: String, due: String) {
    let issue = stored(world, &key);
    assert_eq!(issue.start_date, Some(start));
    assert_eq!(issue.due_date, Some(due));
}

#[then(expr = "la petición de las fechas de {string} conserva lo demás de la tarea")]
fn keeps_the_rest(world: &mut UiWorld, key: String) {
    let issue = stored(world, &key);
    let (id, edit) = world
        .server
        .edit_requests
        .borrow()
        .last()
        .cloned()
        .expect("no edit was asked for");
    assert_eq!(id, issue.id);
    assert!(edit.sprint.is_some());
    let expected = IssueEdit {
        revision: issue.revision - 1,
        title: issue.title,
        description: issue.description,
        parent: issue.parent,
        assignee: issue.assignee,
        priority: issue.priority,
        points: issue.points,
        labels: issue.labels,
        start_date: issue.start_date,
        due_date: issue.due_date,
        sprint: issue.sprint,
        version: issue.version,
        blocked_by: None,
    };
    assert_eq!(edit, expected);
}

#[then("no se envía ninguna petición para cambiar fechas")]
fn no_dates_sent(world: &mut UiWorld) {
    let held = world
        .held
        .iter()
        .any(|command| matches!(command, Command::EditIssue(..)));
    assert!(!held && world.server.edit_requests.borrow().is_empty());
}

#[then(regex = r"^(puede|no puede) mover barras del cronograma$")]
fn may_move_bars(world: &mut UiWorld, words: String) {
    assert_eq!(page(world).can_move_bars(), words == "puede");
}

// ---------- what it says ----------

#[then(
    regex = r"^el cronograma avisa de que (la tarea cambió mientras tanto|no sabe si se guardó|ya no puede cambiar fechas|la tarea ya no existe)$"
)]
fn says(world: &mut UiWorld, words: String) {
    let expected = match words.as_str() {
        "la tarea cambió mientras tanto" => TimelineNotice::ChangedMeanwhile,
        "no sabe si se guardó" => TimelineNotice::Unsure,
        "ya no puede cambiar fechas" => TimelineNotice::NotAllowed,
        _ => TimelineNotice::IssueGone,
    };
    assert_eq!(page(world).timeline().notice(), Some(&expected));
}

#[then("el cronograma no avisa de nada")]
fn says_nothing(world: &mut UiWorld) {
    assert_eq!(page(world).timeline().notice(), None);
}
