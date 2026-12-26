//! Steps of the scenarios about importing a CSV file (E8-5).

use ceiba_kernel::IdGenerator;
use ceiba_search::application::ports::SearchAction;
use ceiba_search::application::{
    ExportIssuesError, ExportedIssues, ImportError, ImportIssues, ImportPreview, ImportReport,
    LookAtImport, RowFailure,
};
use ceiba_search::domain::{
    AccountId, ExistingIssue, FileError, ImportContext, IssueId, IssueType, Named, Priority,
    RowProblem, SearchedIssue, SprintId, StatusGroup, StatusId, VersionId,
};
use ceiba_search::testing::{CreatedIssue, InMemoryImportTarget};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::exporting::docstring;
use crate::support::SearchWorld;

/// What the scenarios about CSV keep.
#[derive(Debug, Default)]
pub struct CsvWorld {
    pub exported: Option<Result<ExportedIssues, ExportIssuesError>>,
    pub target: InMemoryImportTarget,
    /// The project the file is imported into, stored before each import.
    pub context: ImportContext,
    pub preview: Option<Result<ImportPreview, ImportError>>,
    pub report: Option<Result<ImportReport, ImportError>>,
}

fn names(list: &str) -> impl Iterator<Item = &str> {
    list.split(", ").filter(|name| !name.is_empty())
}

fn grant(world: &mut SearchWorld, username: &str, actions: &[SearchAction]) {
    let account = world.account(username);
    world
        .access
        .grant(account, world.organization, world.project, actions);
}

#[given(expr = "que {string} puede importar y crear estados")]
fn may_create_statuses(world: &mut SearchWorld, username: String) {
    grant(
        world,
        &username,
        &[
            SearchAction::View,
            SearchAction::Import,
            SearchAction::CreateStatuses,
        ],
    );
}

#[given(expr = "que {string} puede importar")]
fn may_import(world: &mut SearchWorld, username: String) {
    grant(
        world,
        &username,
        &[SearchAction::View, SearchAction::Import],
    );
}

#[given(expr = "que el destino tiene los estados {string}")]
fn target_statuses(world: &mut SearchWorld, list: String) {
    for name in names(&list) {
        let id = StatusId::new(world.ids.generate());
        world.csv.context.statuses.push(Named {
            id,
            name: name.to_owned(),
        });
    }
}

#[given(expr = "que el destino puede asignar a {string}")]
fn target_people(world: &mut SearchWorld, list: String) {
    for name in names(&list) {
        let id = world.account(name);
        world.csv.context.people.push(Named {
            id,
            name: name.to_owned(),
        });
    }
}

#[given(expr = "que el destino tiene los sprints sin cerrar {string}")]
fn target_sprints(world: &mut SearchWorld, list: String) {
    for name in names(&list) {
        let id = SprintId::new(world.ids.generate());
        world.csv.context.sprints.push(Named {
            id,
            name: name.to_owned(),
        });
    }
}

#[given(expr = "que el destino tiene las versiones sin publicar {string}")]
fn target_versions(world: &mut SearchWorld, list: String) {
    for name in names(&list) {
        let id = VersionId::new(world.ids.generate());
        world.csv.context.versions.push(Named {
            id,
            name: name.to_owned(),
        });
    }
}

#[given(expr = "que el destino ya tiene la épica {string}")]
fn target_epic(world: &mut SearchWorld, key: String) {
    let id = IssueId::new(world.ids.generate());
    world.csv.context.issues.push(ExistingIssue {
        id,
        key,
        issue_type: IssueType::Epic,
    });
}

fn problem(words: &str) -> (RowProblem, bool) {
    let (words, created) = match words.strip_prefix("creada: ") {
        Some(rest) => (rest, true),
        None => (words, false),
    };
    let problem = match words {
        "sin título" => RowProblem::TitleMissing,
        "falló su padre" => RowProblem::ParentFailed,
        "padre no existe" => RowProblem::ParentNotFound,
        "padre no admitido" => RowProblem::ParentNotAllowed,
        "falta el padre" => RowProblem::ParentMissing,
        "ciclo" => RowProblem::ParentCycle,
        "puntos inválidos" => RowProblem::InvalidPoints,
        "sin puntos" => RowProblem::PointsNotAllowed,
        "fecha inválida" => RowProblem::InvalidDate,
        "cambió" => RowProblem::ChangedMeanwhile,
        other => panic!("unknown problem {other:?}"),
    };
    (problem, created)
}

#[given(expr = "que las tareas rechazan crear {string} porque cambió mientras tanto")]
fn refuses(world: &mut SearchWorld, title: String) {
    let target = &world.csv.target;
    target.refuse(&title, RowProblem::ChangedMeanwhile);
}

#[given(expr = "que las tareas rechazan después de crear {string} porque cambió mientras tanto")]
fn refuses_later(world: &mut SearchWorld, title: String) {
    let target = &world.csv.target;
    target.refuse_later(&title, RowProblem::ChangedMeanwhile);
}

#[given(expr = "que el almacenamiento falla al crear {string}")]
fn storage_fails(world: &mut SearchWorld, title: String) {
    world.csv.target.fail_at(&title);
}

async fn look(world: &mut SearchWorld, username: &str, file: &[u8]) {
    let actor = world.account(username);
    world.csv.target.put(world.csv.context.clone());
    let preview = LookAtImport::new(&world.csv.target, &world.access)
        .execute(actor, world.organization, world.project, file, false)
        .await;
    world.csv.preview = Some(preview);
}

async fn import(world: &mut SearchWorld, username: &str, file: &[u8], create_statuses: bool) {
    let actor = world.account(username);
    world.csv.target.put(world.csv.context.clone());
    let report = ImportIssues::new(&world.csv.target, &world.access)
        .execute(
            actor,
            world.organization,
            world.project,
            file,
            create_statuses,
        )
        .await;
    world.csv.report = Some(report);
}

#[when(expr = "{string} mira el archivo")]
async fn looks(world: &mut SearchWorld, username: String, step: &Step) {
    look(world, &username, docstring(step).as_bytes()).await;
}

#[when(expr = "{string} mira un archivo de {int} filas")]
async fn looks_at_many(world: &mut SearchWorld, username: String, rows: usize) {
    let file = format!("Summary\n{}", "Una\n".repeat(rows));
    look(world, &username, file.as_bytes()).await;
}

#[when(expr = "{string} mira un archivo con una descripción de {int} bytes")]
async fn looks_at_long(world: &mut SearchWorld, username: String, bytes: usize) {
    let file = format!("Summary,Description\nUna,{}", "a".repeat(bytes));
    look(world, &username, file.as_bytes()).await;
}

#[when(expr = "{string} importa el archivo")]
async fn imports(world: &mut SearchWorld, username: String, step: &Step) {
    import(world, &username, docstring(step).as_bytes(), false).await;
}

#[when(expr = "{string} importa el archivo creando los estados que faltan")]
async fn imports_creating(world: &mut SearchWorld, username: String, step: &Step) {
    import(world, &username, docstring(step).as_bytes(), true).await;
}

#[when(regex = r#"^"([^"]+)" importa un archivo (.+)$"#)]
async fn imports_a_bad_file(world: &mut SearchWorld, username: String, kind: String) {
    let file = match kind.as_str() {
        "vacío" => Vec::new(),
        "que no es UTF-8" => b"Summary\nAccesi\xf3n\n".to_vec(),
        "con comillas sin cerrar" => b"Summary\n\"Uno\nDos\n".to_vec(),
        "sin columna de título" => b"Status\nHecho\n".to_vec(),
        "de más de 5 MiB" => [b"Summary\n".to_vec(), vec![b'a'; 5 * 1024 * 1024]].concat(),
        other => panic!("unknown file {other:?}"),
    };
    import(world, &username, &file, false).await;
}

fn preview(world: &SearchWorld) -> &ImportPreview {
    match &world.csv.preview {
        Some(Ok(preview)) => preview,
        other => panic!("the file was not looked at: {other:?}"),
    }
}

fn report(world: &SearchWorld) -> &ImportReport {
    match &world.csv.report {
        Some(Ok(report)) => report,
        other => panic!("nothing was imported: {other:?}"),
    }
}

/// Why the last look or import was rejected.
fn refusal(world: &SearchWorld) -> &ImportError {
    match (&world.csv.preview, &world.csv.report) {
        (Some(Err(error)), _) | (_, Some(Err(error))) => error,
        other => panic!("it was not rejected: {other:?}"),
    }
}

#[then(expr = "se crean {int} tareas")]
fn creates(world: &mut SearchWorld, count: usize) {
    assert_eq!(report(world).created, count, "{:?}", report(world));
    assert_eq!(world.csv.target.issues().len(), count);
}

#[then(expr = "se crean {int} tareas y ninguna fila falla")]
fn creates_all(world: &mut SearchWorld, count: usize) {
    assert_eq!(report(world).failed, Vec::new());
    creates(world, count);
}

#[then(expr = "se podrían crear {int} de {int} filas")]
fn would_create(world: &mut SearchWorld, ready: usize, rows: usize) {
    let preview = preview(world);
    assert_eq!((preview.ready, preview.rows), (ready, rows), "{preview:?}");
}

#[then("las filas con problemas son")]
fn failures(world: &mut SearchWorld, step: &Step) {
    let found: Vec<RowFailure> = match &world.csv.report {
        Some(_) => report(world).failed.clone(),
        None => preview(world).problems.clone(),
    };
    let expected: Vec<RowFailure> = step.table.as_ref().expect("a table").rows[1..]
        .iter()
        .map(|row| {
            let (problem, created) = problem(&row[1]);
            RowFailure {
                row: row[0].parse().unwrap(),
                problem,
                created,
            }
        })
        .collect();
    assert_eq!(found, expected);
}

#[then(expr = "los estados que faltan son {string}")]
fn missing_statuses(world: &mut SearchWorld, list: String) {
    assert_eq!(preview(world).missing_statuses.join(", "), list);
}

#[then("se pueden crear los estados")]
fn can_create(world: &mut SearchWorld) {
    assert!(preview(world).can_create_statuses);
}

#[then("no se pueden crear los estados")]
fn cannot_create(world: &mut SearchWorld) {
    assert!(!preview(world).can_create_statuses);
}

#[then(expr = "las personas desconocidas son {string}")]
fn unknown_people(world: &mut SearchWorld, list: String) {
    assert_eq!(preview(world).unknown_people.join(", "), list);
}

#[then(expr = "los sprints desconocidos son {string}")]
fn unknown_sprints(world: &mut SearchWorld, list: String) {
    assert_eq!(preview(world).unknown_sprints.join(", "), list);
}

#[then(expr = "las versiones desconocidas son {string}")]
fn unknown_versions(world: &mut SearchWorld, list: String) {
    assert_eq!(preview(world).unknown_versions.join(", "), list);
}

#[then(expr = "las columnas ignoradas son {string}")]
fn ignored_columns(world: &mut SearchWorld, list: String) {
    assert_eq!(preview(world).ignored_columns.join(", "), list);
}

#[then("no se crea nada")]
fn creates_nothing(world: &mut SearchWorld) {
    assert_eq!(world.csv.target.issues(), Vec::new());
    assert_eq!(world.csv.target.statuses(), Vec::new());
}

#[then("no se crea ningún estado")]
fn creates_no_status(world: &mut SearchWorld) {
    assert_eq!(world.csv.target.statuses(), Vec::new());
}

fn group_word(group: StatusGroup) -> &'static str {
    match group {
        StatusGroup::ToDo => "todo",
        StatusGroup::InProgress => "en_curso",
        StatusGroup::Done => "hecho",
    }
}

#[then("se crean estos estados")]
fn creates_statuses(world: &mut SearchWorld, step: &Step) {
    let created: Vec<_> = world
        .csv
        .target
        .statuses()
        .into_iter()
        .map(|status| vec![status.name, group_word(status.group).to_owned()])
        .collect();
    assert_eq!(created, step.table.as_ref().expect("a table").rows[1..]);
}

fn type_word(kind: IssueType) -> &'static str {
    match kind {
        IssueType::Epic => "épica",
        IssueType::Story => "historia",
        IssueType::Task => "tarea",
        IssueType::Bug => "error",
        IssueType::Subtask => "subtarea",
    }
}

fn priority_word(priority: Priority) -> &'static str {
    match priority {
        Priority::Lowest => "más_baja",
        Priority::Low => "baja",
        Priority::Medium => "media",
        Priority::High => "alta",
        Priority::Highest => "más_alta",
    }
}

fn name_of<T: PartialEq>(list: &[Named<T>], id: Option<T>) -> Option<String> {
    let id = id?;
    let found = list.iter().find(|named| named.id == id);
    Some(found.expect("a known identifier").name.clone())
}

fn created_issue(world: &SearchWorld, title: &str) -> CreatedIssue {
    let issues = world.csv.target.issues();
    let found = issues
        .into_iter()
        .find(|created| created.issue.title == title);
    found.unwrap_or_else(|| panic!("no issue {title:?} was created"))
}

/// What a field of a created issue says, `None` when it is empty.
fn field(world: &SearchWorld, created: &CreatedIssue, field: &str) -> Option<String> {
    let issue = &created.issue;
    let context = &world.csv.context;
    let statuses = world.csv.target.statuses();
    match field {
        "tipo" => Some(type_word(issue.issue_type).to_owned()),
        // Without one it starts in the first status.
        "estado" => match issue.status {
            None => context.statuses.first().map(|status| status.name.clone()),
            Some(id) => statuses
                .iter()
                .find(|status| status.id == id)
                .map(|status| status.name.clone())
                .or_else(|| name_of(&context.statuses, Some(id))),
        },
        "prioridad" => issue.priority.map(|own| priority_word(own).to_owned()),
        "puntos" => issue.points.map(|points| points.to_string()),
        "asignado" => name_of(&context.people, issue.assignee),
        "etiquetas" => (!issue.labels.is_empty()).then(|| issue.labels.join(", ")),
        "sprint" => name_of(&context.sprints, issue.sprint),
        "versión" => name_of(&context.versions, issue.version),
        "inicio" => issue.start.map(|date| date.to_string()),
        "vencimiento" => issue.due.map(|date| date.to_string()),
        "padre" => created.parent.map(|parent| {
            let existing = context.issues.iter().find(|issue| issue.id == parent);
            existing.map_or_else(
                || {
                    let issues = world.csv.target.issues();
                    let parent = issues.iter().find(|issue| issue.id == parent);
                    parent.expect("a created parent").issue.title.clone()
                },
                |issue| issue.key.clone(),
            )
        }),
        other => panic!("unknown field {other:?}"),
    }
}

#[then(expr = "la tarea creada {string} tiene")]
fn created_has(world: &mut SearchWorld, title: String, step: &Step) {
    let created = created_issue(world, &title);
    for row in &step.table.as_ref().expect("a table").rows[1..] {
        let found = field(world, &created, &row[0]).unwrap_or_else(|| "-".to_owned());
        assert_eq!(found, row[1], "field {:?}", row[0]);
    }
}

#[then(expr = "la descripción de la tarea creada {string} es")]
fn created_description(world: &mut SearchWorld, title: String, step: &Step) {
    let created = created_issue(world, &title);
    assert_eq!(created.issue.description, Some(docstring(step)));
}

#[then("la importación falla por el almacenamiento")]
fn storage_failed(world: &mut SearchWorld) {
    assert!(matches!(refusal(world), ImportError::Storage(_)));
}

#[then(expr = "se han creado solo {string}")]
fn only_created(world: &mut SearchWorld, titles: String) {
    let created: Vec<_> = world
        .csv
        .target
        .issues()
        .into_iter()
        .map(|created| created.issue.title)
        .collect();
    assert_eq!(created.join(", "), titles);
}

#[then("se rechaza la importación porque no tiene permiso")]
fn not_allowed(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &ImportError::NotAllowed);
}

#[then("se rechaza la importación porque el proyecto no se encuentra")]
fn not_found(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &ImportError::NotFound);
}

#[then(regex = r"^se rechaza el archivo porque (.+)$")]
fn bad_file(world: &mut SearchWorld, reason: String) {
    let error = match reason.as_str() {
        "está vacío" => FileError::Empty,
        "no se puede leer" => FileError::Unreadable,
        "no tiene título" => FileError::NoTitleColumn,
        "es demasiado grande" => FileError::TooLarge,
        "tiene demasiadas filas" => FileError::TooManyRows,
        other => panic!("unknown reason {other:?}"),
    };
    assert_eq!(refusal(world), &ImportError::File(error));
}

// The round trip: what is exported is imported into another project.

#[given(expr = "que {string} puede importar el archivo que exporta")]
fn may_do_both(world: &mut SearchWorld, username: String) {
    grant(
        world,
        &username,
        &[
            SearchAction::View,
            SearchAction::Export,
            SearchAction::Import,
        ],
    );
}

/// An empty project with the statuses, people, sprints and versions the
/// exported one has.
fn same_names(world: &mut SearchWorld) -> ImportContext {
    let mut context = ImportContext::default();
    for status in world.searchable.statuses.clone() {
        context.statuses.push(Named {
            id: StatusId::new(world.ids.generate()),
            name: status.name,
        });
    }
    for person in world.searchable.issues.clone() {
        for person in person.assignee.into_iter().chain([person.reporter]) {
            let id: AccountId = person.account;
            if context.people.iter().all(|known| known.id != id) {
                context.people.push(Named {
                    id,
                    name: person.name.unwrap_or_default(),
                });
            }
        }
    }
    for sprint in world.searchable.sprints.clone() {
        context.sprints.push(Named {
            id: SprintId::new(world.ids.generate()),
            name: sprint.name,
        });
    }
    for name in world.searchable.versions.clone() {
        context.versions.push(Named {
            id: VersionId::new(world.ids.generate()),
            name,
        });
    }
    context
}

#[when(expr = "{string} importa lo exportado en otro proyecto con los mismos nombres")]
async fn imports_the_export(world: &mut SearchWorld, username: String) {
    world.csv.context = same_names(world);
    let Some(Ok(exported)) = &world.csv.exported else {
        panic!("nothing was exported: {:?}", world.csv.exported);
    };
    let file = exported.csv.clone().into_bytes();
    import(world, &username, &file, false).await;
}

#[then(expr = "se importan {int} tareas y ninguna fila falla")]
fn imports_all(world: &mut SearchWorld, count: usize) {
    creates_all(world, count);
}

#[then("las tareas importadas son iguales a las exportadas")]
fn same_issues(world: &mut SearchWorld) {
    let originals: Vec<SearchedIssue> = world.searchable.issues.clone();
    for original in &originals {
        let created = created_issue(world, &original.title);
        let parent = original.parent.as_ref().map(|key| {
            let found = originals.iter().find(|issue| issue.key == *key);
            found.expect("a parent in the project").title.clone()
        });
        let expected = [
            ("tipo", Some(type_word(original.issue_type).to_owned())),
            ("estado", Some(original.status.clone())),
            (
                "asignado",
                original.assignee.as_ref().and_then(|own| own.name.clone()),
            ),
            (
                "prioridad",
                original.priority.map(|own| priority_word(own).to_owned()),
            ),
            ("puntos", original.points.map(|points| points.to_string())),
            (
                "etiquetas",
                (!original.labels.is_empty()).then(|| original.labels.join(", ")),
            ),
            (
                "sprint",
                original.sprint.as_ref().map(|sprint| sprint.name.clone()),
            ),
            ("versión", original.version.clone()),
            ("inicio", original.start.map(|date| date.to_string())),
            ("vencimiento", original.due.map(|date| date.to_string())),
            ("padre", parent),
        ];
        for (name, value) in expected {
            assert_eq!(
                field(world, &created, name),
                value,
                "{name} of {:?}",
                original.title
            );
        }
        assert_eq!(created.issue.description, original.description);
    }
}
