//! Steps of exporting and importing CSV from the list (E8-5).

use ceiba_ui::Language;
use ceiba_ui::Msg;
use ceiba_ui::gateway::{
    FileContent, GatewayError, ImportFailure, ImportPreview, ImportProblem, Separator,
};
use ceiba_ui::screens::board::IssueEditError;
use ceiba_ui::screens::csv::{
    Csv, ExportDialog, ExportError, ImportDialog, ImportError, ImportOutcome, ImportStep,
    RowReason, RowSaid,
};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, refusal};
use crate::versions::page;

fn csv(world: &UiWorld) -> &Csv {
    page(world).list().csv()
}

fn exporting(world: &UiWorld) -> &ExportDialog {
    csv(world).export().expect("the dialog of an export")
}

fn importing(world: &UiWorld) -> &ImportDialog {
    csv(world).import().expect("the dialog of an import")
}

fn preview(world: &UiWorld) -> &ImportPreview {
    importing(world).preview().expect("a preview")
}

fn names(text: &str) -> Vec<String> {
    text.split(", ")
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

fn separator(words: &str) -> Separator {
    match words {
        "coma" => Separator::Comma,
        "punto y coma" => Separator::Semicolon,
        other => panic!("no separator {other:?}"),
    }
}

// ---------- what each role is offered ----------

#[then(regex = r"^la lista (ofrece|no ofrece) exportar$")]
fn offers_export(world: &mut UiWorld, words: String) {
    assert_eq!(page(world).exports_data(), words == "ofrece");
}

#[then(regex = r"^la lista (ofrece|no ofrece) importar$")]
fn offers_import(world: &mut UiWorld, words: String) {
    assert_eq!(page(world).imports_data(), words == "ofrece");
}

// ---------- exporting ----------

#[when("pulsa «Exportar»")]
async fn opens_export(world: &mut UiWorld) {
    world.send(Msg::ExportPressed).await;
}

#[when("confirma la exportación")]
async fn confirms_export(world: &mut UiWorld) {
    world.send(Msg::ExportConfirmed).await;
}

#[when("cierra el diálogo de exportar")]
async fn closes_export(world: &mut UiWorld) {
    world.send(Msg::ExportClosed).await;
}

#[when(expr = "elige el separador {string}")]
async fn chooses(world: &mut UiWorld, words: String) {
    world
        .send(Msg::ExportSeparatorChosen(separator(&words)))
        .await;
}

#[then(expr = "el diálogo de exportar es de {int} tareas")]
fn export_of(world: &mut UiWorld, count: usize) {
    exporting(world);
    assert_eq!(page(world).list().result().map(<[_]>::len), Some(count));
}

#[then(expr = "el separador elegido es {string}")]
fn chosen_separator(world: &mut UiWorld, words: String) {
    let language = world.app().language();
    assert_eq!(csv(world).separator(language), separator(&words));
}

#[then(expr = "se pidió exportar {string} con separador {string} en {word}")]
fn asked_to_export(world: &mut UiWorld, query: String, words: String, language: String) {
    let language = match language.as_str() {
        "español" => Language::Spanish,
        _ => Language::English,
    };
    assert_eq!(
        *world.server.export_requests.borrow(),
        [(query, language, separator(&words))]
    );
}

#[then("se pidió una sola exportación")]
fn one_export(world: &mut UiWorld) {
    assert_eq!(world.server.export_requests.borrow().len(), 1);
}

#[then(expr = "se descarga el archivo {string}")]
fn downloads(world: &mut UiWorld, name: String) {
    let found: Vec<&str> = world
        .downloads
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(found, [name]);
}

#[then("no se descargó ningún archivo")]
fn nothing_downloaded(world: &mut UiWorld) {
    assert!(world.downloads.is_empty());
}

#[then("no hay ningún diálogo de exportar")]
fn no_export_dialog(world: &mut UiWorld) {
    assert_eq!(csv(world).export(), None);
}

#[then("la exportación está de camino")]
fn export_on_its_way(world: &mut UiWorld) {
    assert!(exporting(world).is_sending());
}

#[given("que el servidor tarda en responder la exportación")]
#[given("que la respuesta de la exportación llega tarde")]
fn slow_export(world: &mut UiWorld) {
    world.slow_exports = true;
}

#[given(expr = "que el servidor rechaza la siguiente exportación con {string}")]
fn refuses_export(world: &mut UiWorld, code: String) {
    world.server.fail_next(Call::ExportIssues, refusal(code));
}

#[given("que la respuesta de la exportación se pierde")]
fn export_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::ExportIssues);
}

#[then(expr = "el diálogo de exportar dice {string}")]
fn export_says(world: &mut UiWorld, words: String) {
    let error = exporting(world).error();
    match words.as_str() {
        "va muy rápido" => assert_eq!(error, Some(&ExportError::TooFast)),
        "la consulta está mal" => assert!(matches!(error, Some(ExportError::Query(_)))),
        "el sistema falló" => assert!(matches!(
            error,
            Some(ExportError::Failed(
                ceiba_ui::gateway::Failure::System { .. }
            ))
        )),
        "sin respuesta" => assert_eq!(
            error,
            Some(&ExportError::Failed(
                ceiba_ui::gateway::Failure::Unreachable
            ))
        ),
        other => panic!("no notice {other:?}"),
    }
}

// ---------- choosing and looking at a file ----------

#[given("que pulsa «Importar»")]
#[when("pulsa «Importar»")]
async fn opens_import(world: &mut UiWorld) {
    world.send(Msg::ImportPressed).await;
}

#[when("cierra el diálogo de importar")]
async fn closes_import(world: &mut UiWorld) {
    world.send(Msg::ImportClosed).await;
}

async fn choose_file(world: &mut UiWorld, name: &str, content: &[u8]) {
    let content = FileContent::new(content);
    world
        .send(Msg::ImportFileChosen(name.to_owned(), content))
        .await;
}

#[given(expr = "que elige el archivo {string}")]
#[when(expr = "elige el archivo {string}")]
async fn chooses_file(world: &mut UiWorld, name: String) {
    choose_file(world, &name, b"Title\nUno").await;
}

#[when(expr = "elige para importar un archivo de {int} bytes")]
async fn chooses_sized(world: &mut UiWorld, size: usize) {
    choose_file(world, "grande.csv", &vec![b'a'; size]).await;
}

#[when("el navegador no pudo leer el archivo elegido")]
async fn unreadable(world: &mut UiWorld) {
    world
        .send(Msg::ImportFileRefused(ImportError::Unreadable))
        .await;
}

#[when("elige otro archivo")]
async fn another(world: &mut UiWorld) {
    world.send(Msg::ImportAnotherPressed).await;
}

#[when("vuelve a mirar el archivo")]
async fn looks_again(world: &mut UiWorld) {
    world.send(Msg::ImportLookRetried).await;
}

#[when("pulsa la casilla «Crear los estados que faltan»")]
async fn toggles(world: &mut UiWorld) {
    world.send(Msg::ImportStatusesToggled).await;
}

fn described(step: &Step) -> ImportPreview {
    let mut preview = ImportPreview::default();
    for row in step.table.as_ref().expect("a table").rows.iter().skip(1) {
        let value = row[1].as_str();
        match row[0].as_str() {
            "filas" => preview.rows = value.parse().unwrap(),
            "listas" => preview.ready = value.parse().unwrap(),
            "estados que faltan" => preview.missing_statuses = names(value),
            "se pueden crear" => preview.can_create_statuses = value == "sí",
            "personas" => preview.unknown_people = names(value),
            "sprints" => preview.unknown_sprints = names(value),
            "versiones" => preview.unknown_versions = names(value),
            "columnas ignoradas" => preview.ignored_columns = names(value),
            "problemas" => {
                preview.problems = names(value)
                    .iter()
                    .map(|problem| {
                        let (row, code) = problem.split_once(':').unwrap();
                        ImportProblem {
                            row: row.parse().unwrap(),
                            code: code.to_owned(),
                        }
                    })
                    .collect();
            }
            other => panic!("no field {other:?}"),
        }
    }
    preview
}

#[given("que el servidor mira el archivo así:")]
fn looks(world: &mut UiWorld, step: &Step) {
    world
        .server
        .previews
        .borrow_mut()
        .insert(false, described(step));
}

#[given("que el servidor, creando estados, mira el archivo así:")]
fn looks_creating(world: &mut UiWorld, step: &Step) {
    world
        .server
        .previews
        .borrow_mut()
        .insert(true, described(step));
}

#[given("que el servidor tarda en responder las miradas del archivo")]
fn slow_looks(world: &mut UiWorld) {
    world.slow_looks = true;
}

#[given(expr = "que el servidor rechaza la siguiente mirada del archivo con {string}")]
fn refuses_look(world: &mut UiWorld, code: String) {
    let status = if code == "payload_too_large" { 413 } else { 0 };
    let error = if status == 413 {
        GatewayError::refused(413, code)
    } else {
        refusal(code)
    };
    world.server.fail_next(Call::PreviewImport, error);
}

#[given("que la respuesta de la mirada del archivo se pierde")]
fn look_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::PreviewImport);
}

#[then(expr = "el archivo se miró {int} veces")]
fn looked(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.looks.borrow().len(), times);
}

#[then(regex = r"^el archivo se miró (\d+) veces (?:y la última )?(sin crear|creando) estados$")]
fn looked_with(world: &mut UiWorld, times: usize, words: String) {
    let looks = world.server.looks.borrow();
    assert_eq!(looks.len(), times);
    assert_eq!(looks.last(), Some(&(words == "creando")));
}

#[then(expr = "la importación está en el paso {string}")]
fn in_step(world: &mut UiWorld, words: String) {
    let expected = match words.as_str() {
        "elegir" => ImportStep::Choose,
        "revisar" => ImportStep::Review,
        "resultado" => ImportStep::Result,
        other => panic!("no step {other:?}"),
    };
    assert_eq!(importing(world).step(), expected);
}

#[then(expr = "el diálogo de importar dice {string}")]
fn import_says(world: &mut UiWorld, words: String) {
    use ceiba_ui::gateway::Failure;
    let expected = match words.as_str() {
        "es demasiado grande" => ImportError::TooLarge,
        "no se pudo leer" => ImportError::Unreadable,
        "está vacío" => ImportError::Empty,
        "no es un CSV" => ImportError::NotCsv,
        "no tiene columna de título" => ImportError::NoTitleColumn,
        "tiene demasiadas filas" => ImportError::TooManyRows,
        "va muy rápido" => ImportError::TooFast,
        "sin respuesta" => ImportError::Failed(Failure::Unreachable),
        other => panic!("no notice {other:?}"),
    };
    assert_eq!(importing(world).error(), Some(expected));
}

#[then(expr = "la vista previa dice que se crearán {int} de {int} filas")]
fn would_create(world: &mut UiWorld, ready: u32, rows: u32) {
    let preview = preview(world);
    assert_eq!((preview.ready, preview.rows), (ready, rows));
}

#[then(expr = "la vista previa ignora las columnas {string}")]
fn ignores(world: &mut UiWorld, columns: String) {
    assert_eq!(preview(world).ignored_columns, names(&columns));
}

#[then(expr = "la vista previa dice que no encuentra a las personas {string}")]
fn unknown_people(world: &mut UiWorld, people: String) {
    assert_eq!(preview(world).unknown_people, names(&people));
}

#[then(expr = "la vista previa dice que no encuentra los sprints {string}")]
fn unknown_sprints(world: &mut UiWorld, sprints: String) {
    assert_eq!(preview(world).unknown_sprints, names(&sprints));
}

#[then(expr = "la vista previa dice que no encuentra las versiones {string}")]
fn unknown_versions(world: &mut UiWorld, versions: String) {
    assert_eq!(preview(world).unknown_versions, names(&versions));
}

#[then(expr = "la vista previa dice que faltan los estados {string}")]
fn missing(world: &mut UiWorld, statuses: String) {
    assert_eq!(preview(world).missing_statuses, names(&statuses));
}

#[then("no se ofrece crear los estados que faltan")]
fn not_offered(world: &mut UiWorld) {
    assert_eq!(importing(world).statuses_offered(), None);
}

#[then(regex = r"^se ofrece crear los estados que faltan, (sin marcar|marcado)$")]
fn offered(world: &mut UiWorld, words: String) {
    assert_eq!(
        importing(world).statuses_offered(),
        Some(words == "marcado")
    );
}

fn reason(words: &str) -> RowReason {
    use IssueEditError as Edit;
    match words {
        "falta el título" => RowReason::Edit(Edit::TitleMissing),
        "título demasiado largo" => RowReason::Edit(Edit::TitleTooLong),
        "descripción demasiado larga" => RowReason::DescriptionTooLong,
        "carácter no admitido" => RowReason::InvalidCharacter,
        "puntos que no son un número" => RowReason::Edit(Edit::PointsInvalid),
        "una épica no lleva puntos" => RowReason::Edit(Edit::EpicWithPoints),
        "fecha que no se entiende" => RowReason::Edit(Edit::InvalidDate),
        "inicio posterior" => RowReason::Edit(Edit::StartAfterDue),
        "etiquetas no admitidas" => RowReason::InvalidLabels,
        "subtarea sin padre" => RowReason::Edit(Edit::ParentMissing),
        "padre no encontrado" => RowReason::ParentNotFound,
        "padre no admitido" => RowReason::ParentNotAllowed,
        "padres en círculo" => RowReason::ParentCycle,
        "no se creó su padre" => RowReason::ParentFailed,
        "estado no admitido" => RowReason::InvalidStatus,
        "no puede asignarse" => RowReason::Edit(Edit::AssigneeNotAllowed),
        "ya no puede escribir" => RowReason::NotAllowed,
        "cambió mientras tanto" => RowReason::ChangedMeanwhile,
        "motivo general" => RowReason::Other,
        other => panic!("no reason {other:?}"),
    }
}

fn rows(step: &Step) -> Vec<RowSaid> {
    step.table
        .as_ref()
        .expect("a table")
        .rows
        .iter()
        .skip(1)
        .map(|row| RowSaid {
            row: row[0].parse().unwrap(),
            reason: reason(&row[1]),
        })
        .collect()
}

#[then("las filas con problemas son:")]
fn problems(world: &mut UiWorld, step: &Step) {
    assert_eq!(importing(world).problems(), rows(step));
}

// ---------- creating ----------

#[given(expr = "que el servidor creará {int} tareas al importar")]
fn will_create(world: &mut UiWorld, count: u32) {
    world.server.import_creates.set(Some(count));
}

#[given(expr = "que al importar fallarán las filas {string}")]
fn will_fail(world: &mut UiWorld, failures: String) {
    *world.server.import_failures.borrow_mut() = names(&failures)
        .iter()
        .map(|failure| {
            let mut parts = failure.split(':');
            ImportFailure {
                row: parts.next().unwrap().parse().unwrap(),
                code: parts.next().unwrap().to_owned(),
                created: parts.next() == Some("creada"),
            }
        })
        .collect();
}

#[when("confirma la importación")]
async fn confirms_import(world: &mut UiWorld) {
    world.send(Msg::ImportConfirmed).await;
}

#[given("que el servidor tarda en responder la importación")]
#[given("que la respuesta de la importación llega tarde")]
fn slow_import(world: &mut UiWorld) {
    world.slow_imports = true;
}

#[given("que la respuesta de la importación se pierde")]
fn import_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::ImportIssues);
}

#[given(expr = "que el servidor rechaza la siguiente importación con {string}")]
fn refuses_import(world: &mut UiWorld, code: String) {
    world.server.fail_next(Call::ImportIssues, refusal(code));
}

#[then("no se importó nada")]
fn nothing_imported(world: &mut UiWorld) {
    assert!(world.server.imports.borrow().is_empty());
}

#[then(regex = r"^se importó (\d+) veces (sin crear|creando) estados$")]
fn imported(world: &mut UiWorld, times: usize, words: String) {
    let imports = world.server.imports.borrow();
    assert_eq!(imports.len(), times);
    assert_eq!(imports.last(), Some(&(words == "creando")));
}

#[then(regex = r"^la importación (se puede|no se puede) confirmar$")]
fn may_confirm(world: &mut UiWorld, words: String) {
    assert_eq!(importing(world).can_import(), words == "se puede");
}

#[then("la importación está de camino")]
fn import_on_its_way(world: &mut UiWorld) {
    assert!(importing(world).is_sending());
}

#[then("no hay ningún diálogo de importar")]
fn no_import_dialog(world: &mut UiWorld) {
    assert_eq!(csv(world).import(), None);
}

fn result(world: &UiWorld) -> (u32, &[RowSaid], &[RowSaid]) {
    match importing(world).outcome() {
        Some(ImportOutcome::Done {
            created,
            refused,
            partial,
        }) => (*created, refused, partial),
        other => panic!("expected a result, got {other:?}"),
    }
}

#[then(expr = "el resultado dice que creó {int} tareas")]
fn created(world: &mut UiWorld, count: u32) {
    assert_eq!(result(world).0, count);
}

#[then("las filas no creadas son:")]
fn not_created(world: &mut UiWorld, step: &Step) {
    assert_eq!(result(world).1, rows(step));
}

#[then("las filas creadas en parte son:")]
fn in_part(world: &mut UiWorld, step: &Step) {
    assert_eq!(result(world).2, rows(step));
}

#[then("el resultado dice que puede que se hayan creado algunas")]
fn unsure(world: &mut UiWorld) {
    assert!(matches!(
        importing(world).outcome(),
        Some(ImportOutcome::Unsure(_))
    ));
}

#[then(expr = "el flujo tiene la columna {string}")]
fn has_column(world: &mut UiWorld, name: String) {
    let columns = page(world).board().status_options();
    assert!(columns.iter().any(|status| status.name == name));
}
